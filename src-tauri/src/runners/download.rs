//! Resumable downloads. Only reuse partial files when we can verify the whole archive.
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use once_cell::sync::Lazy;
use parking_lot::Mutex;
use reqwest::{header, Client, StatusCode};
use serde::Serialize;
use sha2::{Digest, Sha512};
use tauri::{AppHandle, Emitter};
use tokio::sync::Notify;

use crate::error::{msg, Error, Result};
use crate::models::ReleaseInfo;
use crate::paths;

static ACTIVE: Lazy<Mutex<HashMap<String, Arc<Notify>>>> = Lazy::new(Default::default);

#[derive(Serialize, Clone)]
struct Progress<'a> {
    tag: &'a str,
    stage: &'a str,
    done: u64,
    total: u64,
}

pub fn cancel(tag: &str) {
    if let Some(signal) = ACTIVE.lock().get(tag) {
        signal.notify_one();
    }
}

pub async fn install(app: &AppHandle, rel: ReleaseInfo) -> Result<Option<String>> {
    let signal = Arc::new(Notify::new());
    {
        let mut active = ACTIVE.lock();
        if active.contains_key(&rel.tag) {
            return msg("This version is already downloading.");
        }
        active.insert(rel.tag.clone(), signal.clone());
    }
    let emit = |stage: &str, done: u64| {
        let _ = app.emit(
            "runner-progress",
            Progress {
                tag: &rel.tag,
                stage,
                done,
                total: rel.size,
            },
        );
    };
    let result = install_inner(&rel, &signal, &emit).await;
    ACTIVE.lock().remove(&rel.tag);
    match &result {
        Ok(Some(_)) => emit("done", rel.size),
        Ok(None) | Err(_) => emit("stopped", 0),
    }
    result
}

type Report<'a> = dyn Fn(&str, u64) + Sync + 'a;

pub(super) fn partial_path(name: &str) -> Option<PathBuf> {
    if Path::new(name).file_name()? != name {
        return None;
    }
    Some(paths::cache_dir().join("downloads").join(format!(".part-{name}")))
}

async fn install_inner(rel: &ReleaseInfo, signal: &Notify, emit: &Report<'_>) -> Result<Option<String>> {
    if rel.size == 0 {
        return msg("Empty release file.");
    }
    let archive = partial_path(&rel.asset_name).ok_or_else(|| Error::Msg("Invalid release file.".into()))?;
    std::fs::create_dir_all(archive.parent().unwrap())?;
    let client = super::http();
    tokio::select! {
        _ = signal.notified() => return Ok(None),
        result = download(&client, rel, &archive, emit) => result?,
    }
    emit("verify", rel.size);
    let body = client
        .get(&rel.checksum_url)
        .timeout(Duration::from_secs(30))
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;
    let expected = parse_checksum(&body)?;
    let path = archive.clone();
    tokio::task::spawn_blocking(move || verify(&path, &expected))
        .await
        .map_err(|e| Error::Msg(e.to_string()))??;

    emit("extract", rel.size);
    let name = tokio::task::spawn_blocking(move || {
        let result = super::extract_runner(&archive, &paths::runners_dir());
        let _ = std::fs::remove_file(archive);
        result
    })
    .await
    .map_err(|e| Error::Msg(e.to_string()))??;
    Ok(Some(format!("managed:{name}")))
}

fn verify(path: &Path, expected: &str) -> Result<()> {
    let mut hasher = Sha512::new();
    std::io::copy(&mut std::fs::File::open(path)?, &mut hasher)?;
    if hex::encode(hasher.finalize()) != expected {
        std::fs::remove_file(path)?;
        return msg("Checksum mismatch. The damaged download was deleted. Try again.");
    }
    Ok(())
}

fn parse_checksum(body: &str) -> Result<String> {
    let hash = body.split_whitespace().next().unwrap_or("");
    if hash.len() != 128 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return msg("Invalid SHA-512 checksum from the release. Try again later.");
    }
    Ok(hash.to_ascii_lowercase())
}

async fn download(client: &Client, rel: &ReleaseInfo, path: &Path, emit: &Report<'_>) -> Result<()> {
    for attempt in 0..3 {
        let mut offset = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        if offset > rel.size {
            offset = 0;
        }
        if offset == rel.size {
            return Ok(());
        }
        if attempt > 0 {
            emit("retry", offset);
            tokio::time::sleep(Duration::from_secs(attempt)).await;
        }
        emit("download", offset);
        let result = transfer(client, rel, path, offset, emit).await;
        let retry = match &result {
            Err(Error::Http(e)) => e
                .status()
                .map_or(true, |s| s.is_server_error() || s == StatusCode::REQUEST_TIMEOUT),
            Err(Error::Io(e)) => e.kind() == std::io::ErrorKind::UnexpectedEof,
            _ => false,
        };
        if !retry || attempt == 2 {
            return result.map_err(|e| match e {
                Error::Http(e) => Error::Msg(format!("Download failed ({}). Try again.", e.without_url())),
                other => other,
            });
        }
    }
    unreachable!()
}

async fn transfer(
    client: &Client,
    rel: &ReleaseInfo,
    path: &Path,
    offset: u64,
    emit: &Report<'_>,
) -> Result<()> {
    let mut request = client
        .get(&rel.asset_url)
        .header(header::ACCEPT_ENCODING, "identity");
    if offset > 0 {
        request = request.header(header::RANGE, format!("bytes={offset}-"));
    }
    let response = request.send().await?;
    if offset > 0 && response.status() == StatusCode::RANGE_NOT_SATISFIABLE {
        std::fs::remove_file(path)?;
        return Err(std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "Restarting download").into());
    }
    let response = response.error_for_status()?;
    let resume = response.status() == StatusCode::PARTIAL_CONTENT;
    if resume {
        let expected = format!("bytes {offset}-{}/{}", rel.size - 1, rel.size);
        if response
            .headers()
            .get(header::CONTENT_RANGE)
            .and_then(|v| v.to_str().ok())
            != Some(&expected)
        {
            return msg("Invalid download range returned by the server.");
        }
    }
    // Servers may ignore Range and send the whole file. Never append a 200 response.
    let mut done = if resume { offset } else { 0 };
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(!resume)
        .append(resume)
        .open(path)?;
    let mut last = Instant::now();
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        done += chunk.len() as u64;
        if done > rel.size {
            return msg("Download exceeds the published size.");
        }
        file.write_all(&chunk)?;
        if last.elapsed().as_millis() > 150 {
            emit("download", done);
            last = Instant::now();
        }
    }
    file.flush()?;
    if done != rel.size {
        return Err(std::io::Error::new(
            std::io::ErrorKind::UnexpectedEof,
            "Incomplete download. Try again.",
        )
        .into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    use tokio::net::TcpListener;

    #[test]
    fn verifies_complete_file_and_deletes_bad_data() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("build");
        std::fs::write(&path, "abcdef").unwrap();
        let hash = hex::encode(Sha512::digest(b"abcdef"));
        verify(&path, &parse_checksum(&format!("{hash}  build")).unwrap()).unwrap();
        assert!(parse_checksum("").is_err());
        assert!(parse_checksum("not a checksum").is_err());
        assert!(verify(&path, &"0".repeat(128)).is_err());
        assert!(!path.exists());
        assert!(partial_path("../bad.tar.gz").is_none());
    }

    // Serve one response per connection and record each Range request.
    async fn serve(responses: Vec<&'static str>) -> (ReleaseInfo, tokio::task::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/build", listener.local_addr().unwrap());
        let task = tokio::spawn(async move {
            let mut ranges = Vec::new();
            for response in responses {
                let (socket, _) = listener.accept().await.unwrap();
                let mut socket = BufReader::new(socket);
                let mut line = String::new();
                while socket.read_line(&mut line).await.unwrap() > 0 {
                    if line.trim().is_empty() {
                        break;
                    }
                    if line.starts_with("range:") {
                        ranges.push(line.trim().to_owned());
                    }
                    line.clear();
                }
                socket.get_mut().write_all(response.as_bytes()).await.unwrap();
            }
            ranges
        });
        let release = ReleaseInfo {
            source: "ge".into(),
            tag: "test".into(),
            name: "test".into(),
            published_at: String::new(),
            asset_url: url,
            asset_name: "build.tar.gz".into(),
            size: 6,
            partial_size: 0,
            checksum_url: String::new(),
            installed: false,
            notes_url: String::new(),
        };
        (release, task)
    }

    #[tokio::test]
    async fn retries_an_interrupted_download_from_the_last_byte() {
        let (rel, server) = serve(vec![
            "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\nabc",
            "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 3-5/6\r\nContent-Length: 3\r\n\r\ndef",
        ])
        .await;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("partial");
        let client = Client::builder().no_proxy().build().unwrap();
        download(&client, &rel, &path, &|_, _| {}).await.unwrap();
        assert_eq!(server.await.unwrap(), ["range: bytes=3-"]);
        assert_eq!(std::fs::read(path).unwrap(), b"abcdef");
    }

    #[tokio::test]
    async fn rejects_wrong_range_and_restarts_if_server_ignores_range() {
        let (rel, server) = serve(vec![
            "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 0-2/6\r\nContent-Length: 3\r\n\r\nabc",
            "HTTP/1.1 200 OK\r\nContent-Length: 6\r\n\r\nabcdef",
        ])
        .await;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("partial");
        std::fs::write(&path, "abc").unwrap();
        let client = Client::builder().no_proxy().build().unwrap();
        assert!(download(&client, &rel, &path, &|_, _| {}).await.is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"abc");
        download(&client, &rel, &path, &|_, _| {}).await.unwrap();
        assert_eq!(server.await.unwrap().len(), 2);
        assert_eq!(std::fs::read(path).unwrap(), b"abcdef");
    }
}

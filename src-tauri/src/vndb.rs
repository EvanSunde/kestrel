//! VNDB authentication is limited to this process. Never serialize the credential.
use crate::{
    error::{msg, Result},
    runners::http,
};
use parking_lot::Mutex;
use reqwest::header::HeaderValue;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
struct User {
    id: String,
    username: String,
    permissions: Vec<String>,
}

static ACCOUNT: Mutex<Option<(User, HeaderValue)>> = Mutex::new(None);

#[tauri::command]
pub fn vndb_account(disconnect: bool) -> Option<String> {
    let mut account = ACCOUNT.lock();
    if disconnect {
        *account = None;
    }
    account.as_ref().map(|(u, _)| u.username.clone())
}

#[tauri::command]
pub async fn vndb_login(token: String) -> Result<String> {
    let Ok(mut auth) = HeaderValue::from_str(&format!("Token {}", token.trim())) else {
        return msg("Invalid VNDB token.");
    };
    auth.set_sensitive(true);
    let res = http()
        .get("https://api.vndb.org/kana/authinfo")
        .header("Authorization", auth.clone())
        .send()
        .await?;
    if !res.status().is_success() {
        return msg(format!(
            "VNDB sign-in failed ({}). Check the token.",
            res.status()
        ));
    }
    let user: User = res.json().await?;
    if user.permissions != ["listread"] {
        return msg("Create a VNDB token with only the listread permission.");
    }
    let name = user.username.clone();
    *ACCOUNT.lock() = Some((user, auth));
    Ok(name)
}

#[tauri::command]
pub async fn vndb_list(page: u32) -> Result<Value> {
    let Some((id, auth)) = ACCOUNT
        .lock()
        .as_ref()
        .map(|(u, a)| (u.id.clone(), a.clone()))
    else {
        return msg("Sign in to VNDB first.");
    };
    let data = http().post("https://api.vndb.org/kana/ulist")
        .header("Authorization", auth)
        .json(&json!({"user":id,"fields":"id, vote, labels.id, labels.label, vn.title, vn.length_minutes",
            "sort":"lastmod","reverse":true,"results":25,"page":page}))
        .send().await?.error_for_status()?.json().await?;
    Ok(data)
}

// Keep the app, lockfiles and both Arch recipes on the same stable version.
import {readFileSync, writeFileSync} from "node:fs";
import {execFileSync} from "node:child_process";
import {pathToFileURL} from "node:url";

const stable = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/;
export function nextVersion(current, latest, tagged) {
  if (!stable.test(current) || !stable.test(latest)) throw Error("Expected a stable x.y.z version");
  if (tagged) {
    if (current !== latest) throw Error("Refusing to republish an older version");
    return current;
  }
  const a = current.split(".").map(Number);
  const b = latest.split(".").map(Number);
  for (let i = 0; i < 3; i++) {
    if (a[i] > b[i]) return current;
    if (a[i] < b[i]) throw Error("Version is behind the latest tag");
  }
  b[2]++;
  return b.join(".");
}

function setVersion(version) {
  if (!stable.test(version)) throw Error("Expected a stable x.y.z version");
  const paths = [
    ["package.json", /("version": ")[^"]+/],
    ["package-lock.json", /(^  "version": ")[^"]+/m, /("": \{\s+"name": "kestrel",\s+"version": ")[^"]+/],
    ["src-tauri/tauri.conf.json", /("version": ")[^"]+/],
    ["src-tauri/Cargo.toml", /(^version = ")[^"]+/m],
    ["src-tauri/Cargo.lock", /(\[\[package\]\]\s+name = "kestrel"\s+version = ")[^"]+/],
    ["packaging/arch/PKGBUILD", /(^pkgver=).+/m],
    ["packaging/arch/PKGBUILD-bin", /(^pkgver=).+/m]
  ];
  const changes = paths.map(([file, ...patterns]) => {
    const before = readFileSync(file, "utf8");
    let after = before;
    for (const pattern of patterns) {
      if (!pattern.test(after)) throw Error("Missing version in " + file);
      after = after.replace(pattern, (_, prefix) => prefix + version);
    }
    return {file, before, after};
  });
  for (const {file, before, after} of changes) if (before !== after) writeFileSync(file, after);
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  let version = process.argv[2];
  if (version === "--auto") {
    const current = JSON.parse(readFileSync("package.json", "utf8")).version;
    const git = (...args) => execFileSync("git", args, {encoding:"utf8"}).trim().split("\n");
    const latest = git("tag", "--sort=-v:refname").find(t => t.startsWith("v") && stable.test(t.slice(1)));
    const tagged = git("tag", "--points-at", "HEAD").includes("v" + current);
    version = nextVersion(current, latest?.slice(1) ?? "0.0.0", tagged);
  }
  setVersion(version);
  console.log(version);
}

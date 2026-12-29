//! The auto updater. It reads the newest release of the app's GitHub repo,
//! downloads its `fire-maker.exe`, checks it, swaps it for the running exe and
//! restarts. A private repo needs a GitHub token, set in Settings.

use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};

pub const REPO: &str = "ayoubjardak-stack/bedrock-addon-maker";
/// The release file the updater downloads. Attach it to every release.
pub const ASSET: &str = "fire-maker.exe";

#[derive(Clone, Debug)]
pub struct Release {
    pub version: String,
    pub notes: String,
    /// The API address of the file (works for private repos with a token).
    api_url: String,
    /// The browser address of the file (public repos).
    download_url: String,
    /// "sha256:..." as GitHub reports it, when it does.
    digest: Option<String>,
}

fn parts(v: &str) -> Vec<u64> {
    v.trim().trim_start_matches(['v', 'V']).split(['.', '-', '+']).take(3).map(|p| p.parse().unwrap_or(0)).collect()
}

/// True when version `a` is newer than `b`, like "v0.8.0" over "0.7.0".
pub fn newer(a: &str, b: &str) -> bool {
    let (mut x, mut y) = (parts(a), parts(b));
    x.resize(3, 0);
    y.resize(3, 0);
    x > y
}

/// Reads GitHub's answer for a release.
pub fn parse_release(v: &Value) -> Result<Release, String> {
    let version = v["tag_name"].as_str().ok_or("The newest release has no version tag.")?.to_string();
    let asset = v["assets"]
        .as_array()
        .and_then(|a| a.iter().find(|x| x["name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case(ASSET))))
        .ok_or_else(|| format!("Release {version} has no {ASSET} file attached."))?;
    Ok(Release {
        notes: v["body"].as_str().unwrap_or_default().trim().to_string(),
        api_url: asset["url"].as_str().unwrap_or_default().to_string(),
        download_url: asset["browser_download_url"].as_str().unwrap_or_default().to_string(),
        digest: asset["digest"].as_str().map(String::from),
        version,
    })
}

/// Checks a download before it replaces the app.
pub fn verify(bytes: &[u8], digest: Option<&str>) -> Result<(), String> {
    if bytes.len() < 1024 || !bytes.starts_with(b"MZ") {
        return Err("The download isn't a Windows program.".into());
    }
    if let Some(d) = digest.and_then(|d| d.strip_prefix("sha256:")) {
        let got: String = Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect();
        if !got.eq_ignore_ascii_case(d) {
            return Err("The download is damaged (its checksum doesn't match). Try again.".into());
        }
    }
    Ok(())
}

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent(concat!("fire-maker-updater/", env!("CARGO_PKG_VERSION")))
        .timeout(std::time::Duration::from_secs(300))
        .build()
        .map_err(|e| e.to_string())
}

fn with_token(req: reqwest::RequestBuilder, token: &str) -> reqwest::RequestBuilder {
    let req = req.header("X-GitHub-Api-Version", "2022-11-28");
    if token.trim().is_empty() {
        req
    } else {
        req.bearer_auth(token.trim())
    }
}

async fn latest(token: &str) -> Result<Option<Release>, String> {
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let resp = with_token(client()?.get(url).header("Accept", "application/vnd.github+json"), token)
        .send()
        .await
        .map_err(|_| "Couldn't reach GitHub. Check your internet connection.".to_string())?;
    match resp.status().as_u16() {
        200 => {}
        401 => return Err("GitHub refused the token in Settings.".into()),
        404 if token.trim().is_empty() => {
            return Err("No releases found yet. If the repo is still private, make it public or add a GitHub token in Settings.".into())
        }
        404 => return Err("No releases yet, or the token can't read this repo.".into()),
        403 | 429 => return Err("GitHub is limiting requests right now. Try again later.".into()),
        s => return Err(format!("GitHub answered with error {s}.")),
    }
    let v: Value = serde_json::from_slice(&resp.bytes().await.map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let rel = parse_release(&v)?;
    Ok(newer(&rel.version, env!("CARGO_PKG_VERSION")).then_some(rel))
}

async fn download(rel: &Release, token: &str) -> Result<Vec<u8>, String> {
    let c = client()?;
    // With a token, the API address works for private repos too.
    let req = if !token.trim().is_empty() && !rel.api_url.is_empty() {
        with_token(c.get(&rel.api_url), token).header("Accept", "application/octet-stream")
    } else {
        c.get(&rel.download_url)
    };
    let resp = req.send().await.map_err(|_| "The download failed. Check your internet connection.".to_string())?;
    if !resp.status().is_success() {
        return Err(format!("The download failed (error {}).", resp.status().as_u16()));
    }
    let bytes = resp.bytes().await.map_err(|_| "The download was cut off. Try again.".to_string())?.to_vec();
    verify(&bytes, rel.digest.as_deref())?;
    Ok(bytes)
}

fn old_path(exe: &Path) -> PathBuf {
    exe.with_extension("old.exe")
}

/// Puts `bytes` where `exe` is. The running exe can't be overwritten on Windows, but it can be
/// renamed, so it moves aside first and is deleted on the next start.
pub fn swap(exe: &Path, bytes: &[u8]) -> Result<(), String> {
    let new = exe.with_extension("new.exe");
    let old = old_path(exe);
    let no_write =
        |e: std::io::Error| format!("Couldn't write the update next to the app ({e}). If the app is in Program Files, install it again with the installer.");
    std::fs::write(&new, bytes).map_err(no_write)?;
    let _ = std::fs::remove_file(&old);
    if let Err(e) = std::fs::rename(exe, &old) {
        let _ = std::fs::remove_file(&new);
        return Err(no_write(e));
    }
    if let Err(e) = std::fs::rename(&new, exe) {
        let _ = std::fs::rename(&old, exe); // put the old one back
        let _ = std::fs::remove_file(&new);
        return Err(no_write(e));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(exe, std::fs::Permissions::from_mode(0o755));
    }
    Ok(())
}

/// Deletes the exe an earlier update left behind.
pub fn clean_up() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::fs::remove_file(old_path(&exe));
    }
}

/// Starts the new exe and ends this one.
pub fn restart() -> ! {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe).spawn();
    }
    std::process::exit(0);
}

/// Keeps the version in Windows' "Installed apps" list right after an update.
fn note_version(version: &str) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let v = version.trim_start_matches(['v', 'V']);
        let _ = std::process::Command::new("reg")
            .args(["add", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\FireMaker", "/v", "DisplayVersion", "/d", v, "/f"])
            .creation_flags(0x0800_0000) // no console window
            .status();
    }
    #[cfg(not(windows))]
    let _ = version;
}

fn runtime() -> Result<tokio::runtime::Runtime, String> {
    tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())
}

/// Looks for a newer release on its own thread.
pub fn start_check(token: String) -> Receiver<Result<Option<Release>, String>> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let _ = tx.send(runtime().and_then(|rt| rt.block_on(latest(&token))));
    });
    rx
}

/// Downloads and installs a release on its own thread. Ok means: restart to use it.
pub fn start_install(rel: Release, token: String) -> Receiver<Result<(), String>> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let result = (|| {
            let bytes = runtime()?.block_on(download(&rel, &token))?;
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            swap(&exe, &bytes)?;
            note_version(&rel.version);
            Ok(())
        })();
        let _ = tx.send(result);
    });
    rx
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn compares_versions() {
        assert!(newer("v0.8.0", "0.7.0"));
        assert!(newer("1.0.0", "0.9.9"));
        assert!(newer("v0.7.1", "0.7.0"));
        assert!(!newer("v0.7.0", "0.7.0"));
        assert!(!newer("0.6.9", "0.7.0"));
        assert!(newer("v0.10.0", "0.9.0"));
    }

    #[test]
    fn reads_a_release() {
        let v = json!({ "tag_name": "v0.8.0", "body": "New things", "assets": [
            { "name": "FireMakerSetup-0.8.0.exe", "url": "u1", "browser_download_url": "b1" },
            { "name": "fire-maker.exe", "url": "u2", "browser_download_url": "b2", "digest": "sha256:ab" },
        ]});
        let r = parse_release(&v).unwrap();
        assert_eq!(r.version, "v0.8.0");
        assert_eq!(r.api_url, "u2");
        assert_eq!(r.digest.as_deref(), Some("sha256:ab"));
        let none = json!({ "tag_name": "v0.8.0", "assets": [] });
        assert!(parse_release(&none).unwrap_err().contains("fire-maker.exe"));
    }

    #[test]
    fn checks_downloads() {
        let mut exe = b"MZ".to_vec();
        exe.resize(4096, 7);
        let sum: String = Sha256::digest(&exe).iter().map(|b| format!("{b:02x}")).collect();
        assert!(verify(&exe, Some(&format!("sha256:{sum}"))).is_ok());
        assert!(verify(&exe, None).is_ok());
        assert!(verify(&exe, Some("sha256:00")).is_err());
        assert!(verify(b"<html>not found</html>", None).is_err());
    }

    #[test]
    fn swaps_the_exe() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("fire-maker.exe");
        std::fs::write(&exe, b"old").unwrap();
        swap(&exe, b"new").unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"new");
        assert_eq!(std::fs::read(old_path(&exe)).unwrap(), b"old");
        assert!(!exe.with_extension("new.exe").exists());
        // A second update replaces the leftover from the first.
        swap(&exe, b"newer").unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"newer");
    }
}

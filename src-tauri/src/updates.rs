//! App updates from this repository's GitHub releases. The newest release's tag (`v0.2.0`)
//! is compared with this app's version; if it is newer, its `*-setup.exe` is downloaded and
//! run in passive mode, and the app closes so the installer can replace it.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::state::AppState;

const LATEST_API: &str = "https://api.github.com/repos/Klobay/Checkpoint/releases/latest";
/// Where a portable copy downloads its new version.
pub const RELEASES_PAGE: &str = "https://github.com/Klobay/Checkpoint/releases/latest";

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub version: String,
    pub notes: Option<String>,
    pub date: Option<String>,
    /// This copy runs without being installed: the update is downloaded by hand.
    pub portable: bool,
}

/// A newer release and the installer to download for it.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub info: UpdateInfo,
    pub installer: Option<Asset>,
}

#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct Asset {
    pub name: String,
    pub browser_download_url: String,
    /// `sha256:<hex>`, worked out by GitHub when the file was uploaded.
    #[serde(default)]
    pub digest: Option<String>,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    body: Option<String>,
    published_at: Option<String>,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Default)]
pub struct Pending(pub Mutex<Option<Found>>);

/// The release, if it is newer than `current`. Tags may or may not start with `v`.
fn newer(release: Release, current: &semver::Version, portable: bool) -> Option<Found> {
    let version = semver::Version::parse(release.tag_name.trim().trim_start_matches(['v', 'V'])).ok()?;
    if version <= *current {
        return None;
    }
    let installer = release.assets.into_iter().find(|a| a.name.to_ascii_lowercase().ends_with("-setup.exe"));
    let notes = release.body.map(|b| b.trim().to_string()).filter(|b| !b.is_empty());
    Some(Found {
        info: UpdateInfo { version: version.to_string(), notes, date: release.published_at, portable },
        installer,
    })
}

/// An installed copy sits next to the NSIS uninstaller or under Program Files (MSI).
/// Anything else is the portable .exe, which the installer would not replace.
pub fn is_installed_at(exe: &Path, program_dirs: &[PathBuf]) -> bool {
    let dir = exe.parent().unwrap_or(exe);
    dir.join("uninstall.exe").is_file() || program_dirs.iter().any(|p| !p.as_os_str().is_empty() && exe.starts_with(p))
}

fn portable() -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    let dirs: Vec<PathBuf> = ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"]
        .iter()
        .filter_map(|v| std::env::var_os(v).map(PathBuf::from))
        .collect();
    !is_installed_at(&exe, &dirs)
}

/// Whether the downloaded `bytes` are the file GitHub has.
pub fn verify(bytes: &[u8], digest: Option<&str>) -> Result<(), String> {
    use sha2::{Digest, Sha256};
    let expected = digest.and_then(|d| d.trim().strip_prefix("sha256:")).ok_or(
        "This update can't be checked, so it wasn't installed. Download it from the releases page.",
    )?;
    if hex::encode(Sha256::digest(bytes)).eq_ignore_ascii_case(expected.trim()) {
        Ok(())
    } else {
        Err("The update didn't download correctly, so it wasn't installed. Try again.".into())
    }
}

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent(concat!("Checkpoint/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| e.to_string())
}

/// Ask GitHub for the newest release. Remembers a newer one for `install_update` and tells
/// the window (`update-available`).
pub async fn check(app: &AppHandle) -> Result<Option<UpdateInfo>, String> {
    let offline = |e: reqwest::Error| {
        format!("Couldn't check for updates. Check your internet connection and try again. Details: {e}")
    };
    let resp = client()?
        .get(LATEST_API)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(offline)?;
    // No release published yet.
    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    let release: Release = resp.error_for_status().map_err(offline)?.json().await.map_err(offline)?;
    let found = newer(release, &app.package_info().version, portable());
    let out = found.as_ref().map(|f| f.info.clone());
    *app.state::<Pending>().0.lock().unwrap() = found;
    if let Some(i) = &out {
        let _ = app.emit("update-available", i.clone());
    }
    Ok(out)
}

#[tauri::command]
pub async fn check_update(app: AppHandle) -> Result<Option<UpdateInfo>, String> {
    check(&app).await
}

/// The update found earlier this session, if any.
#[tauri::command]
pub fn pending_update(pending: State<'_, Pending>) -> Option<UpdateInfo> {
    pending.0.lock().unwrap().as_ref().map(|f| f.info.clone())
}

#[derive(Serialize, Clone)]
struct UpdateProgress {
    done: u64,
    total: Option<u64>,
}

/// Download the pending update's installer, run it, and close so it can replace the app.
/// The installer starts Checkpoint again when it is done.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    if portable() {
        return Err("This copy of Checkpoint is portable, so it can't update itself. Download the new version from the releases page.".into());
    }
    let found = app.state::<Pending>().0.lock().unwrap().clone();
    let found = match found {
        Some(f) => f,
        None => {
            check(&app).await?;
            app.state::<Pending>().0.lock().unwrap().clone().ok_or("Checkpoint is already up to date.")?
        }
    };
    let asset = found.installer.ok_or(
        "This release has no installer to download. Download it from the releases page instead.",
    )?;

    let failed = |e: String| format!("The update couldn't be downloaded. Try again in a moment. Details: {e}");
    let mut resp = client()?
        .get(&asset.browser_download_url)
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| failed(e.to_string()))?;
    let total = resp.content_length();
    let mut bytes = Vec::with_capacity(total.unwrap_or(0) as usize);
    while let Some(chunk) = resp.chunk().await.map_err(|e| failed(e.to_string()))? {
        bytes.extend_from_slice(&chunk);
        let _ = app.emit("update-progress", UpdateProgress { done: bytes.len() as u64, total });
    }
    verify(&bytes, asset.digest.as_deref())?;
    let path = std::env::temp_dir().join(&asset.name);
    tokio::fs::write(&path, &bytes).await.map_err(|e| failed(e.to_string()))?;

    // Setup ends a Checkpoint that is still running: finish a backup or switch first.
    let state = app.state::<Arc<AppState>>().inner().clone();
    tauri::async_runtime::spawn_blocking(move || drop(crate::quit::when_idle(&state.work, crate::quit::PATIENCE)))
        .await
        .map_err(|e| e.to_string())?;
    // The same flags the Tauri updater uses: /P passive (progress only), /UPDATE update in place,
    // /R start Checkpoint again when done.
    std::process::Command::new(&path)
        .args(["/P", "/UPDATE", "/R"])
        .spawn()
        .map_err(|e| format!("The update couldn't be started. Run {} yourself. Details: {e}", path.display()))?;
    app.exit(0);
    Ok(())
}

/// Open the latest release in the browser, for portable copies.
#[tauri::command]
pub fn open_releases_page(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    app.opener().open_url(RELEASES_PAGE, None::<&str>).map_err(|e| e.to_string())
}

/// Check at startup and once a day while the app runs, when the setting is on.
pub fn start(app: AppHandle, state: Arc<AppState>) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(5)).await;
        loop {
            if state.settings().auto_update_check {
                let _ = check(&app).await;
            }
            tokio::time::sleep(std::time::Duration::from_secs(24 * 3600)).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str, assets: &[&str]) -> Release {
        Release {
            tag_name: tag.into(),
            body: Some("  Covers for more games  ".into()),
            published_at: Some("2026-12-19T10:00:00Z".into()),
            assets: assets
                .iter()
                .map(|n| Asset { name: n.to_string(), browser_download_url: format!("https://example.invalid/{n}"), digest: None })
                .collect(),
        }
    }

    fn v(s: &str) -> semver::Version {
        semver::Version::parse(s).unwrap()
    }

    #[test]
    fn newer_tag_is_an_update_with_its_setup_exe() {
        let f = newer(release("v0.2.0", &["Checkpoint_0.2.0_x64_portable.exe", "Checkpoint_0.2.0_x64-setup.exe"]), &v("0.1.0"), false).unwrap();
        assert_eq!(f.info.version, "0.2.0");
        assert_eq!(f.info.notes.as_deref(), Some("Covers for more games"));
        assert_eq!(f.installer.unwrap().name, "Checkpoint_0.2.0_x64-setup.exe");
    }

    #[test]
    fn same_or_older_tag_is_not_an_update() {
        assert_eq!(newer(release("v0.2.0", &[]), &v("0.2.0"), false), None);
        assert_eq!(newer(release("0.1.9", &[]), &v("0.2.0"), false), None);
    }

    #[test]
    fn versions_compare_as_numbers_not_text() {
        assert!(newer(release("v0.10.0", &[]), &v("0.9.0"), false).is_some());
    }

    #[test]
    fn tag_that_is_not_a_version_is_ignored() {
        assert_eq!(newer(release("latest", &[]), &v("0.1.0"), false), None);
    }

    #[test]
    fn release_without_installer_still_shows_the_update() {
        let f = newer(release("v0.3.0", &["notes.txt"]), &v("0.2.0"), false).unwrap();
        assert!(f.installer.is_none());
    }

    #[test]
    fn only_the_file_github_has_is_installed() {
        let abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(verify(b"abc", Some(&format!("sha256:{abc}"))), Ok(()));
        assert_eq!(verify(b"abc", Some(&format!("sha256:{}", abc.to_uppercase()))), Ok(()));
        let wrong = verify(b"abd", Some(&format!("sha256:{abc}"))).unwrap_err();
        assert_eq!(wrong, "The update didn't download correctly, so it wasn't installed. Try again.");
        for digest in [None, Some("md5:900150983cd24fb0d6963f7d28e17f72"), Some(abc)] {
            let unchecked = verify(b"abc", digest).unwrap_err();
            assert_eq!(unchecked, "This update can't be checked, so it wasn't installed. Download it from the releases page.");
        }
    }

    #[test]
    fn nsis_install_is_not_portable() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("uninstall.exe"), b"").unwrap();
        assert!(is_installed_at(&dir.path().join("checkpoint.exe"), &[]));
    }

    #[test]
    fn program_files_install_is_not_portable() {
        let pf = PathBuf::from(r"C:\Program Files");
        assert!(is_installed_at(&pf.join("Checkpoint").join("checkpoint.exe"), &[pf]));
    }

    #[test]
    fn loose_exe_is_portable() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("Checkpoint_0.2.0_x64_portable.exe");
        assert!(!is_installed_at(&exe, &[PathBuf::from(r"C:\Program Files"), PathBuf::new()]));
    }

    /// Talks to GitHub. Run with: cargo test -p checkpoint live_latest_release -- --ignored --nocapture
    #[test]
    #[ignore]
    fn live_latest_release() {
        tauri::async_runtime::block_on(async {
            let resp = client().unwrap().get(LATEST_API).send().await.unwrap();
            println!("status {}", resp.status());
            if resp.status().is_success() {
                let r: Release = resp.json().await.unwrap();
                println!("tag {} assets {:?}", r.tag_name, r.assets.iter().map(|a| &a.name).collect::<Vec<_>>());
            }
        });
    }
}

//! Refresh of the save database from the Ludusavi manifest on GitHub, at every launch.
//! The stored ETag makes an unchanged list cost one small request.

use std::sync::Arc;

use checkpoint_core::manifest::{Manifest, ManifestIndex};

use crate::state::{AppState, ManifestData};

const URL: &str = "https://raw.githubusercontent.com/mtkennerly/ludusavi-manifest/master/data/manifest.yaml";

/// Returns the number of games in the database afterwards.
/// `force` skips the ETag so the list is downloaded even if the server says it is unchanged.
pub async fn update(state: Arc<AppState>, force: bool) -> Result<usize, String> {
    let settings = state.settings();
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(120))
        .build()
        .map_err(|e| e.to_string())?;
    let mut req = client.get(URL);
    if let (Some(etag), false) = (&settings.manifest_etag, force) {
        req = req.header("If-None-Match", etag);
    }
    let resp = req.send().await.map_err(|e| {
        format!(
            "Couldn't download the latest game list. Check your internet connection and try again; your saves \
             aren't affected. Details: {e}"
        )
    })?;
    let etag = resp.headers().get("etag").and_then(|v| v.to_str().ok()).map(str::to_string);
    if resp.status() == reqwest::StatusCode::NOT_MODIFIED {
        mark_checked(&state, settings.manifest_etag.clone());
        return Ok(state.manifest().manifest.games.len());
    }
    if !resp.status().is_success() {
        return Err(format!(
            "Couldn't download the latest game list right now. Try again later; Checkpoint keeps using the one it \
             has. Details: HTTP {}",
            resp.status()
        ));
    }
    let yaml = resp.text().await.map_err(|e| {
        format!("The game list download was cut off. Check your internet connection and try again. Details: {e}")
    })?;
    let st = state.clone();
    let count = tauri::async_runtime::spawn_blocking(move || -> Result<usize, String> {
        let manifest = Manifest::from_ludusavi_yaml(&yaml).map_err(|e| e.to_string())?;
        if manifest.games.len() < 1000 {
            return Err("The downloaded game list looks incomplete, so Checkpoint kept the one it has. Try again later.".into());
        }
        manifest.save_gz(&st.store.dir.join("manifest.slim.json.gz")).map_err(|e| e.to_string())?;
        let index = ManifestIndex::new(&manifest);
        let n = manifest.games.len();
        *st.manifest.write().unwrap() = Arc::new(ManifestData { manifest, index, source: "updated".into() });
        Ok(n)
    })
    .await
    .map_err(|e| e.to_string())??;
    mark_checked(&state, etag);
    Ok(count)
}

fn mark_checked(state: &AppState, etag: Option<String>) {
    let mut s = state.settings.lock().unwrap();
    s.manifest_checked = Some(chrono::Utc::now());
    s.manifest_etag = etag;
    let _ = state.store.save_settings(&s);
}

use std::path::PathBuf;
use std::sync::Arc;

use chrono::{DateTime, Utc};
use checkpoint_core::playtime::Playtime;
use checkpoint_core::vault::slug;
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use crate::state::AppState;

type S<'a> = State<'a, Arc<AppState>>;
type R<T> = Result<T, String>;

async fn blocking<T: Send + 'static>(state: S<'_>, f: impl FnOnce(&AppState) -> R<T> + Send + 'static) -> R<T> {
    let st = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || f(&st)).await.map_err(|e| e.to_string())?
}

pub const NO_GAME: &str = "desktop";
pub const THUMB_SUFFIX: &str = ".thumb.png";

pub fn screenshots_root(state: &AppState) -> PathBuf {
    state.store.dir.join("screenshots")
}

pub fn screenshots_dir(state: &AppState, game_key: Option<&str>) -> PathBuf {
    let folder = game_key.map(slug).filter(|s| !s.is_empty()).unwrap_or_else(|| NO_GAME.to_string());
    screenshots_root(state).join(folder)
}

pub fn valid_shot_name(name: &str) -> bool {
    name.ends_with(".png")
        && !name.starts_with('.')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Screenshot {
    pub name: String,
    pub path: PathBuf,
    pub taken: DateTime<Utc>,
    pub size: u64,
}

#[tauri::command]
pub async fn get_playtime(state: S<'_>) -> R<Playtime> {
    blocking(state, |st| Ok(st.store.load_playtime())).await
}

#[tauri::command]
pub async fn set_favorite(app: AppHandle, state: S<'_>, game_key: String, favorite: bool) -> R<()> {
    blocking(state, move |st| {
        let mut keys = st.store.load_favorites();
        keys.retain(|k| *k != game_key);
        if favorite {
            keys.insert(0, game_key);
        }
        st.store.save_favorites(&keys).map_err(|e| e.to_string())
    })
    .await?;
    let _ = app.emit("library-updated", ());
    Ok(())
}

#[tauri::command]
pub async fn list_screenshots(state: S<'_>, game_key: Option<String>) -> R<Vec<Screenshot>> {
    blocking(state, move |st| Ok(read_screenshots(st, game_key.as_deref()))).await
}

fn read_screenshots(state: &AppState, game_key: Option<&str>) -> Vec<Screenshot> {
    let dir = screenshots_dir(state, game_key);
    let mut shots: Vec<Screenshot> = std::fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            if !valid_shot_name(&name) || name.ends_with(THUMB_SUFFIX) {
                return None;
            }
            let meta = e.metadata().ok()?;
            let taken: DateTime<Utc> = meta.modified().ok()?.into();
            Some(Screenshot { name, path: e.path(), taken, size: meta.len() })
        })
        .collect();
    shots.sort_by_key(|s| std::cmp::Reverse(s.taken));
    shots
}

#[tauri::command]
pub fn screenshots_folder(state: S<'_>, game_key: Option<String>) -> R<PathBuf> {
    let dir = screenshots_dir(&state, game_key.as_deref());
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

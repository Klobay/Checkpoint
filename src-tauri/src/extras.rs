use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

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

static PICTURES: OnceLock<PathBuf> = OnceLock::new();

pub fn init_pictures(dir: Option<PathBuf>) {
    if let Some(dir) = dir {
        let _ = PICTURES.set(dir);
    }
}

pub fn screenshots_root(state: &AppState) -> PathBuf {
    match PICTURES.get() {
        Some(pictures) => pictures.join("Checkpoint"),
        None => state.store.dir.join("screenshots"),
    }
}

fn folder_slug(game_key: Option<&str>) -> String {
    game_key.map(slug).filter(|s| !s.is_empty()).unwrap_or_else(|| NO_GAME.to_string())
}

pub fn folder_name(title: &str) -> String {
    let clean: String = title
        .chars()
        .map(|c| if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control() { ' ' } else { c })
        .collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let clean = clean.trim_end_matches(['.', ' ']).to_string();
    let reserved = ["CON", "PRN", "AUX", "NUL"].contains(&clean.to_ascii_uppercase().as_str())
        || (clean.len() == 4
            && clean.get(..3).is_some_and(|p| ["COM", "LPT"].contains(&p.to_ascii_uppercase().as_str()))
            && clean.as_bytes()[3].is_ascii_digit());
    if clean.is_empty() || reserved {
        String::new()
    } else {
        clean.chars().take(80).collect::<String>().trim_end_matches(['.', ' ']).to_string()
    }
}

pub fn screenshots_dir(state: &AppState, game_key: Option<&str>) -> PathBuf {
    let folder = match game_key {
        None => "Desktop".to_string(),
        Some(key) => state
            .title_for(key)
            .map(|t| folder_name(&t))
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| folder_slug(Some(key))),
    };
    let dir = screenshots_root(state).join(folder);
    adopt_old_screenshots(state, game_key, &dir);
    dir
}

pub fn thumbs_dir(state: &AppState, game_key: Option<&str>) -> PathBuf {
    state.store.dir.join("screenshot-thumbs").join(folder_slug(game_key))
}

pub fn thumb_name(name: &str) -> String {
    format!("{}{THUMB_SUFFIX}", name.trim_end_matches(".png"))
}

fn adopt_old_screenshots(state: &AppState, game_key: Option<&str>, dir: &std::path::Path) {
    let old = state.store.dir.join("screenshots").join(folder_slug(game_key));
    if old == dir || !old.is_dir() {
        return;
    }
    let Ok(entries) = std::fs::read_dir(&old) else { return };
    let thumbs = thumbs_dir(state, game_key);
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !valid_shot_name(&name) {
            continue;
        }
        let target = if name.ends_with(THUMB_SUFFIX) { thumbs.join(&name) } else { dir.join(&name) };
        if target.exists() || target.parent().is_some_and(|p| std::fs::create_dir_all(p).is_err()) {
            continue;
        }
        if std::fs::rename(entry.path(), &target).is_err() && std::fs::copy(entry.path(), &target).is_ok() {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    let _ = std::fs::remove_dir(&old);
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

#[cfg(test)]
mod tests {
    use super::folder_name;

    #[test]
    fn folder_names_are_safe_on_windows() {
        assert_eq!(folder_name("Elden Ring"), "Elden Ring");
        assert_eq!(folder_name("Halo: Reach"), "Halo Reach");
        assert_eq!(folder_name("What/If?"), "What If");
        assert_eq!(folder_name("Trailing dots..."), "Trailing dots");
        assert_eq!(folder_name("CON"), "");
        assert_eq!(folder_name("com1"), "");
        assert_eq!(folder_name("Café"), "Café");
        assert_eq!(folder_name("   "), "");
    }
}

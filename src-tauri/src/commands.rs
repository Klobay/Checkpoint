//! Commands invoked from the UI. Heavy work runs on a blocking thread.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use checkpoint_core::archive::ArchiveReader;
use checkpoint_core::library::{self as core_library, ActivityEntry, ActivityKind, CustomGame, RemovedGame, Settings};
use checkpoint_core::restore::{self, RestoreOutcome, RestorePlan};
use checkpoint_core::vault::{slug, BackupEntry, BackupKind};
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_opener::OpenerExt;

use crate::state::{emit_progress, AppState, LibraryPayload};

type S<'a> = State<'a, Arc<AppState>>;
type R<T> = Result<T, String>;

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> R<T> + Send + 'static) -> R<T> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?
}

fn library_changed(app: &AppHandle) {
    let _ = app.emit("library-updated", ());
}

#[tauri::command]
pub async fn get_library(state: S<'_>) -> R<LibraryPayload> {
    let st = state.inner().clone();
    blocking(move || Ok(st.library())).await
}

#[tauri::command]
pub async fn scan(app: AppHandle, state: S<'_>) -> R<LibraryPayload> {
    let st = state.inner().clone();
    blocking(move || Ok(st.scan(&app))).await
}

#[tauri::command]
pub async fn backup_game(app: AppHandle, state: S<'_>, key: String, label: Option<String>) -> R<Option<BackupEntry>> {
    let st = state.inner().clone();
    let a = app.clone();
    let r = blocking(move || st.backup_if_new(&a, &key, label, BackupKind::Manual)).await;
    library_changed(&app);
    r
}

#[tauri::command]
pub async fn backup_all_changed(app: AppHandle, state: S<'_>) -> R<Vec<BackupEntry>> {
    let st = state.inner().clone();
    let a = app.clone();
    let r = blocking(move || Ok(st.backup_changed(&a, BackupKind::Manual))).await;
    library_changed(&app);
    r
}

#[tauri::command]
pub async fn list_backups(state: S<'_>, game_key: Option<String>) -> R<Vec<BackupEntry>> {
    let st = state.inner().clone();
    blocking(move || {
        let all = st.vault()?.list().map_err(|e| e.to_string())?;
        Ok(match game_key {
            Some(k) => all.into_iter().filter(|e| e.game_key == k).collect(),
            None => all,
        })
    })
    .await
}

#[tauri::command]
pub async fn set_backup_label(app: AppHandle, state: S<'_>, id: String, label: Option<String>) -> R<BackupEntry> {
    let st = state.inner().clone();
    let r = blocking(move || st.vault()?.set_label(&id, label).map_err(|e| e.to_string())).await;
    library_changed(&app);
    r
}

#[tauri::command]
pub async fn set_backup_pinned(app: AppHandle, state: S<'_>, id: String, pinned: bool) -> R<BackupEntry> {
    let st = state.inner().clone();
    let r = blocking(move || st.vault()?.set_pinned(&id, pinned).map_err(|e| e.to_string())).await;
    library_changed(&app);
    r
}

#[tauri::command]
pub async fn delete_backup(app: AppHandle, state: S<'_>, id: String) -> R<()> {
    let st = state.inner().clone();
    let r = blocking(move || {
        let _w = st.working();
        let v = st.vault()?;
        let e = v.get(&id).map_err(|e| e.to_string())?;
        v.delete(&id).map_err(|e| e.to_string())?;
        st.activity(ActivityKind::Backup, &format!("Backup of {} deleted", e.title), &e.created.to_rfc3339(), true);
        Ok(())
    })
    .await;
    library_changed(&app);
    r
}

/// Copy a backup out of the vault (e.g. to a USB drive). Returns the written path.
#[tauri::command]
pub async fn export_backup(state: S<'_>, id: String, dest: PathBuf) -> R<PathBuf> {
    let st = state.inner().clone();
    blocking(move || {
        let e = st.vault()?.get(&id).map_err(|e| e.to_string())?;
        let target = if dest.is_dir() {
            dest.join(format!("{}-{}.checkpoint", slug(&e.title), e.created.format("%Y%m%d-%H%M")))
        } else {
            dest
        };
        // A whole copy, so it opens on any PC without this history folder.
        checkpoint_core::archive::write_standalone(&e.path, &target).map_err(|err| format!("Couldn't export the backup. {err}"))?;
        st.activity(ActivityKind::Backup, &format!("{} exported", e.title), &target.to_string_lossy(), true);
        Ok(target)
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportPreview {
    pub path: PathBuf,
    pub title: String,
    pub archive_key: String,
    /// Library game this archive belongs to (after identification).
    pub matched_key: Option<String>,
    /// How it was identified: "key", "steam", "gog", "title" or none.
    pub matched_by: Option<String>,
    pub installed: bool,
    pub install_dir: Option<PathBuf>,
    pub steam_id: Option<u32>,
    pub label: Option<String>,
    pub created: chrono::DateTime<chrono::Utc>,
    pub machine: String,
    pub file_count: usize,
    pub size: u64,
    pub roots: Vec<String>,
    pub has_registry: bool,
    pub in_vault: bool,
}

#[tauri::command]
pub async fn inspect_archive(state: S<'_>, path: PathBuf) -> R<ImportPreview> {
    let st = state.inner().clone();
    blocking(move || {
        let mut reader = ArchiveReader::open(&path).map_err(|e| e.to_string())?;
        reader.verify().map_err(|e| e.to_string())?;
        let m = reader.manifest;
        let md = st.manifest();
        let (key, by) = if md.manifest.games.contains_key(&m.game.key) {
            (Some(m.game.key.clone()), Some("key"))
        } else if let Some(k) = m.game.steam.and_then(|id| md.index.by_steam(id)) {
            (Some(k.to_string()), Some("steam"))
        } else if let Some(k) = m.game.gog.and_then(|id| md.index.by_gog(id)) {
            (Some(k.to_string()), Some("gog"))
        } else if let Some(k) = md.index.by_title(&m.game.title) {
            (Some(k.to_string()), Some("title"))
        } else {
            // Custom or unknown game: identified by its own key if it's in the library.
            let known = st.scanned.lock().unwrap().iter().any(|g| g.info.key == m.game.key);
            (known.then(|| m.game.key.clone()), known.then_some("key"))
        };
        let scanned = key.as_ref().and_then(|k| st.scanned.lock().unwrap().iter().find(|g| &g.info.key == k).cloned());
        let installed = scanned.as_ref().is_some_and(|g| !g.info.install_dir.as_os_str().is_empty());
        let vault_dir = st.vault_dir();
        Ok(ImportPreview {
            title: scanned.as_ref().map(|g| g.info.title.clone()).unwrap_or_else(|| m.game.title.clone()),
            archive_key: m.game.key.clone(),
            steam_id: m.game.steam.or_else(|| key.as_ref().and_then(|k| st.steam_id(k))),
            matched_by: by.map(str::to_string),
            installed,
            install_dir: scanned.filter(|_| installed).map(|g| g.info.install_dir),
            matched_key: key,
            label: m.label.clone(),
            created: m.created,
            machine: m.source.machine.clone(),
            file_count: m.files.len(),
            size: m.total_size(),
            roots: m.roots.iter().map(|r| r.template.clone()).collect(),
            has_registry: m.registry.is_some(),
            in_vault: path.starts_with(&vault_dir),
            path,
        })
    })
    .await
}

/// Copy an archive into the vault so it's kept with the other versions.
#[tauri::command]
pub async fn import_archive(app: AppHandle, state: S<'_>, path: PathBuf) -> R<BackupEntry> {
    let st = state.inner().clone();
    let r = blocking(move || {
        let _w = st.working();
        let e = st.vault()?.import(&path).map_err(|e| e.to_string())?;
        st.activity(ActivityKind::Import, &format!("{} archive imported", e.title), &path.to_string_lossy(), true);
        Ok(e)
    })
    .await;
    library_changed(&app);
    r
}

#[tauri::command]
pub async fn plan_restore(state: S<'_>, archive: PathBuf, game_key: Option<String>, overrides: HashMap<usize, PathBuf>) -> R<RestorePlan> {
    let st = state.inner().clone();
    blocking(move || {
        let key = match game_key {
            Some(k) => k,
            None => ArchiveReader::open(&archive).map_err(|e| e.to_string())?.manifest.game.key,
        };
        let ctx = st.restore_context(&key);
        restore::plan(&archive, &ctx, &overrides).map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
pub async fn apply_restore(app: AppHandle, state: S<'_>, plan: RestorePlan, safety: bool) -> R<RestoreOutcome> {
    let st = state.inner().clone();
    let a = app.clone();
    let r = blocking(move || {
        let vault = st.vault()?;
        let title = plan.game.title.clone();
        st.not_while_running(&plan.game.key, "restore")?;
        let w = st.working();
        let out = restore::apply(&plan, &vault, st.platform.as_ref(), safety, &mut |d, t| {
            emit_progress(&a, "restore", d, t.max(1), &title)
        })
        .map_err(|e| e.to_string())?;
        st.settle(&plan.game.key);
        drop(w);
        match &out.failed {
            None => st.activity(
                ActivityKind::Restore,
                &format!("{title} restored"),
                &format!("{} files written, {} unchanged", out.written, out.skipped),
                true,
            ),
            Some(err) => st.activity(ActivityKind::Error, &format!("Restore of {title} stopped"), err, false),
        }
        st.scan(&a);
        Ok(out)
    })
    .await;
    library_changed(&app);
    r
}

#[tauri::command]
pub async fn undo_restore(app: AppHandle, state: S<'_>, outcome: RestoreOutcome) -> R<()> {
    let st = state.inner().clone();
    let a = app.clone();
    let r = blocking(move || {
        let vault = st.vault()?;
        let key = outcome.safety_backup.as_ref().map(|b| b.game_key.clone());
        if let Some(key) = &key {
            st.not_while_running(key, "undo the restore")?;
        }
        let w = st.working();
        restore::undo(&outcome, &vault, st.platform.as_ref()).map_err(|e| e.to_string())?;
        if let Some(key) = &key {
            st.settle(key);
        }
        drop(w);
        st.activity(ActivityKind::Restore, "Restore undone", "Your previous saves are back.", true);
        st.scan(&a);
        Ok(())
    })
    .await;
    library_changed(&app);
    r
}

#[tauri::command]
pub async fn add_custom_game(
    app: AppHandle,
    state: S<'_>,
    title: String,
    save_dirs: Vec<PathBuf>,
    install_dir: Option<PathBuf>,
    key: Option<String>,
) -> R<LibraryPayload> {
    let st = state.inner().clone();
    let a = app.clone();
    let r = blocking(move || {
        let title = title.trim().to_string();
        if title.is_empty() {
            return Err("Give the game a name.".into());
        }
        if save_dirs.is_empty() {
            return Err("Choose at least one save folder.".into());
        }
        if let Some(missing) = save_dirs.iter().find(|d| !d.is_dir()) {
            return Err(format!("{} isn't a folder.", missing.display()));
        }
        let key = key.unwrap_or_else(|| {
            st.manifest().index.by_title(&title).map(str::to_string).unwrap_or_else(|| format!("custom:{}", slug(&title)))
        });
        let mut all = st.store.load_custom();
        all.retain(|c| c.key != key);
        // Adding a game by hand is the one way back from a permanent removal.
        let mut removed = st.store.load_removed();
        removed.retain(|r| r.key != key);
        st.store.save_removed(&removed).map_err(|e| e.to_string())?;
        all.push(CustomGame { key, title: title.clone(), save_dirs, install_dir });
        st.save_custom(&all)?;
        st.activity(ActivityKind::Scan, &format!("{title} added"), "Save folders added manually", true);
        Ok(st.scan(&a))
    })
    .await;
    library_changed(&app);
    r
}

#[tauri::command]
pub async fn remove_custom_game(app: AppHandle, state: S<'_>, key: String) -> R<LibraryPayload> {
    let st = state.inner().clone();
    let a = app.clone();
    let r = blocking(move || {
        let mut all = st.store.load_custom();
        all.retain(|c| c.key != key);
        st.save_custom(&all)?;
        Ok(st.scan(&a))
    })
    .await;
    library_changed(&app);
    r
}

/// "Use this folder": a suggested folder becomes one of the game's save folders.
#[tauri::command]
pub async fn use_save_folder(app: AppHandle, state: S<'_>, key: String, path: PathBuf) -> R<LibraryPayload> {
    let st = state.inner().clone();
    let a = app.clone();
    let r = blocking(move || {
        if !path.is_dir() {
            return Err(format!("{} isn't there anymore. Scan again to look for the saves.", path.display()));
        }
        let title = st.title_for(&key).unwrap_or_else(|| key.clone());
        let mut all = st.store.load_custom();
        match all.iter_mut().find(|c| c.key == key) {
            Some(c) if !c.save_dirs.contains(&path) => c.save_dirs.push(path.clone()),
            Some(_) => {}
            None => all.push(CustomGame { key: key.clone(), title: title.clone(), save_dirs: vec![path.clone()], install_dir: None }),
        }
        st.save_custom(&all)?;
        let mut sugg = st.store.load_suggestions();
        sugg.accept(&key, &path);
        st.store.save_suggestions(&sugg).map_err(|e| e.to_string())?;
        st.activity(ActivityKind::Scan, &format!("Save folder added to {title}"), &path.display().to_string(), true);
        Ok(st.scan(&a))
    })
    .await;
    library_changed(&app);
    r
}

/// "Not this one": the folder is never suggested for this game again.
#[tauri::command]
pub async fn reject_save_folder(app: AppHandle, state: S<'_>, key: String, path: PathBuf) -> R<LibraryPayload> {
    let st = state.inner().clone();
    let r = blocking(move || {
        let mut sugg = st.store.load_suggestions();
        sugg.reject(&key, &path);
        st.store.save_suggestions(&sugg).map_err(|e| e.to_string())?;
        Ok(st.library())
    })
    .await;
    library_changed(&app);
    r
}

/// Take a game out of the library. Saves and backups are never touched.
#[tauri::command]
pub async fn remove_game(app: AppHandle, state: S<'_>, key: String, permanent: bool) -> R<LibraryPayload> {
    let st = state.inner().clone();
    let r = blocking(move || {
        let game = st.find_scanned(&key);
        let title = game
            .as_ref()
            .map(|g| g.info.title.clone())
            .or_else(|| st.library().games.into_iter().find(|g| g.key == key).map(|g| g.title))
            .unwrap_or_else(|| key.clone());
        let mut removed = st.store.load_removed();
        removed.retain(|r| r.key != key);
        removed.push(RemovedGame {
            key: key.clone(),
            title: title.clone(),
            permanent,
            at: chrono::Utc::now(),
            signature: game.as_ref().map(core_library::removal_signature).unwrap_or_default(),
        });
        st.store.save_removed(&removed).map_err(|e| e.to_string())?;
        let mut custom = st.store.load_custom();
        if custom.iter().any(|c| c.key == key) {
            custom.retain(|c| c.key != key);
            st.save_custom(&custom)?;
        }
        let how = if permanent { "Removed permanently" } else { "Removed" };
        st.activity(ActivityKind::Scan, &format!("{title} removed"), &format!("{how}. Saves and backups kept."), true);
        Ok(st.library())
    })
    .await;
    library_changed(&app);
    r
}

fn art_kind(banner: Option<bool>) -> crate::art::Kind {
    match banner {
        Some(true) => crate::art::Kind::Banner,
        _ => crate::art::Kind::Cover,
    }
}

/// Use an image the user picked as the game's cover, or its banner when `banner`.
#[tauri::command]
pub async fn set_cover(app: AppHandle, state: S<'_>, key: String, path: PathBuf, banner: Option<bool>) -> R<LibraryPayload> {
    let st = state.inner().clone();
    let r = blocking(move || {
        crate::art::set_custom(&st.art_cache, &key, art_kind(banner), &path)?;
        Ok(st.library())
    })
    .await;
    library_changed(&app);
    r
}

/// Drop the picked cover (or banner) and any cached lookup, so it is found again online.
#[tauri::command]
pub async fn reset_cover(app: AppHandle, state: S<'_>, key: String, banner: Option<bool>) -> R<LibraryPayload> {
    let st = state.inner().clone();
    let r = blocking(move || {
        let kind = art_kind(banner);
        crate::art::clear_custom(&st.art_cache, &key, kind);
        let name = crate::art::cache_name(&key) + if kind == crate::art::Kind::Banner { "-banner" } else { "" };
        for ext in ["jpg", "none"] {
            let _ = std::fs::remove_file(st.art_cache.join(format!("{name}.{ext}")));
        }
        Ok(st.library())
    })
    .await;
    library_changed(&app);
    r
}

#[tauri::command]
pub fn list_removed(state: S<'_>) -> Vec<RemovedGame> {
    let mut all = state.store.load_removed();
    all.sort_by(|a, b| b.at.cmp(&a.at));
    all
}

/// Undo a removal; the next scan shows the game again if it is still on this PC.
#[tauri::command]
pub async fn restore_removed(app: AppHandle, state: S<'_>, key: String) -> R<LibraryPayload> {
    let st = state.inner().clone();
    let a = app.clone();
    let r = blocking(move || {
        let mut removed = st.store.load_removed();
        removed.retain(|r| r.key != key);
        st.store.save_removed(&removed).map_err(|e| e.to_string())?;
        Ok(st.scan(&a))
    })
    .await;
    library_changed(&app);
    r
}

#[tauri::command]
pub async fn search_manifest(state: S<'_>, query: String) -> R<Vec<String>> {
    Ok(state.manifest().index.search(&query, 8).into_iter().map(str::to_string).collect())
}

#[tauri::command]
pub fn get_settings(state: S<'_>) -> Settings {
    state.settings()
}

#[tauri::command]
pub async fn mark_version_seen(state: S<'_>, version: String) -> R<()> {
    let st = state.inner().clone();
    blocking(move || {
        let mut current = st.settings.lock().unwrap();
        if current.last_seen_version == version {
            return Ok(());
        }
        let mut next = current.clone();
        next.last_seen_version = version;
        st.store.save_settings(&next).map_err(|e| e.to_string())?;
        *current = next;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn save_settings(app: AppHandle, state: S<'_>, settings: Settings) -> R<Settings> {
    let st = state.inner().clone();
    let r = blocking(move || {
        if let Some(dir) = &settings.vault_dir {
            checkpoint_core::vault::Vault::open(dir).map_err(|e| e.to_string())?;
        }
        let mut s = settings;
        s.retention = s.retention.clamp(1, 100);
        let mut current = st.settings.lock().unwrap();
        s.last_seen_version = current.last_seen_version.clone();
        // Set by its own command.
        s.second_dir = current.second_dir.clone();
        if let (Some(second), true) = (&s.second_dir, current.vault_dir != s.vault_dir) {
            let first = st.vault_dir_of(&s);
            if checkpoint_core::second_place::overlap(&first, second) {
                return Err("Pick a folder outside your second place, or stop using the second place first.".into());
            }
        }
        let rescan = current.vault_dir != s.vault_dir || current.scan_roots != s.scan_roots || current.download_art != s.download_art;
        st.store.save_settings(&s).map_err(|e| e.to_string())?;
        *current = s.clone();
        drop(current);
        crate::overlay::apply(&s);
        Ok((s, rescan))
    })
    .await;
    if matches!(r, Ok((_, true))) {
        library_changed(&app);
    }
    r.map(|(s, _)| s)
}

#[tauri::command]
pub async fn get_activity(state: S<'_>) -> R<Vec<ActivityEntry>> {
    let st = state.inner().clone();
    blocking(move || Ok(st.store.activity())).await
}

#[tauri::command]
pub fn open_path(app: AppHandle, path: PathBuf) -> R<()> {
    if path.is_file() {
        app.opener().reveal_item_in_dir(&path).map_err(|e| e.to_string())
    } else if path.is_dir() {
        app.opener().open_path(path.to_string_lossy(), None::<&str>).map_err(|e| e.to_string())
    } else {
        Err(format!("{} doesn't exist anymore.", path.display()))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub version: String,
    pub manifest_games: usize,
    pub manifest_source: String,
    pub manifest_checked: Option<chrono::DateTime<chrono::Utc>>,
    pub data_dir: PathBuf,
    pub machine: String,
    /// Installed by the setup, so it can be uninstalled.
    pub can_uninstall: bool,
}

#[tauri::command]
pub fn app_info(app: AppHandle, state: S<'_>) -> AppInfo {
    let m = state.manifest();
    AppInfo {
        version: app.package_info().version.to_string(),
        manifest_games: m.manifest.games.len(),
        manifest_source: m.source.clone(),
        manifest_checked: state.settings().manifest_checked,
        data_dir: state.store.dir.clone(),
        machine: state.platform.machine_name(),
        can_uninstall: crate::uninstall::available(),
    }
}

#[tauri::command]
pub async fn update_manifest(state: S<'_>) -> R<usize> {
    crate::manifest_update::update(state.inner().clone(), true).await
}

/// The archive the app was opened with, once (then cleared).
#[tauri::command]
pub fn startup_archive(state: S<'_>) -> Option<PathBuf> {
    state.startup_archive.lock().unwrap().take()
}

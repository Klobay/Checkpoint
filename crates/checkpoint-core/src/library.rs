//! App state on disk (settings, manually added games, activity log) and the
//! library: scanning everything and turning it into what the UI shows.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

pub use crate::detect::Store;
use crate::detect::{detect_installed, detect_saves_only, find_saves, InstalledGame, SaveSet};
use crate::find::steam_cloud::{add_cloud_folders, cloud_folders};
use crate::manifest::{Manifest, ManifestIndex};
use crate::paths::templatize;
use crate::platform::Platform;
use crate::vault::{fingerprint, in_step, BackupEntry, SlotState, MAIN_SLOT, MAIN_SLOT_NAME};
use crate::Result;

pub const ACTIVITY_CAP: usize = 500;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// `None` = `<Documents>\Checkpoint\Vault`.
    pub vault_dir: Option<PathBuf>,
    /// Every backup is also copied to this folder (see [`crate::second_place`]).
    pub second_dir: Option<PathBuf>,
    /// Extra folders to scan for games installed outside launchers.
    pub scan_roots: Vec<PathBuf>,
    /// Scheduled backup interval; `None` = off.
    pub schedule_hours: Option<u32>,
    /// Also back up every so many minutes while a game runs; `None` = off. Only with
    /// scheduled backups on.
    pub play_backup_minutes: Option<u32>,
    /// Automatic backups kept per save (beyond one a day for a week). Backups made by
    /// hand, pinned ones and the newest of each save are never removed.
    pub retention: usize,
    /// Look up missing cover art online (Steam store, GOG catalog).
    pub download_art: bool,
    /// Folder the Backup page last saved a backup file to.
    pub backup_dir: Option<PathBuf>,
    /// Keep running in the system tray when the window closes.
    pub tray: bool,
    /// Look for a new version of Checkpoint at startup and once a day.
    pub auto_update_check: bool,
    /// Open in console mode: full screen, for a controller.
    pub start_console: bool,
    /// Console mode: sound effects, their volume (0–100), controller vibration, the clock.
    pub console_sounds: bool,
    pub console_volume: u8,
    pub console_vibration: bool,
    pub console_clock: bool,
    /// Console mode: darken the screen when nothing was pressed for a while.
    pub console_dim: bool,
    pub overlay_enabled: bool,
    pub overlay_shortcut: String,
    pub overlay_pad: String,
    /// Freeze running games while the overlay or console mode is in front, so they don't
    /// react to the controller. Single games can differ (see [`AppStore::load_pause_games`]).
    pub pause_games: bool,
    /// The version whose What's new was last shown.
    pub last_seen_version: String,
    pub manifest_checked: Option<DateTime<Utc>>,
    pub manifest_etag: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            vault_dir: None,
            second_dir: None,
            scan_roots: vec![],
            schedule_hours: Some(6),
            play_backup_minutes: Some(15),
            retention: 5,
            download_art: true,
            backup_dir: None,
            tray: false,
            auto_update_check: true,
            start_console: false,
            console_sounds: true,
            console_volume: 70,
            console_vibration: true,
            console_clock: true,
            console_dim: true,
            overlay_enabled: true,
            overlay_shortcut: crate::hotkey::DEFAULT_SHORTCUT.to_string(),
            overlay_pad: crate::hotkey::DEFAULT_PAD_COMBO.to_string(),
            pause_games: true,
            last_seen_version: String::new(),
            manifest_checked: None,
            manifest_etag: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomGame {
    /// `custom:<slug>`, or the key of a detected game to add extra save folders to it.
    pub key: String,
    pub title: String,
    pub save_dirs: Vec<PathBuf>,
    pub install_dir: Option<PathBuf>,
}

/// A game the user took out of the library. Plain removals last until the game's
/// install or saves change; permanent ones until the user adds the game by hand.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemovedGame {
    pub key: String,
    pub title: String,
    pub permanent: bool,
    pub at: DateTime<Utc>,
    /// Install folder and save fingerprint when removed (see [`removal_signature`]).
    #[serde(default)]
    pub signature: String,
}

/// What a plain removal is tied to: where the game is installed and its saves.
pub fn removal_signature(g: &ScannedGame) -> String {
    format!("{}|{}", g.info.install_dir.display(), fingerprint(&g.saves))
}

/// Drop plain removals whose game has changed since (reinstalled, new saves).
pub fn refresh_removed(records: Vec<RemovedGame>, scanned: &[ScannedGame]) -> Vec<RemovedGame> {
    records
        .into_iter()
        .filter(|r| {
            r.permanent || scanned.iter().find(|g| g.info.key == r.key).map_or(String::new(), removal_signature) == r.signature
        })
        .collect()
}

/// The library without removed games. Their backups stay in the vault.
pub fn hide_removed(views: Vec<GameView>, removed: &[RemovedGame]) -> Vec<GameView> {
    views.into_iter().filter(|v| !removed.iter().any(|r| r.key == v.key)).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ActivityKind {
    Scan,
    Backup,
    Restore,
    Import,
    Error,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityEntry {
    pub id: String,
    pub at: DateTime<Utc>,
    pub kind: ActivityKind,
    pub title: String,
    pub detail: String,
    pub ok: bool,
}

/// JSON files in the app's data folder.
pub struct AppStore {
    pub dir: PathBuf,
}

impl AppStore {
    pub fn new(dir: PathBuf) -> AppStore {
        let _ = std::fs::create_dir_all(&dir);
        AppStore { dir }
    }

    fn read<T: for<'de> Deserialize<'de> + Default>(&self, name: &str) -> T {
        let path = self.dir.join(name);
        let Ok(text) = std::fs::read_to_string(&path) else { return T::default() };
        match serde_json::from_str(&text) {
            Ok(v) => v,
            Err(_) => {
                let _ = std::fs::copy(&path, self.dir.join(format!("{name}.unreadable")));
                T::default()
            }
        }
    }

    fn write<T: Serialize + ?Sized>(&self, name: &str, value: &T) -> Result<()> {
        static WRITES: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _guard = WRITES.lock().unwrap_or_else(|e| e.into_inner());
        std::fs::create_dir_all(&self.dir)?;
        let tmp = self.dir.join(format!("{name}.partial"));
        std::fs::write(&tmp, serde_json::to_vec_pretty(value)?)?;
        crate::files::replace(&tmp, &self.dir.join(name))?;
        Ok(())
    }

    pub fn dir(&self) -> &std::path::Path {
        &self.dir
    }
    pub fn write_text(&self, name: &str, text: &str) -> Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        std::fs::write(self.dir.join(name), text)?;
        Ok(())
    }
    pub fn load_settings(&self) -> Settings {
        self.read("settings.json")
    }
    pub fn save_settings(&self, s: &Settings) -> Result<()> {
        self.write("settings.json", s)
    }
    pub fn load_custom(&self) -> Vec<CustomGame> {
        self.read("custom-games.json")
    }
    pub fn save_custom(&self, games: &[CustomGame]) -> Result<()> {
        self.write("custom-games.json", games)
    }
    pub fn load_removed(&self) -> Vec<RemovedGame> {
        self.read("removed.json")
    }
    pub fn save_removed(&self, games: &[RemovedGame]) -> Result<()> {
        self.write("removed.json", games)
    }
    pub fn activity(&self) -> Vec<ActivityEntry> {
        self.read("activity.json")
    }
    pub fn push_activity(&self, kind: ActivityKind, title: &str, detail: &str, ok: bool) -> Result<ActivityEntry> {
        let entry = ActivityEntry {
            id: uuid::Uuid::new_v4().simple().to_string(),
            at: Utc::now(),
            kind,
            title: title.to_string(),
            detail: detail.to_string(),
            ok,
        };
        let mut all = self.activity();
        all.insert(0, entry.clone());
        all.truncate(ACTIVITY_CAP);
        self.write("activity.json", &all)?;
        Ok(entry)
    }
    /// The program the user picked to start each game (game key to path).
    pub fn load_suggestions(&self) -> crate::find::suggestions::Suggestions {
        self.read("suggestions.json")
    }
    pub fn save_suggestions(&self, s: &crate::find::suggestions::Suggestions) -> Result<()> {
        self.write("suggestions.json", s)
    }
    pub fn load_programs(&self) -> BTreeMap<String, PathBuf> {
        self.read("programs.json")
    }
    pub fn save_programs(&self, programs: &BTreeMap<String, PathBuf>) -> Result<()> {
        self.write("programs.json", programs)
    }
    pub fn load_playtime(&self) -> crate::playtime::Playtime {
        self.read("playtime.json")
    }
    pub fn save_playtime(&self, p: &crate::playtime::Playtime) -> Result<()> {
        self.write("playtime.json", p)
    }
    pub fn load_favorites(&self) -> Vec<String> {
        self.read("favorites.json")
    }
    pub fn save_favorites(&self, keys: &[String]) -> Result<()> {
        self.write("favorites.json", keys)
    }
    /// Games whose own choice differs from `Settings::pause_games`.
    pub fn load_pause_games(&self) -> BTreeMap<String, bool> {
        self.read("pause-games.json")
    }
    pub fn save_pause_games(&self, choices: &BTreeMap<String, bool>) -> Result<()> {
        self.write("pause-games.json", choices)
    }
    pub fn load_scan_cache(&self) -> Vec<ScannedGame> {
        self.read("scan-cache.json")
    }
    pub fn save_scan_cache(&self, games: &[ScannedGame]) -> Result<()> {
        self.write("scan-cache.json", games)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScannedGame {
    pub info: InstalledGame,
    pub saves: SaveSet,
    pub steam_id: Option<u32>,
    pub custom: bool,
    /// Folders Steam Cloud lists that exist in more than one place (for the user to confirm).
    #[serde(default)]
    pub cloud_guesses: Vec<PathBuf>,
}

/// A plain-text account of where the last scan looked and what it found, so a wrong
/// "installed" / "not installed" call can be traced on the user's own PC.
pub fn scan_report(platform: &dyn Platform, settings: &Settings, games: &[ScannedGame]) -> String {
    use crate::detect::{folders, steam};
    use crate::platform::Hive;
    let mut out = String::new();
    let mut line = |s: String| {
        out.push_str(&s);
        out.push('\n');
    };
    line(format!("Checkpoint scan report, {}", Utc::now().format("%Y-%m-%d %H:%M UTC")));
    line(String::new());
    line("Where Checkpoint looked".into());
    match steam::steam_root(platform) {
        Some(root) => {
            line(format!("  Steam: {}", root.display()));
            for lib in steam::libraries(&root) {
                line(format!("    library {}", lib.display()));
            }
        }
        None => line("  Steam: not found in the registry".into()),
    }
    let epic = platform.base_context().program_data.map(|p| p.join("Epic/EpicGamesLauncher/Data/Manifests"));
    line(format!("  Epic: {}", epic.filter(|p| p.is_dir()).map_or("no launcher data".into(), |p| p.display().to_string())));
    let gog = platform.reg_subkeys(Hive::LocalMachine, r"SOFTWARE\WOW6432Node\GOG.com\Games").len();
    line(format!("  GOG: {gog} registry entries"));
    let ubi = platform.reg_subkeys(Hive::LocalMachine, r"SOFTWARE\WOW6432Node\Ubisoft\Launcher\Installs").len();
    line(format!("  Ubisoft Connect: {ubi} registry entries"));
    for r in folders::roots(platform, &settings.scan_roots) {
        line(format!("  Folder: {}", r.display()));
    }
    line(String::new());
    line("Installed (a game folder with a program in it)".into());
    for g in games.iter().filter(|g| !matches!(g.info.store, Store::SavesOnly) && !g.info.install_dir.as_os_str().is_empty()) {
        line(format!("  [{}] {} -> {}", g.info.store.as_str(), g.info.title, g.info.install_dir.display()));
    }
    line(String::new());
    line("Not installed (saves found, no game folder)".into());
    for g in games.iter().filter(|g| matches!(g.info.store, Store::SavesOnly)) {
        let where_ = g.saves.roots.first().map(|r| r.path.display().to_string()).unwrap_or_default();
        line(format!("  {} (saves in {})", g.info.title, where_));
    }
    out
}

/// Run detection end to end. `progress` receives short stage descriptions.
pub fn scan(
    platform: &dyn Platform,
    manifest: &Manifest,
    idx: &ManifestIndex,
    settings: &Settings,
    custom: &[CustomGame],
    progress: &mut dyn FnMut(&str),
) -> Vec<ScannedGame> {
    let ctx = platform.base_context();
    progress("Looking for installed games");
    let installed = detect_installed(platform, idx, &settings.scan_roots);
    progress("Finding save files");
    let steam = crate::detect::steam::steam_root(platform);
    let mut out: Vec<ScannedGame> = installed
        .into_iter()
        .map(|g| {
            let mut saves = match manifest.games.get(&g.key) {
                Some(entry) => find_saves(entry, &ctx.for_game(Some(g.root.clone()), Some(g.install_dir.clone()))),
                None => SaveSet::default(),
            };
            saves.registry_keys.retain(|k| platform.reg_export(k).is_some());
            let steam_id = manifest.games.get(&g.key).and_then(|e| e.steam.first().copied()).or_else(|| {
                (g.store == Store::Steam).then(|| g.store_id.as_deref().and_then(|s| s.parse().ok())).flatten()
            });
            let mut cloud_guesses = Vec::new();
            if let (Some(steam), Some(id)) = (&steam, steam_id) {
                let gctx = ctx.for_game(Some(g.root.clone()), Some(g.install_dir.clone()));
                let located = cloud_folders(steam, id, Some(&g.install_dir), &gctx);
                add_cloud_folders(&mut saves, &located, &gctx);
                cloud_guesses = located.ambiguous;
            }
            ScannedGame { info: g, saves, steam_id, custom: false, cloud_guesses }
        })
        .collect();

    progress("Checking for saves of uninstalled games");
    let known: HashSet<String> = out.iter().map(|g| g.info.key.clone()).collect();
    for (key, saves) in detect_saves_only(manifest, &ctx, &known) {
        out.push(ScannedGame {
            steam_id: manifest.games.get(&key).and_then(|e| e.steam.first().copied()),
            info: InstalledGame {
                title: key.clone(),
                key,
                store: Store::SavesOnly,
                store_id: None,
                install_dir: PathBuf::new(),
                root: PathBuf::new(),
                art: None,
            },
            saves,
            custom: false,
            cloud_guesses: Vec::new(),
        });
    }

    for c in custom {
        let pos = match out.iter().position(|g| g.info.key == c.key) {
            Some(p) => p,
            None => {
                out.push(ScannedGame {
                    info: InstalledGame {
                        key: c.key.clone(),
                        title: c.title.clone(),
                        store: Store::Manual,
                        store_id: None,
                        install_dir: c.install_dir.clone().unwrap_or_default(),
                        root: c.install_dir.as_ref().and_then(|d| d.parent().map(PathBuf::from)).unwrap_or_default(),
                        art: None,
                    },
                    saves: SaveSet::default(),
                    steam_id: None,
                    custom: true,
                    cloud_guesses: Vec::new(),
                });
                out.len() - 1
            }
        };
        let g = &mut out[pos];
        g.custom = true;
        let gctx = ctx.for_game(None, c.install_dir.clone());
        for d in &c.save_dirs {
            if d.is_dir() {
                g.saves.add_dir(&templatize(d, &gctx), d);
            }
        }
    }
    out.sort_by_key(|g| g.info.title.to_lowercase());
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GameStatus {
    /// Latest backup matches the saves on disk.
    Protected,
    /// Saves changed since the latest backup.
    Changed,
    /// Saves exist but were never backed up.
    NeverBackedUp,
    /// No saves on disk, but backups exist (e.g. a new PC).
    Restorable,
    /// No saves found and no backups.
    NoSaves,
    /// The save folder changed in a way Checkpoint can't place; the user decides.
    NeedsReview,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RootView {
    pub template: String,
    pub path: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameView {
    pub key: String,
    pub title: String,
    pub store: Store,
    pub store_id: Option<String>,
    pub steam_id: Option<u32>,
    pub installed: bool,
    /// The user picked this game's cover image themselves (filled in by the app).
    #[serde(default)]
    pub custom_cover: bool,
    /// The user picked this game's banner image themselves (filled in by the app).
    #[serde(default)]
    pub custom_banner: bool,
    pub install_dir: Option<PathBuf>,
    pub has_art: bool,
    pub roots: Vec<RootView>,
    pub registry_keys: Vec<String>,
    pub size: u64,
    pub file_count: usize,
    pub last_modified: Option<DateTime<Utc>>,
    pub last_backup: Option<DateTime<Utc>>,
    pub backup_count: usize,
    pub status: GameStatus,
    pub custom: bool,
    /// Name of the save that is in the game's folder now.
    pub active_save: String,
    pub save_count: usize,
    /// False for Xbox app games: their saves live in a store that can't be swapped safely.
    pub can_switch: bool,
    /// A program from the game's install folder is running (filled in by the app).
    #[serde(default)]
    pub running: bool,
    /// How Play starts the game: "url" (a launcher link) or "program"; `None`: no Play.
    #[serde(default)]
    pub launch: Option<String>,
    /// Steam Cloud keeps this game's saves (filled in by the app).
    #[serde(default)]
    pub steam_cloud: bool,
    /// When the game was last played (its newest session ended), as far as Checkpoint saw.
    #[serde(default)]
    pub last_played: Option<DateTime<Utc>>,
    /// When the session running now started (filled in by the app).
    #[serde(default)]
    pub playing_since: Option<DateTime<Utc>>,
    /// Time played in total, as far as Checkpoint saw (filled in by the app).
    #[serde(default)]
    pub playtime_secs: u64,
    /// Pinned by the user (filled in by the app).
    #[serde(default)]
    pub favorite: bool,
    /// Whether to pause this game behind Checkpoint, when it differs from the setting (filled in by the app).
    #[serde(default)]
    pub pause: Option<bool>,
    /// The game or its launcher keeps saves in its own cloud, which can put back a save
    /// the player switched away from.
    #[serde(default)]
    pub own_cloud: bool,
    /// Folders that may be this game's saves, for the user to confirm (filled in by the app).
    #[serde(default)]
    pub suggestions: Vec<crate::find::suggestions::SaveSuggestion>,
}

/// Combine scan results with the vault's backups into one entry per game,
/// including games known only from their backups.
/// `slots` holds each game's saves; games missing from it have only the main save.
pub fn build_views(scanned: &[ScannedGame], backups: &[BackupEntry], slots: &HashMap<String, SlotState>) -> Vec<GameView> {
    let own_cloud = |key: &str, store: Store| {
        matches!(store, Store::Ea | Store::Ubisoft | Store::BattleNet | Store::Xbox) || slots.get(key).is_some_and(|s| s.cloud_replaced)
    };
    let last_played = |key: &str| slots.get(key).and_then(|s| s.last_session.as_ref()).map(|p| p.end);
    let active_of = |key: &str| slots.get(key).map(|s| s.active.clone()).unwrap_or_else(|| MAIN_SLOT.to_string());
    let save_info = |key: &str| match slots.get(key) {
        Some(s) => (
            s.slots.iter().find(|x| x.id == s.active).map(|x| x.name.clone()).unwrap_or_else(|| MAIN_SLOT_NAME.into()),
            s.slots.len(),
        ),
        None => (MAIN_SLOT_NAME.to_string(), 1),
    };
    let mut by_game: HashMap<&str, Vec<&BackupEntry>> = HashMap::new();
    for b in backups {
        by_game.entry(b.game_key.as_str()).or_default().push(b);
    }
    for v in by_game.values_mut() {
        v.sort_by(|a, b| b.created.cmp(&a.created));
    }
    let mut views: Vec<GameView> = scanned
        .iter()
        .map(|g| {
            let list = by_game.get(g.info.key.as_str()).cloned().unwrap_or_default();
            // Safety copies only hold the files a restore replaced: don't compare against them.
            let active = active_of(&g.info.key);
            let latest = list.iter().find(|b| b.kind != crate::vault::BackupKind::Safety && b.slot == active);
            let has_saves = !g.saves.is_empty();
            let review = slots.get(&g.info.key).is_some_and(|s| s.review);
            let status = if review && has_saves {
                GameStatus::NeedsReview
            } else if !has_saves {
                if list.is_empty() {
                    GameStatus::NoSaves
                } else {
                    GameStatus::Restorable
                }
            } else {
                match latest {
                    None => GameStatus::NeverBackedUp,
                    Some(b) if in_step(b, slots.get(&g.info.key).and_then(|s| s.settled.as_ref()), &fingerprint(&g.saves)) => {
                        GameStatus::Protected
                    }
                    Some(_) => GameStatus::Changed,
                }
            };
            let installed = !matches!(g.info.store, Store::SavesOnly) && !g.info.install_dir.as_os_str().is_empty();
            GameView {
                key: g.info.key.clone(),
                title: g.info.title.clone(),
                store: g.info.store,
                store_id: g.info.store_id.clone(),
                steam_id: g.steam_id,
                installed,
                custom_cover: false,
                custom_banner: false,
                install_dir: installed.then(|| g.info.install_dir.clone()),
                has_art: g.info.art.is_some(),
                roots: g.saves.roots.iter().map(|r| RootView { template: r.template.clone(), path: r.path.clone() }).collect(),
                registry_keys: g.saves.registry_keys.clone(),
                size: g.saves.total_size(),
                file_count: g.saves.files.len(),
                last_modified: g.saves.last_modified(),
                last_backup: list.iter().find(|b| b.slot == active).map(|b| b.created),
                backup_count: list.len(),
                status,
                custom: g.custom,
                active_save: save_info(&g.info.key).0,
                save_count: save_info(&g.info.key).1,
                can_switch: g.info.store != Store::Xbox,
                running: false,
                launch: {
                    let id = g.info.store_id.clone().or_else(|| (g.info.store == Store::Steam).then(|| g.steam_id.map(|i| i.to_string())).flatten());
                    crate::launch::launch_kind(g.info.store, id.as_deref(), &g.info.install_dir).map(String::from)
                },
                steam_cloud: false,
                own_cloud: own_cloud(&g.info.key, g.info.store),
                last_played: last_played(&g.info.key),
                playing_since: None,
                playtime_secs: 0,
                favorite: false,
                pause: None,
                suggestions: Vec::new(),
            }
        })
        .collect();

    let seen: HashSet<String> = views.iter().map(|v| v.key.clone()).collect();
    let mut vault_only: Vec<(&str, &Vec<&BackupEntry>)> =
        by_game.iter().filter(|(k, _)| !seen.contains(**k)).map(|(k, v)| (*k, v)).collect();
    vault_only.sort_by_key(|(k, _)| k.to_lowercase());
    for (key, list) in vault_only {
        views.push(GameView {
            key: key.to_string(),
            title: list[0].title.clone(),
            store: Store::SavesOnly,
            store_id: None,
            steam_id: None,
            installed: false,
            custom_cover: false,
            custom_banner: false,
            install_dir: None,
            has_art: false,
            roots: vec![],
            registry_keys: vec![],
            size: 0,
            file_count: 0,
            last_modified: None,
            last_backup: Some(list[0].created),
            backup_count: list.len(),
            status: GameStatus::Restorable,
            custom: false,
            active_save: save_info(key).0,
            save_count: save_info(key).1,
            can_switch: true,
            running: false,
            launch: None,
            steam_cloud: false,
            own_cloud: own_cloud(key, Store::SavesOnly),
            last_played: last_played(key),
            playing_since: None,
            playtime_secs: 0,
            favorite: false,
            pause: None,
            suggestions: Vec::new(),
        });
    }
    views.sort_by_key(|v| v.title.to_lowercase());
    views
}

#[cfg(test)]
#[path = "library_tests.rs"]
mod tests;

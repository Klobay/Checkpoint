//! Checkpoint core: game detection, save discovery, archives, vault and restore.

pub mod manifest;
pub mod paths;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{}", explain::io(.0))]
    Io(#[from] std::io::Error),
    #[error("Checkpoint's game list is damaged. Reinstall Checkpoint. Details: {0}")]
    Yaml(#[from] serde_yaml::Error),
    #[error("A file Checkpoint saved earlier can't be read; it may be damaged. Try again, or pick another backup. Details: {0}")]
    Json(#[from] serde_json::Error),
    #[error("This backup file is damaged or isn't a Checkpoint backup. Pick another backup, or check the file finished copying. Details: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("{0}")]
    Msg(String),
}

impl Error {
    pub fn msg(s: impl Into<String>) -> Error {
        Error::Msg(s.into())
    }
}

pub type Result<T> = std::result::Result<T, Error>;
pub mod detect;
pub mod platform;
pub mod archive;
pub mod vault;
pub mod restore;
pub mod second_place;
pub mod library;
pub mod objects;
pub mod switch;
pub mod import_files;
pub mod autosave;
pub mod explain;
pub mod files;
pub mod app_backup;
pub mod bundle;
pub mod sessions;
pub mod find;
pub mod launch;
pub mod playtime;
pub mod hotkey;
pub mod pause;
pub mod pad_report;
pub mod uninstall;

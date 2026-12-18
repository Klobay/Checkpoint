//! Checkpoint core: game detection, save discovery, archives, vault and restore.

pub mod manifest;
pub mod paths;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("could not read the save database: {0}")]
    Yaml(#[from] serde_yaml::Error),
    #[error("invalid data: {0}")]
    Json(#[from] serde_json::Error),
    #[error("archive error: {0}")]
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
pub mod library;
pub mod switch;
pub mod import_files;
pub mod autosave;

//! Epic Games Launcher: `%ProgramData%\Epic\EpicGamesLauncher\Data\Manifests\*.item`.

use std::path::PathBuf;

use serde::Deserialize;

use super::{InstalledGame, Store};
use crate::manifest::ManifestIndex;
use crate::platform::Platform;

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Item {
    display_name: String,
    install_location: PathBuf,
    app_name: Option<String>,
    #[serde(default)]
    b_is_incomplete_install: bool,
}

pub fn detect(p: &dyn Platform, idx: &ManifestIndex) -> Vec<InstalledGame> {
    let Some(pd) = p.base_context().program_data else { return vec![] };
    let dir = pd.join("Epic/EpicGamesLauncher/Data/Manifests");
    let Ok(rd) = std::fs::read_dir(dir) else { return vec![] };
    let mut out = Vec::new();
    for entry in rd.filter_map(Result::ok) {
        if entry.path().extension().and_then(|e| e.to_str()) != Some("item") {
            continue;
        }
        let Some(item) = std::fs::read_to_string(entry.path()).ok().and_then(|s| serde_json::from_str::<Item>(&s).ok()) else {
            continue;
        };
        if item.b_is_incomplete_install || !super::has_program(&item.install_location) {
            continue;
        }
        let folder = item.install_location.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        let key = idx
            .by_install_dir(&folder)
            .first()
            .cloned()
            .or_else(|| idx.by_title(&item.display_name).map(str::to_string))
            .unwrap_or_else(|| format!("epic:{}", item.app_name.clone().unwrap_or_else(|| item.display_name.clone())));
        out.push(InstalledGame {
            key,
            title: item.display_name,
            store: Store::Epic,
            store_id: item.app_name,
            root: item.install_location.parent().map(PathBuf::from).unwrap_or_default(),
            install_dir: item.install_location,
            art: None,
        });
    }
    out
}

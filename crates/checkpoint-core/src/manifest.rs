//! The save-path database: a slim, Windows-only view of the Ludusavi manifest
//! (https://github.com/mtkennerly/ludusavi-manifest, MIT).

use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Write};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::Result;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SlimFile {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub store: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SlimGame {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<SlimFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub registry: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub install_dirs: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steam: Vec<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gog: Vec<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    pub games: BTreeMap<String, SlimGame>,
}

// ---- Ludusavi YAML shape (only the parts we read) ----

#[derive(Deserialize, Default)]
struct LWhen {
    os: Option<String>,
    store: Option<String>,
}

#[derive(Deserialize, Default)]
struct LFile {
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    when: Vec<LWhen>,
}

#[derive(Deserialize, Default)]
struct LId {
    id: Option<u64>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct LIds {
    #[serde(default)]
    steam_extra: Vec<u64>,
    #[serde(default)]
    gog_extra: Vec<u64>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct LGame {
    #[serde(default)]
    files: BTreeMap<String, Option<LFile>>,
    #[serde(default)]
    registry: BTreeMap<String, Option<LFile>>,
    #[serde(default)]
    install_dir: BTreeMap<String, serde_yaml::Value>,
    #[serde(default)]
    steam: Option<LId>,
    #[serde(default)]
    gog: Option<LId>,
    #[serde(default)]
    id: Option<LIds>,
    #[serde(default)]
    alias: Option<String>,
}

/// Which `when` constraint applies to Windows, if any. `Some(None)` = Windows, any store.
fn windows_store(when: &[LWhen]) -> Option<Option<String>> {
    if when.is_empty() {
        return Some(None);
    }
    let mut stores = Vec::new();
    for w in when {
        match w.os.as_deref() {
            None | Some("windows") => match &w.store {
                None => return Some(None),
                Some(s) => stores.push(s.clone()),
            },
            _ => {}
        }
    }
    stores.into_iter().next().map(Some)
}

fn is_save(entry: &Option<LFile>) -> bool {
    match entry {
        None => true,
        Some(f) => f.tags.is_empty() || f.tags.iter().any(|t| t == "save"),
    }
}

const NON_WINDOWS_PLACEHOLDERS: [&str; 2] = ["<xdgData>", "<xdgConfig>"];

impl Manifest {
    /// Convert the full Ludusavi YAML into the slim Windows-only manifest.
    pub fn from_ludusavi_yaml(yaml: &str) -> Result<Manifest> {
        let raw: BTreeMap<String, LGame> = serde_yaml::from_str(yaml)?;
        let mut games = BTreeMap::new();
        for (name, g) in raw {
            if g.alias.is_some() {
                continue;
            }
            let mut slim = SlimGame::default();
            for (path, entry) in &g.files {
                if !is_save(entry) || NON_WINDOWS_PLACEHOLDERS.iter().any(|p| path.contains(p)) {
                    continue;
                }
                if path.starts_with("<home>/Library/") || path.starts_with("<home>/.") {
                    continue;
                }
                let when = entry.as_ref().map(|e| e.when.as_slice()).unwrap_or(&[]);
                if let Some(store) = windows_store(when) {
                    slim.files.push(SlimFile { path: path.clone(), store });
                }
            }
            for (key, entry) in &g.registry {
                let key_ok = key.starts_with("HKEY_CURRENT_USER");
                let when = entry.as_ref().map(|e| e.when.as_slice()).unwrap_or(&[]);
                if key_ok && is_save(entry) && windows_store(when).is_some() {
                    slim.registry.push(key.clone());
                }
            }
            if slim.files.is_empty() && slim.registry.is_empty() {
                continue;
            }
            slim.install_dirs = g.install_dir.keys().cloned().collect();
            if let Some(id) = g.steam.and_then(|s| s.id) {
                slim.steam.push(id as u32);
            }
            if let Some(id) = g.gog.and_then(|s| s.id) {
                slim.gog.push(id);
            }
            if let Some(ids) = g.id {
                slim.steam.extend(ids.steam_extra.into_iter().map(|i| i as u32));
                slim.gog.extend(ids.gog_extra);
            }
            games.insert(name, slim);
        }
        Ok(Manifest { games })
    }

    pub fn load_gz(path: &Path) -> Result<Manifest> {
        Self::from_gz_bytes(&std::fs::read(path)?)
    }

    pub fn from_gz_bytes(bytes: &[u8]) -> Result<Manifest> {
        let mut json = String::new();
        flate2::read::GzDecoder::new(bytes).read_to_string(&mut json)?;
        Ok(serde_json::from_str(&json)?)
    }

    pub fn save_gz(&self, path: &Path) -> Result<()> {
        let tmp = path.with_extension("partial");
        {
            let f = std::fs::File::create(&tmp)?;
            let mut enc = flate2::write::GzEncoder::new(f, flate2::Compression::best());
            serde_json::to_writer(&mut enc, self)?;
            enc.finish()?.flush()?;
        }
        crate::files::replace(&tmp, path)?;
        Ok(())
    }
}

/// Lowercase, alphanumeric-only form used for fuzzy name matching.
pub fn normalize_name(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect()
}

/// Lookup tables over a [`Manifest`].
pub struct ManifestIndex {
    steam: HashMap<u32, String>,
    gog: HashMap<u64, String>,
    install_dir: HashMap<String, Vec<String>>,
    names: Vec<(String, String)>,
}

impl ManifestIndex {
    pub fn new(m: &Manifest) -> ManifestIndex {
        let mut idx = ManifestIndex { steam: HashMap::new(), gog: HashMap::new(), install_dir: HashMap::new(), names: Vec::new() };
        for (name, g) in &m.games {
            for (i, id) in g.steam.iter().enumerate() {
                // Primary ids win over "extra" ids of other entries.
                if i == 0 || !idx.steam.contains_key(id) {
                    idx.steam.insert(*id, name.clone());
                }
            }
            for id in &g.gog {
                idx.gog.entry(*id).or_insert_with(|| name.clone());
            }
            for d in &g.install_dirs {
                idx.install_dir.entry(normalize_name(d)).or_default().push(name.clone());
            }
            idx.names.push((normalize_name(name), name.clone()));
        }
        idx
    }

    pub fn by_steam(&self, id: u32) -> Option<&str> {
        self.steam.get(&id).map(String::as_str)
    }

    pub fn by_gog(&self, id: u64) -> Option<&str> {
        self.gog.get(&id).map(String::as_str)
    }

    /// Games whose install folder name matches `dir` (case/punctuation-insensitive).
    pub fn by_install_dir(&self, dir: &str) -> &[String] {
        self.install_dir.get(&normalize_name(dir)).map(Vec::as_slice).unwrap_or(&[])
    }

    /// Exact normalized title match.
    pub fn by_title(&self, title: &str) -> Option<&str> {
        let n = normalize_name(title);
        self.names.iter().find(|(k, _)| *k == n).map(|(_, v)| v.as_str())
    }

    /// Title search: exact, then prefix, then substring; shorter titles first.
    pub fn search(&self, query: &str, limit: usize) -> Vec<&str> {
        let q = normalize_name(query);
        if q.is_empty() {
            return vec![];
        }
        let mut hits: Vec<(u8, usize, &str)> = self
            .names
            .iter()
            .filter_map(|(k, v)| {
                let rank = if *k == q {
                    0
                } else if k.starts_with(&q) {
                    1
                } else if k.contains(&q) {
                    2
                } else {
                    return None;
                };
                Some((rank, k.len(), v.as_str()))
            })
            .collect();
        hits.sort();
        hits.into_iter().take(limit).map(|(_, _, v)| v).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
Hollow Knight:
  files:
    "<base>/hollow_knight_Data/Config.ini":
      tags: [config]
      when: [{os: windows}, {os: linux}]
    "<home>/AppData/LocalLow/Team Cherry/Hollow Knight/*.dat":
      tags: [save]
      when: [{os: windows}]
    "<home>/Library/Application Support/unity.Team Cherry.Hollow Knight":
      tags: [save]
      when: [{os: mac}]
    "<winLocalAppData>/Packages/TeamCherry.15373CD61C66B_y4jvztpgccj42/SystemAppData/wgs":
      tags: [config, save]
      when: [{os: windows, store: microsoft}]
    "<xdgConfig>/unity3d/Team Cherry/Hollow Knight/*.dat":
      tags: [save]
      when: [{os: linux}]
  gog:
    id: 1308320804
  id:
    steamExtra: [598190]
  installDir:
    Hollow Knight: {}
  steam:
    id: 367520
Registry Game:
  registry:
    HKEY_CURRENT_USER/Software/Studio/Registry Game:
      tags: [save]
  installDir:
    "Registry-Game!": {}
Old Name:
  alias: Hollow Knight
Launch Only:
  installDir:
    Launch Only: {}
  steam:
    id: 1
"#;

    #[test]
    fn parses_sample_yaml_and_filters_windows_saves() {
        let m = Manifest::from_ludusavi_yaml(SAMPLE).unwrap();
        assert_eq!(m.games.keys().collect::<Vec<_>>(), vec!["Hollow Knight", "Registry Game"]);
        let hk = &m.games["Hollow Knight"];
        assert_eq!(
            hk.files,
            vec![
                SlimFile { path: "<home>/AppData/LocalLow/Team Cherry/Hollow Knight/*.dat".into(), store: None },
                SlimFile {
                    path: "<winLocalAppData>/Packages/TeamCherry.15373CD61C66B_y4jvztpgccj42/SystemAppData/wgs".into(),
                    store: Some("microsoft".into())
                },
            ]
        );
        assert_eq!(hk.steam, vec![367520, 598190]);
        assert_eq!(hk.gog, vec![1308320804]);
        assert_eq!(m.games["Registry Game"].registry, vec!["HKEY_CURRENT_USER/Software/Studio/Registry Game"]);
    }

    #[test]
    fn index_matches_install_dir_case_and_punctuation_insensitive() {
        let m = Manifest::from_ludusavi_yaml(SAMPLE).unwrap();
        let idx = ManifestIndex::new(&m);
        assert_eq!(idx.by_install_dir("registry game"), &["Registry Game".to_string()]);
        assert_eq!(idx.by_install_dir("HOLLOW_KNIGHT"), &["Hollow Knight".to_string()]);
        assert!(idx.by_install_dir("Nope").is_empty());
        assert_eq!(idx.search("hollow", 5), vec!["Hollow Knight"]);
        assert_eq!(idx.by_title("hollow knight"), Some("Hollow Knight"));
    }

    #[test]
    fn steam_extra_ids_indexed() {
        let m = Manifest::from_ludusavi_yaml(SAMPLE).unwrap();
        let idx = ManifestIndex::new(&m);
        assert_eq!(idx.by_steam(367520), Some("Hollow Knight"));
        assert_eq!(idx.by_steam(598190), Some("Hollow Knight"));
        assert_eq!(idx.by_gog(1308320804), Some("Hollow Knight"));
        assert_eq!(idx.by_steam(1), None);
    }

    #[test]
    fn gz_roundtrip() {
        let m = Manifest::from_ludusavi_yaml(SAMPLE).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("m.json.gz");
        m.save_gz(&p).unwrap();
        assert_eq!(Manifest::load_gz(&p).unwrap(), m);
    }
}

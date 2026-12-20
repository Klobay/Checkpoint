//! What an automatic check should do with a game whose save folder changed.
//! It guards against storing files under the wrong save: a launcher's cloud sync
//! (or anything else) may have put different files in the folder since a switch.

use std::collections::HashMap;
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::archive::ArchiveReader;
use crate::detect::SaveSet;
use crate::vault::{fingerprint, Settled, Vault};
use crate::Result;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AutoAction {
    /// The folder holds the save being played as it was last backed up, or the user
    /// still has to answer a question about this game.
    Nothing,
    /// New progress in the save being played: back it up.
    Backup,
    /// The folder holds exactly this other save: mark it as the one being played.
    Recognised(String),
    /// New content that didn't come from playing since the last switch: ask the user.
    Review,
}

fn sha256_file(p: &Path) -> Option<String> {
    let mut f = std::fs::File::open(p).ok()?;
    let mut h = Sha256::new();
    std::io::copy(&mut f, &mut h).ok()?;
    Some(hex::encode(h.finalize()))
}

fn file_key(template: &str, rel: &str) -> String {
    format!("{}/{}", template.trim_end_matches('/'), rel).to_lowercase()
}

/// The save whose newest backup has exactly the files in `live` (same paths, same
/// content). Timestamps are ignored. `None` when no save matches.
pub fn matching_slot(vault: &Vault, game_key: &str, live: &SaveSet) -> Result<Option<String>> {
    if live.files.is_empty() {
        return Ok(None);
    }
    let live_sizes: HashMap<String, u64> =
        live.files.iter().map(|f| (file_key(&live.roots[f.root].template, &f.rel), f.size)).collect();
    let mut live_hashes: Option<HashMap<String, String>> = None;
    let state = vault.slots(game_key)?;
    // The save being played first: it is the most likely match.
    let mut order: Vec<&str> = vec![state.active.as_str()];
    order.extend(state.slots.iter().map(|s| s.id.as_str()).filter(|id| *id != state.active));
    for id in order {
        let Some(entry) = vault.latest_in_slot(game_key, id)? else { continue };
        let Ok(reader) = ArchiveReader::open(&entry.path) else { continue };
        let m = reader.manifest;
        if m.files.len() != live_sizes.len() {
            continue;
        }
        let sizes_match = m
            .files
            .iter()
            .all(|f| live_sizes.get(&file_key(&m.roots[f.root].template, &f.path)) == Some(&f.size));
        if !sizes_match {
            continue;
        }
        let hashes = live_hashes.get_or_insert_with(|| {
            live.files
                .iter()
                .map(|f| (file_key(&live.roots[f.root].template, &f.rel), sha256_file(&f.abs).unwrap_or_default()))
                .collect()
        });
        if m.files.iter().all(|f| hashes.get(&file_key(&m.roots[f.root].template, &f.path)) == Some(&f.sha256)) {
            return Ok(Some(id.to_string()));
        }
    }
    Ok(None)
}

/// Another save the folder's files came from: more files are identical (same path and
/// content) to that save's newest backup than to the newest backup of the save being
/// played. This catches a game's or launcher's cloud putting back the save the player
/// switched away from, even after the game saved on top of it. `None` with one save.
pub fn claimed_by(vault: &Vault, game_key: &str, live: &SaveSet) -> Result<Option<String>> {
    let state = vault.slots(game_key)?;
    if live.files.is_empty() || state.slots.len() < 2 {
        return Ok(None);
    }
    let hashes: HashMap<String, String> = live
        .files
        .iter()
        .map(|f| (file_key(&live.roots[f.root].template, &f.rel), sha256_file(&f.abs).unwrap_or_default()))
        .collect();
    let same = |id: &str| -> Result<usize> {
        let Some(entry) = vault.latest_in_slot(game_key, id)? else { return Ok(0) };
        let Ok(reader) = ArchiveReader::open(&entry.path) else { return Ok(0) };
        let m = reader.manifest;
        Ok(m.files.iter().filter(|f| hashes.get(&file_key(&m.roots[f.root].template, &f.path)) == Some(&f.sha256)).count())
    };
    let mine = same(&state.active)?;
    let mut best: Option<(String, usize)> = None;
    let mut tied = false;
    for slot in state.slots.iter().filter(|s| s.id != state.active) {
        let n = same(&slot.id)?;
        match &best {
            Some((_, b)) if n == *b => tied = true,
            Some((_, b)) if n < *b => {}
            _ => {
                best = Some((slot.id.clone(), n));
                tied = false;
            }
        }
    }
    Ok(match best {
        Some((id, n)) if n > mine && n > 0 && !tied => Some(id),
        _ => None,
    })
}

/// After a restore or switch: when the folder holds exactly the newest backup of the
/// save being played (new dates, same content), remember its state so it doesn't
/// count as new progress. Otherwise forget any earlier state. Returns whether it matched.
pub fn settle(vault: &Vault, game_key: &str, live: &SaveSet) -> Result<bool> {
    let active = vault.slots(game_key)?.active;
    let latest = vault.latest_in_slot(game_key, &active)?;
    let settled = match latest {
        Some(b) if matching_slot(vault, game_key, live)?.as_deref() == Some(active.as_str()) => {
            Some(Settled { backup: b.id, fingerprint: fingerprint(live) })
        }
        _ => None,
    };
    let matched = settled.is_some();
    vault.mark_settled(game_key, settled)?;
    Ok(matched)
}

/// Decide what to do with a game whose saves look changed. `played`: the caller
/// knows the game ran after the last switch (seen running, or the launcher says so).
pub fn decide(vault: &Vault, game_key: &str, live: &SaveSet, played: bool) -> Result<AutoAction> {
    let state = vault.slots(game_key)?;
    if state.review || live.files.is_empty() {
        return Ok(AutoAction::Nothing);
    }
    match matching_slot(vault, game_key, live)? {
        Some(id) if id == state.active => return Ok(AutoAction::Nothing),
        Some(id) => return Ok(AutoAction::Recognised(id)),
        None => {}
    }
    let unplayed_switch = state.switched.as_ref().is_some_and(|m| !m.played) && !played;
    Ok(if unplayed_switch { AutoAction::Review } else { AutoAction::Backup })
}

#[cfg(test)]
#[path = "autosave_tests.rs"]
mod tests;

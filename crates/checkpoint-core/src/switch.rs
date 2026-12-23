//! Switching a game between its saves: store the progress being left, make the save
//! folder match the chosen save exactly, mark it active. Rolls back on failure.

use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::archive::{ArchiveGame, ArchiveReader};
use crate::detect::SaveSet;
use crate::files;
use crate::paths::PathContext;
use crate::platform::Platform;
use crate::restore::{self, RestoreOutcome, RestorePlan};
use crate::vault::{fingerprint, in_step, BackupEntry, BackupKind, BackupRequest, Vault};
use crate::{Error, Result};

pub struct SwitchRequest<'a> {
    pub game: ArchiveGame,
    /// The game's save files as they are on disk right now.
    pub live: &'a SaveSet,
    /// Where the game's save locations resolve on this PC.
    pub ctx: &'a PathContext,
    pub store: String,
    pub machine: String,
    /// Current registry settings of the game, if it keeps any.
    pub registry: Option<serde_json::Value>,
    /// Save to switch to.
    pub to: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SwitchOutcome {
    pub from: String,
    pub to: String,
    pub written: usize,
    pub skipped: usize,
    /// Save files of the previous save that the chosen save doesn't have.
    pub removed: usize,
    /// Backup of the progress that was in the folder, when it had changed.
    pub saved_progress: Option<BackupEntry>,
}

/// A path for comparing: case and slash direction are ignored.
pub(crate) fn norm(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/").trim_end_matches('/').to_lowercase()
}

/// `exe` is inside folder `dir` (any depth). Case and slash direction are ignored.
pub fn is_inside(exe: &Path, dir: &Path) -> bool {
    let (e, d) = (norm(exe), norm(dir));
    !d.is_empty() && e.len() > d.len() && e.starts_with(&d) && e.as_bytes()[d.len()] == b'/'
}

/// File name of a running program inside `install_dir`, if any.
pub fn running_program(platform: &dyn Platform, install_dir: &Path) -> Option<String> {
    platform
        .running_programs()
        .into_iter()
        .find(|exe| is_inside(exe, install_dir))
        .map(|exe| exe.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
}

fn resolved_plan(archive: &Path, ctx: &PathContext) -> Result<RestorePlan> {
    let plan = restore::plan(archive, ctx, &HashMap::new())?;
    if let Some(r) = plan.roots.iter().find(|r| r.target.is_none()) {
        return Err(Error::msg(format!(
            "Checkpoint can't tell where {} goes on this PC. Use Restore to choose the folder.",
            r.template
        )));
    }
    Ok(plan)
}

pub fn switch(vault: &Vault, platform: &dyn Platform, req: SwitchRequest<'_>, progress: &mut dyn FnMut(u64, u64)) -> Result<SwitchOutcome> {
    let key = req.game.key.clone();
    let state = vault.slots(&key)?;
    let from = state.active.clone();
    let name_of = |id: &str| state.slots.iter().find(|s| s.id == id).map(|s| s.name.clone());
    let to_name = name_of(&req.to).ok_or_else(|| Error::msg("That save no longer exists."))?;
    let from_name = name_of(&from).unwrap_or_else(|| "previous".into());
    if req.to == from {
        return Err(Error::msg(format!("You're already playing {to_name}.")));
    }
    let target = vault
        .latest_in_slot(&key, &req.to)?
        .ok_or_else(|| Error::msg(format!("{to_name} has no saved files yet.")))?;
    let mut plan = resolved_plan(&target.path, req.ctx)?;
    // Files the chosen save doesn't have go too, so two saves never mix.
    plan.list_extras(req.live);
    plan.clear_extras = true;
    let mut reader = ArchiveReader::open(&plan.archive)?;
    plan.check(&mut reader).map_err(|e| Error::msg(format!("Couldn't switch to {to_name}. {e}")))?;

    // 1. Keep the progress that is in the folder now.
    let from_latest = vault.latest_in_slot(&key, &from)?;
    let changed = from_latest.as_ref().map_or(true, |b| !in_step(b, state.settled.as_ref(), &fingerprint(req.live)));
    let saved_progress = if !req.live.is_empty() && changed {
        Some(vault.backup(
            BackupRequest {
                game: req.game.clone(),
                saves: req.live,
                label: None,
                kind: BackupKind::Scheduled,
                machine: req.machine.clone(),
                store: req.store.clone(),
                registry: req.registry.clone(),
                slot: Some(from.clone()),
                while_playing: false,
            },
            &mut |_, _| {},
        )?)
    } else {
        None
    };
    let rollback_to = saved_progress.clone().or(from_latest);

    // 2. Write the chosen save. Everything removed or replaced is in the backup from step 1.
    //    Cut off halfway, the next start finishes it (see `finish`).
    vault.mark_unfinished(&key, Some(&req.to))?;
    let out = restore::write_files(&plan, &mut reader, platform, progress);
    if let Some(why) = &out.failed {
        let restored = put_back(&plan, &out, rollback_to.as_ref(), platform, req.ctx);
        vault.mark_unfinished(&key, None)?;
        let tail = if restored {
            format!("{from_name} was put back.")
        } else {
            format!("The progress in {from_name} is kept in its backups.")
        };
        // What happened to the save first: an explained `why` ends with "Details: ...".
        return Err(Error::msg(format!("Couldn't switch to {to_name}. {tail} {why}")));
    }

    vault.mark_switched(&key, &req.to)?;
    Ok(SwitchOutcome { from, to: req.to, written: out.written, skipped: out.skipped, removed: out.removed, saved_progress })
}

/// Undo a switch that stopped: the files it made go, those of the save being left return.
fn put_back(plan: &RestorePlan, out: &RestoreOutcome, backup: Option<&BackupEntry>, platform: &dyn Platform, ctx: &PathContext) -> bool {
    for p in &out.created {
        let _ = files::remove(p);
    }
    restore::remove_folders_of(plan, &out.created);
    let write = |b: &BackupEntry| -> Result<bool> {
        let p = resolved_plan(&b.path, ctx)?;
        let mut r = ArchiveReader::open(&p.archive)?;
        Ok(restore::write_files(&p, &mut r, platform, &mut |_, _| {}).failed.is_none())
    };
    backup.is_some_and(|b| write(b).unwrap_or(false))
}

/// Finish a switch that was cut off (the PC lost power, Checkpoint was ended): make the
/// folder the chosen save after all. Progress in the save being left was stored before the
/// switch began; what is in the folder now, a mix of both, is kept in a backup as well.
/// `None` when there was nothing to finish.
pub fn finish(vault: &Vault, platform: &dyn Platform, req: SwitchRequest<'_>, progress: &mut dyn FnMut(u64, u64)) -> Result<Option<SwitchOutcome>> {
    let key = &req.game.key;
    let state = vault.slots(key)?;
    let Some(to) = state.unfinished else { return Ok(None) };
    let target = vault.latest_in_slot(key, &to)?.ok_or_else(|| Error::msg("That save no longer exists."))?;
    let mut plan = resolved_plan(&target.path, req.ctx)?;
    plan.game = req.game.clone();
    plan.list_extras(req.live);
    plan.clear_extras = true;
    let out = restore::apply(&plan, vault, platform, true, progress)?;
    if let Some(why) = out.failed {
        return Err(Error::msg(why));
    }
    vault.mark_switched(key, &to)?;
    Ok(Some(SwitchOutcome { from: state.active, to, written: out.written, skipped: out.skipped, removed: out.removed, saved_progress: out.safety_backup }))
}

#[cfg(test)]
#[path = "switch_tests.rs"]
mod tests;

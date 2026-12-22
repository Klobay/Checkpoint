//! What Checkpoint was asked to do on its command line.

use std::path::PathBuf;

/// The first `.checkpoint` file in `args` that exists (a double-clicked backup).
pub fn archive_arg(args: &[String]) -> Option<PathBuf> {
    args.iter()
        .skip(1)
        .map(PathBuf::from)
        .find(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("checkpoint")) && p.is_file())
}

/// Started by Windows: only the tray icon shows.
pub fn starts_in_tray(args: &[String]) -> bool {
    has(args, "--tray")
}

/// The uninstaller asks a running Checkpoint to finish its work and close.
pub fn asks_to_quit(args: &[String]) -> bool {
    has(args, "--quit")
}

fn has(args: &[String], flag: &str) -> bool {
    args.iter().skip(1).any(|a| a == flag)
}

pub fn own() -> Vec<String> {
    std::env::args_os().map(|a| a.to_string_lossy().into_owned()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn archive_arg_finds_a_backup_file_and_ignores_flags() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.CHECKPOINT");
        std::fs::write(&file, b"x").unwrap();
        let path = file.to_str().unwrap();
        assert_eq!(archive_arg(&args(&["Checkpoint.exe", "--tray"])), None);
        assert_eq!(archive_arg(&args(&["Checkpoint.exe", "--tray", path])), Some(file.clone()));
        assert_eq!(archive_arg(&args(&["Checkpoint.exe", "missing.checkpoint"])), None);
        assert_eq!(archive_arg(&args(&[path])), None, "the program itself");
    }

    #[test]
    fn flags_count_only_as_whole_arguments() {
        assert!(starts_in_tray(&args(&["Checkpoint.exe", "--tray"])));
        assert!(!starts_in_tray(&args(&["Checkpoint.exe", "--trays"])));
        assert!(!starts_in_tray(&args(&["--tray"])));
        assert!(asks_to_quit(&args(&["Checkpoint.exe", "--quit"])));
    }
}

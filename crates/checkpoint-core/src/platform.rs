//! OS access behind a trait: known folders, registry, drives. Windows has the real
//! implementation; tests and non-Windows development use [`FakePlatform`] /
//! [`GenericPlatform`].

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::paths::PathContext;
use crate::Result;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Hive {
    CurrentUser,
    LocalMachine,
}

pub trait Platform: Send + Sync {
    /// Known folders for the current user (no game-specific values).
    fn base_context(&self) -> PathContext;
    fn reg_str(&self, hive: Hive, key: &str, value: &str) -> Option<String>;
    fn reg_subkeys(&self, hive: Hive, key: &str) -> Vec<String>;
    /// Root of each fixed drive, e.g. `C:\`.
    fn fixed_drives(&self) -> Vec<PathBuf>;
    fn machine_name(&self) -> String;
    /// Export an HKCU key (recursively) as JSON; `None` if it does not exist.
    fn reg_export(&self, _key: &str) -> Option<serde_json::Value> {
        None
    }
    /// Re-create keys previously produced by [`Platform::reg_export`].
    fn reg_import(&self, _data: &serde_json::Value) -> Result<()> {
        Ok(())
    }
    /// Full paths of the programs running now (best effort; empty when unknown).
    fn running_programs(&self) -> Vec<PathBuf> {
        Vec::new()
    }
    /// End every running copy of the program `exe`, like Task Manager's End task.
    /// Returns whether one was ended.
    fn stop_program(&self, _exe: &Path) -> bool {
        false
    }
}

/// In-memory platform for tests.
#[derive(Debug, Default, Clone)]
pub struct FakePlatform {
    pub ctx: PathContext,
    pub values: HashMap<(Hive, String, String), String>,
    pub subkeys: HashMap<(Hive, String), Vec<String>>,
    pub drives: Vec<PathBuf>,
    pub registry: HashMap<String, serde_json::Value>,
    pub running: Vec<PathBuf>,
    /// Programs [`Platform::stop_program`] was asked to end.
    pub stopped: std::sync::Arc<std::sync::Mutex<Vec<PathBuf>>>,
}

impl FakePlatform {
    pub fn set_str(&mut self, hive: Hive, key: &str, value: &str, data: &str) {
        self.values.insert((hive, key.to_lowercase(), value.to_lowercase()), data.to_string());
    }
    pub fn add_subkey(&mut self, hive: Hive, key: &str, sub: &str) {
        self.subkeys.entry((hive, key.to_lowercase())).or_default().push(sub.to_string());
    }
}

impl Platform for FakePlatform {
    fn base_context(&self) -> PathContext {
        self.ctx.clone()
    }
    fn running_programs(&self) -> Vec<PathBuf> {
        self.running.clone()
    }
    fn stop_program(&self, exe: &Path) -> bool {
        self.stopped.lock().unwrap().push(exe.to_path_buf());
        true
    }
    fn reg_str(&self, hive: Hive, key: &str, value: &str) -> Option<String> {
        self.values.get(&(hive, key.to_lowercase(), value.to_lowercase())).cloned()
    }
    fn reg_subkeys(&self, hive: Hive, key: &str) -> Vec<String> {
        self.subkeys.get(&(hive, key.to_lowercase())).cloned().unwrap_or_default()
    }
    fn fixed_drives(&self) -> Vec<PathBuf> {
        self.drives.clone()
    }
    fn machine_name(&self) -> String {
        "TEST-PC".into()
    }
    fn reg_export(&self, key: &str) -> Option<serde_json::Value> {
        self.registry.get(key).cloned()
    }
}

/// Best-effort platform for running the app on non-Windows machines during development.
#[derive(Debug, Default)]
pub struct GenericPlatform;

impl Platform for GenericPlatform {
    fn base_context(&self) -> PathContext {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        PathContext {
            documents: home.as_ref().map(|h| h.join("Documents")),
            os_user: std::env::var("USER").ok(),
            home,
            ..Default::default()
        }
    }
    fn reg_str(&self, _: Hive, _: &str, _: &str) -> Option<String> {
        None
    }
    fn reg_subkeys(&self, _: Hive, _: &str) -> Vec<String> {
        vec![]
    }
    fn fixed_drives(&self) -> Vec<PathBuf> {
        vec![]
    }
    fn machine_name(&self) -> String {
        std::env::var("HOSTNAME").unwrap_or_else(|_| "this-pc".into())
    }
}

#[cfg(windows)]
pub use windows::WindowsPlatform;

#[cfg(windows)]
mod windows {
    use super::*;
    use serde_json::{json, Map, Value};
    use winreg::enums::*;
    use winreg::{RegKey, RegValue};

    #[derive(Debug, Default)]
    pub struct WindowsPlatform;

    fn hkey(h: Hive) -> RegKey {
        RegKey::predef(match h {
            Hive::CurrentUser => HKEY_CURRENT_USER,
            Hive::LocalMachine => HKEY_LOCAL_MACHINE,
        })
    }

    fn env_path(name: &str) -> Option<PathBuf> {
        std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
    }

    /// Where Windows says a known folder is (it follows OneDrive and moved folders).
    fn known_folder(id: &windows_sys::core::GUID) -> Option<PathBuf> {
        use std::os::windows::ffi::OsStringExt;
        use windows_sys::Win32::System::Com::CoTaskMemFree;
        use windows_sys::Win32::UI::Shell::SHGetKnownFolderPath;
        let mut raw: windows_sys::core::PWSTR = std::ptr::null_mut();
        // SAFETY: on success Windows hands us a NUL-terminated string that we free once.
        unsafe {
            let ok = SHGetKnownFolderPath(id, 0, std::ptr::null_mut(), &mut raw) == 0;
            let path = (ok && !raw.is_null()).then(|| {
                let len = (0..).take_while(|&i| *raw.add(i) != 0).count();
                PathBuf::from(std::ffi::OsString::from_wide(std::slice::from_raw_parts(raw, len)))
            });
            if !raw.is_null() {
                CoTaskMemFree(raw as *const _);
            }
            path.filter(|p| !p.as_os_str().is_empty())
        }
    }

    /// `HKEY_CURRENT_USER/Software/X` → `Software\X`
    fn hkcu_subpath(key: &str) -> Option<String> {
        let k = key.replace('/', "\\");
        k.strip_prefix("HKEY_CURRENT_USER\\").map(str::to_string)
    }

    fn export_key(key: &RegKey) -> Value {
        let mut values = Map::new();
        for (name, v) in key.enum_values().filter_map(|r| r.ok()) {
            values.insert(name, json!({ "type": v.vtype as u32, "data": hex::encode(&v.bytes) }));
        }
        let mut subkeys = Map::new();
        for name in key.enum_keys().filter_map(|r| r.ok()) {
            if let Ok(sub) = key.open_subkey(&name) {
                subkeys.insert(name, export_key(&sub));
            }
        }
        json!({ "values": values, "keys": subkeys })
    }

    fn import_key(key: &RegKey, data: &Value) -> Result<()> {
        if let Some(values) = data.get("values").and_then(Value::as_object) {
            for (name, v) in values {
                let vtype = v.get("type").and_then(Value::as_u64).unwrap_or(1) as u32;
                let bytes = hex::decode(v.get("data").and_then(Value::as_str).unwrap_or(""))
                    .map_err(|e| crate::Error::msg(e.to_string()))?;
                let vtype = vtype_from_u32(vtype);
                key.set_raw_value(name, &RegValue { bytes, vtype })?;
            }
        }
        if let Some(keys) = data.get("keys").and_then(Value::as_object) {
            for (name, sub) in keys {
                let (k, _) = key.create_subkey(name)?;
                import_key(&k, sub)?;
            }
        }
        Ok(())
    }

    fn vtype_from_u32(v: u32) -> winreg::enums::RegType {
        match v {
            0 => REG_NONE,
            1 => REG_SZ,
            2 => REG_EXPAND_SZ,
            3 => REG_BINARY,
            4 => REG_DWORD,
            5 => REG_DWORD_BIG_ENDIAN,
            6 => REG_LINK,
            7 => REG_MULTI_SZ,
            11 => REG_QWORD,
            _ => REG_BINARY,
        }
    }

    impl Platform for WindowsPlatform {
        fn running_programs(&self) -> Vec<PathBuf> {
            use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
            let Ok(mut sys) = System::new() else { return Vec::new() };
            sys.refresh_processes_specifics(
                ProcessesToUpdate::All,
                true,
                ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet),
            );
            sys.processes().values().filter_map(|p| p.exe().map(|e| e.to_path_buf())).collect()
        }
        fn stop_program(&self, exe: &Path) -> bool {
            use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
            let Ok(mut sys) = System::new() else { return false };
            sys.refresh_processes_specifics(
                ProcessesToUpdate::All,
                true,
                ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet),
            );
            let mut any = false;
            for p in sys.processes().values().filter(|p| p.exe() == Some(exe)) {
                any |= p.kill();
            }
            any
        }
        fn base_context(&self) -> PathContext {
            use windows_sys::Win32::UI::Shell::*;
            let home = known_folder(&FOLDERID_Profile).or_else(|| env_path("USERPROFILE"));
            let documents = known_folder(&FOLDERID_Documents)
                .or_else(|| {
                    self.reg_str(Hive::CurrentUser, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Shell Folders", "Personal")
                        .map(PathBuf::from)
                })
                .or_else(|| home.as_ref().map(|h| h.join("Documents")));
            PathContext {
                local_app_data_low: known_folder(&FOLDERID_LocalAppDataLow).or_else(|| home.as_ref().map(|h| h.join("AppData").join("LocalLow"))),
                app_data: known_folder(&FOLDERID_RoamingAppData).or_else(|| env_path("APPDATA")),
                local_app_data: known_folder(&FOLDERID_LocalAppData).or_else(|| env_path("LOCALAPPDATA")),
                documents,
                saved_games: known_folder(&FOLDERID_SavedGames),
                public: known_folder(&FOLDERID_Public).or_else(|| env_path("PUBLIC")),
                program_data: known_folder(&FOLDERID_ProgramData).or_else(|| env_path("ProgramData")),
                win_dir: env_path("SystemRoot").or_else(|| env_path("windir")),
                os_user: std::env::var("USERNAME").ok(),
                home,
                ..Default::default()
            }
        }

        fn reg_str(&self, hive: Hive, key: &str, value: &str) -> Option<String> {
            hkey(hive).open_subkey(key).ok()?.get_value::<String, _>(value).ok()
        }

        fn reg_subkeys(&self, hive: Hive, key: &str) -> Vec<String> {
            match hkey(hive).open_subkey(key) {
                Ok(k) => k.enum_keys().filter_map(|r| r.ok()).collect(),
                Err(_) => vec![],
            }
        }

        fn fixed_drives(&self) -> Vec<PathBuf> {
            (b'C'..=b'Z')
                .map(|c| PathBuf::from(format!("{}:\\", c as char)))
                .filter(|p| p.is_dir())
                .collect()
        }

        fn machine_name(&self) -> String {
            std::env::var("COMPUTERNAME").unwrap_or_else(|_| "this-pc".into())
        }

        fn reg_export(&self, key: &str) -> Option<Value> {
            let sub = hkcu_subpath(key)?;
            let k = hkey(Hive::CurrentUser).open_subkey(&sub).ok()?;
            Some(json!({ key: export_key(&k) }))
        }

        fn reg_import(&self, data: &Value) -> Result<()> {
            let Some(map) = data.as_object() else { return Ok(()) };
            for (key, content) in map {
                let Some(sub) = hkcu_subpath(key) else { continue };
                let (k, _) = hkey(Hive::CurrentUser).create_subkey(&sub)?;
                import_key(&k, content)?;
            }
            Ok(())
        }
    }
}

/// The platform for the machine we are running on.
pub fn current() -> Box<dyn Platform> {
    #[cfg(windows)]
    {
        Box::new(WindowsPlatform)
    }
    #[cfg(not(windows))]
    {
        Box::new(GenericPlatform)
    }
}

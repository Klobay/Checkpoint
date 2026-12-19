//! Embeds Checkpoint's NSIS installer (`CHECKPOINT_PAYLOAD`, set by `npm run release`) and
//! the app's version, then builds the Tauri window.

use std::path::{Path, PathBuf};

fn main() {
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());

    println!("cargo:rerun-if-env-changed=CHECKPOINT_PAYLOAD");
    let payload = out.join("payload.exe");
    match std::env::var("CHECKPOINT_PAYLOAD").ok().filter(|p| !p.is_empty()) {
        Some(src) => {
            println!("cargo:rerun-if-changed={src}");
            std::fs::copy(&src, &payload).unwrap_or_else(|e| panic!("CHECKPOINT_PAYLOAD {src}: {e}"));
        }
        // A dev build: the window works, Install explains that nothing is inside.
        None => std::fs::write(&payload, b"").unwrap(),
    }

    let conf = Path::new("../src-tauri/tauri.conf.json");
    println!("cargo:rerun-if-changed={}", conf.display());
    let conf: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(conf).unwrap()).unwrap();
    println!("cargo:rustc-env=CHECKPOINT_APP_VERSION={}", conf["version"].as_str().unwrap_or("0.0.0"));

    // The page is built by `npm run build:installer`. On a fresh clone it isn't there yet;
    // a stand-in lets the workspace build and test without it.
    let page = Path::new("../dist-installer/index.html");
    if !page.exists() {
        std::fs::create_dir_all(page.parent().unwrap()).unwrap();
        std::fs::write(page, "<!doctype html><title>Checkpoint Setup</title><p>Run npm run build:installer, then build again.</p>").unwrap();
    }

    tauri_build::build()
}

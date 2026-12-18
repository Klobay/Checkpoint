//! `art://localhost/<game key>` — serves cover art. Local Steam library cache first,
//! then (when enabled) a cached copy of the Steam CDN portrait image. Only files the
//! app itself knows about are ever served.

use std::sync::Arc;

use tauri::http::{Request, Response, StatusCode};
use tauri::UriSchemeResponder;

use crate::state::AppState;

const CDN: &str = "https://cdn.cloudflare.steamstatic.com/steam/apps";

fn respond(responder: UriSchemeResponder, status: StatusCode, mime: &str, body: Vec<u8>) {
    let resp = Response::builder()
        .status(status)
        .header("Content-Type", mime)
        .header("Cache-Control", "max-age=86400")
        .header("Access-Control-Allow-Origin", "*")
        .body(body)
        .unwrap();
    responder.respond(resp);
}

fn not_found(responder: UriSchemeResponder) {
    respond(responder, StatusCode::NOT_FOUND, "text/plain", vec![]);
}

fn mime_for(path: &std::path::Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref() {
        Some("png") => "image/png",
        Some("webp") => "image/webp",
        _ => "image/jpeg",
    }
}

pub fn handle(state: Arc<AppState>, request: Request<Vec<u8>>, responder: UriSchemeResponder) {
    let raw = request.uri().path().trim_start_matches('/').to_string();
    let key = percent_decode(&raw);
    tauri::async_runtime::spawn(async move {
        if let Some(p) = state.art_path(&key) {
            if let Ok(bytes) = tokio::fs::read(&p).await {
                return respond(responder, StatusCode::OK, mime_for(&p), bytes);
            }
        }
        let Some(id) = state.steam_id(&key) else { return not_found(responder) };
        let cached = state.art_cache.join(format!("{id}.jpg"));
        let missing = state.art_cache.join(format!("{id}.none"));
        if let Ok(bytes) = tokio::fs::read(&cached).await {
            return respond(responder, StatusCode::OK, "image/jpeg", bytes);
        }
        if !state.settings().download_art || missing.exists() {
            return not_found(responder);
        }
        match download(id).await {
            Ok(Some(bytes)) => {
                let _ = tokio::fs::create_dir_all(&state.art_cache).await;
                let _ = tokio::fs::write(&cached, &bytes).await;
                respond(responder, StatusCode::OK, "image/jpeg", bytes)
            }
            Ok(None) => {
                let _ = tokio::fs::create_dir_all(&state.art_cache).await;
                let _ = tokio::fs::write(&missing, b"").await;
                not_found(responder)
            }
            Err(_) => not_found(responder), // offline: try again next time
        }
    });
}

async fn download(id: u32) -> Result<Option<Vec<u8>>, reqwest::Error> {
    let client = reqwest::Client::builder().timeout(std::time::Duration::from_secs(10)).build()?;
    let resp = client.get(format!("{CDN}/{id}/library_600x900_2x.jpg")).send().await?;
    let resp = if resp.status().is_success() { resp } else { client.get(format!("{CDN}/{id}/library_600x900.jpg")).send().await? };
    if !resp.status().is_success() {
        return Ok(None);
    }
    Ok(Some(resp.bytes().await?.to_vec()))
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    #[test]
    fn decodes_percent_escapes() {
        assert_eq!(super::percent_decode("Hollow%20Knight"), "Hollow Knight");
        assert_eq!(super::percent_decode("steam%3A999"), "steam:999");
        assert_eq!(super::percent_decode("Pok%C3%A9mon"), "Pokémon");
        assert_eq!(super::percent_decode("bad%2"), "bad%2");
    }
}

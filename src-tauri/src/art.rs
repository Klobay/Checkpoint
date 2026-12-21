//! `art://localhost/<game key>` serves a game's cover (portrait), and
//! `art://localhost/<game key>?banner` its banner (a wide background) and `?logo` its logo
//! (the game's name as artwork, on a transparent background). First hit wins:
//!
//! 1. an image the user picked (`art/custom/`);
//! 2. Steam's own library cache on this PC;
//! 3. online, when enabled: Steam's store service for the game's Steam app ID (current,
//!    hashed asset paths included), else a Steam store search by the game's name, else
//!    GOG's catalog by name.
//!
//! Online results are cached in `art/`, including "nothing found" markers, which expire
//! after a week so new store pages are picked up. Only the game's name or Steam app ID
//! leaves the PC. Offline or failed lookups leave no marker and are retried next time.

use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use serde::Deserialize;
use tauri::http::{Request, Response, StatusCode};
use tauri::UriSchemeResponder;
use tokio::sync::Semaphore;

use crate::state::AppState;

const STEAM_ASSETS: &str = "https://shared.akamai.steamstatic.com/store_item_assets/";
const STEAM_CDN: &str = "https://cdn.cloudflare.steamstatic.com/steam/apps";
const MISS_DAYS: u64 = 7;
const IMAGE_EXTS: [&str; 4] = ["jpg", "png", "webp", "jpeg"];

fn respond(responder: UriSchemeResponder, status: StatusCode, mime: &str, body: Vec<u8>) {
    let resp = Response::builder()
        .status(status)
        .header("Content-Type", mime)
        .header("Cache-Control", "no-cache")
        .header("Access-Control-Allow-Origin", "*")
        .body(body)
        .unwrap();
    responder.respond(resp);
}

fn not_found(responder: UriSchemeResponder) {
    respond(responder, StatusCode::NOT_FOUND, "text/plain", vec![]);
}

fn mime_for(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref() {
        Some("png") => "image/png",
        Some("webp") => "image/webp",
        _ => "image/jpeg",
    }
}

/// Which of a game's images.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Portrait library cover.
    Cover,
    /// Wide background with no logo or text.
    Banner,
    /// The game's name as artwork, transparent, shown over the banner.
    Logo,
}

impl Kind {
    /// `banner` among the request's query parameters asks for the banner.
    pub fn from_query(query: Option<&str>) -> Kind {
        let has = |name: &str| query.is_some_and(|q| q.split('&').any(|p| p == name));
        if has("banner") {
            Kind::Banner
        } else if has("logo") {
            Kind::Logo
        } else {
            Kind::Cover
        }
    }

    /// Added to the game's file names in the art folder.
    fn suffix(self) -> &'static str {
        match self {
            Kind::Cover => "",
            Kind::Banner => "-banner",
            Kind::Logo => "-logo",
        }
    }

    /// Images found online are kept as this; logos keep their transparency.
    fn cached_ext(self) -> &'static str {
        match self {
            Kind::Logo => "png",
            _ => "jpg",
        }
    }

    fn cached_mime(self) -> &'static str {
        match self {
            Kind::Logo => "image/png",
            _ => "image/jpeg",
        }
    }
}

/// File-name-safe, collision-resistant name for a game key.
pub fn cache_name(key: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in key.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{}-{:012x}", checkpoint_core::vault::slug(key), h & 0xffff_ffff_ffff)
}

/// The image the user picked for `key`, if any.
pub fn custom_image(cache: &Path, key: &str, kind: Kind) -> Option<PathBuf> {
    let base = cache.join("custom").join(format!("{}{}", cache_name(key), kind.suffix()));
    IMAGE_EXTS.iter().map(|e| base.with_extension(e)).find(|p| p.is_file())
}

pub fn custom_cover(cache: &Path, key: &str) -> Option<PathBuf> {
    custom_image(cache, key, Kind::Cover)
}

fn fresh_marker(p: &Path) -> bool {
    p.metadata()
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|age| age < Duration::from_secs(MISS_DAYS * 86_400))
}

/// At most a few lookups at once, so opening the Library doesn't flood the stores.
fn limiter() -> &'static Semaphore {
    static S: OnceLock<Semaphore> = OnceLock::new();
    S.get_or_init(|| Semaphore::new(4))
}

pub fn handle(state: Arc<AppState>, request: Request<Vec<u8>>, responder: UriSchemeResponder) {
    let raw = request.uri().path().trim_start_matches('/').to_string();
    let key = percent_decode(&raw);
    if request.uri().query().is_some_and(|q| q.split('&').any(|p| p.starts_with("overlay-frame"))) {
        tauri::async_runtime::spawn(async move {
            match tauri::async_runtime::spawn_blocking(crate::overlay::frame_bmp).await.ok().flatten() {
                Some(bytes) => respond(responder, StatusCode::OK, "image/bmp", bytes),
                None => not_found(responder),
            }
        });
        return;
    }
    if let Some(name) = request.uri().query().and_then(|q| q.split('&').find_map(|p| p.strip_prefix("shot="))).map(percent_decode) {
        let game = (key != crate::extras::NO_GAME).then_some(key.as_str());
        let dir = crate::extras::screenshots_dir(&state, game);
        let small = crate::extras::thumbs_dir(&state, game).join(crate::extras::thumb_name(&name));
        let thumb = request.uri().query().is_some_and(|q| q.split('&').any(|p| p == "thumb"));
        tauri::async_runtime::spawn(async move {
            if !crate::extras::valid_shot_name(&name) {
                return not_found(responder);
            }
            if thumb {
                if let Ok(bytes) = tokio::fs::read(&small).await {
                    return respond(responder, StatusCode::OK, "image/png", bytes);
                }
            }
            match tokio::fs::read(dir.join(&name)).await {
                Ok(bytes) => respond(responder, StatusCode::OK, "image/png", bytes),
                Err(_) => not_found(responder),
            }
        });
        return;
    }
    let kind = Kind::from_query(request.uri().query());
    tauri::async_runtime::spawn(async move {
        let local = match kind {
            Kind::Cover => state.art_path(&key),
            Kind::Banner => state.hero_path(&key),
            Kind::Logo => state.logo_path(&key),
        };
        for p in custom_image(&state.art_cache, &key, kind).into_iter().chain(local) {
            if let Ok(bytes) = tokio::fs::read(&p).await {
                return respond(responder, StatusCode::OK, mime_for(&p), bytes);
            }
        }
        let name = format!("{}{}", cache_name(&key), kind.suffix());
        let cached = state.art_cache.join(format!("{name}.{}", kind.cached_ext()));
        let missing = state.art_cache.join(format!("{name}.none"));
        if let Ok(bytes) = tokio::fs::read(&cached).await {
            return respond(responder, StatusCode::OK, kind.cached_mime(), bytes);
        }
        if !state.settings().download_art || fresh_marker(&missing) {
            return not_found(responder);
        }
        let _permit = limiter().acquire().await;
        // Another request for the same game may have finished while this one waited.
        if let Ok(bytes) = tokio::fs::read(&cached).await {
            return respond(responder, StatusCode::OK, kind.cached_mime(), bytes);
        }
        let title = state.title_for(&key);
        match find_image(kind, state.steam_id(&key), title.as_deref()).await {
            Ok(Some(bytes)) => {
                let _ = tokio::fs::create_dir_all(&state.art_cache).await;
                let _ = tokio::fs::write(&cached, &bytes).await;
                let _ = tokio::fs::remove_file(&missing).await;
                respond(responder, StatusCode::OK, kind.cached_mime(), bytes)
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

fn client() -> Result<reqwest::Client, reqwest::Error> {
    reqwest::Client::builder().timeout(Duration::from_secs(12)).user_agent("Checkpoint").build()
}

/// `Ok(None)`: the stores answered and have no such image. `Err`: couldn't ask (offline).
async fn find_image(kind: Kind, steam_id: Option<u32>, title: Option<&str>) -> Result<Option<Vec<u8>>, reqwest::Error> {
    let c = client()?;
    if let Some(id) = steam_id {
        if let Some(bytes) = steam_image(&c, kind, id).await? {
            return Ok(Some(bytes));
        }
    }
    let Some(title) = title.map(str::trim).filter(|t| !t.is_empty()) else { return Ok(None) };
    if steam_id.is_none() {
        if let Some(id) = steam_search(&c, title).await? {
            if let Some(bytes) = steam_image(&c, kind, id).await? {
                return Ok(Some(bytes));
            }
        }
    }
    gog_image(&c, kind, title).await
}

#[derive(Deserialize)]
struct ItemsResponse {
    response: ItemsInner,
}
#[derive(Deserialize, Default)]
struct ItemsInner {
    #[serde(default)]
    store_items: Vec<StoreItem>,
}
#[derive(Deserialize)]
struct StoreItem {
    #[serde(default)]
    assets: Option<Assets>,
}
#[derive(Deserialize)]
struct Assets {
    asset_url_format: Option<String>,
    library_capsule: Option<String>,
    library_capsule_2x: Option<String>,
    library_hero: Option<String>,
    library_logo: Option<String>,
    library_logo_2x: Option<String>,
}

async fn get_image(c: &reqwest::Client, url: &str) -> Result<Option<Vec<u8>>, reqwest::Error> {
    let r = c.get(url).send().await?;
    if !r.status().is_success() {
        return Ok(None);
    }
    let is_image = r.headers().get("content-type").and_then(|v| v.to_str().ok()).is_some_and(|t| t.starts_with("image/"));
    let bytes = r.bytes().await?;
    Ok((is_image && bytes.len() > 1024).then(|| bytes.to_vec()))
}

/// A Steam app's library cover or hero, from the store service's asset list, else the CDN.
async fn steam_image(c: &reqwest::Client, kind: Kind, id: u32) -> Result<Option<Vec<u8>>, reqwest::Error> {
    let input = format!(
        r#"{{"ids":[{{"appid":{id}}}],"context":{{"language":"english","country_code":"US"}},"data_request":{{"include_assets":true}}}}"#
    );
    let items: Option<ItemsResponse> = c
        .get("https://api.steampowered.com/IStoreBrowseService/GetItems/v1/")
        .query(&[("input_json", input)])
        .send()
        .await?
        .json()
        .await
        .ok();
    let assets = items.and_then(|i| i.response.store_items.into_iter().next()).and_then(|i| i.assets);
    if let Some(a) = assets {
        if let Some(fmt) = &a.asset_url_format {
            // The 1x hero is already 1920 wide; the 2x one is several megabytes.
            let logo_2x = Some("logo_2x.png".to_string());
            let logo = Some("logo.png".to_string());
            let files = match kind {
                Kind::Cover => [&a.library_capsule_2x, &a.library_capsule, &None, &None],
                Kind::Banner => [&a.library_hero, &None, &None, &None],
                // Not always listed: the files are there for most games all the same.
                Kind::Logo => [&a.library_logo_2x, &a.library_logo, &logo_2x, &logo],
            };
            for file in files.into_iter().flatten() {
                let url = format!("{STEAM_ASSETS}{}", fmt.replace("${FILENAME}", file));
                if let Some(bytes) = get_image(c, &url).await? {
                    return Ok(Some(bytes));
                }
            }
        }
    }
    let files: &[&str] = match kind {
        Kind::Cover => &["library_600x900_2x.jpg", "library_600x900.jpg"],
        Kind::Banner => &["library_hero.jpg"],
        Kind::Logo => &["logo.png"],
    };
    for file in files {
        if let Some(bytes) = get_image(c, &format!("{STEAM_CDN}/{id}/{file}")).await? {
            return Ok(Some(bytes));
        }
    }
    Ok(None)
}

#[derive(Deserialize)]
struct SearchResponse {
    #[serde(default)]
    items: Vec<SearchItem>,
}
#[derive(Deserialize)]
struct SearchItem {
    id: u32,
    name: String,
    #[serde(default, rename = "type")]
    kind: String,
}

async fn steam_search(c: &reqwest::Client, title: &str) -> Result<Option<u32>, reqwest::Error> {
    let r: Option<SearchResponse> = c
        .get("https://store.steampowered.com/api/storesearch/")
        .query(&[("term", title), ("l", "english"), ("cc", "US")])
        .send()
        .await?
        .json()
        .await
        .ok();
    Ok(r.and_then(|r| r.items.into_iter().find(|i| i.kind == "app" && titles_match(title, &i.name)).map(|i| i.id)))
}

#[derive(Deserialize)]
struct GogResponse {
    #[serde(default)]
    products: Vec<GogProduct>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GogProduct {
    title: String,
    cover_vertical: Option<String>,
    galaxy_background_image: Option<String>,
    logo: Option<String>,
    cover_horizontal: Option<String>,
    #[serde(default)]
    product_type: String,
}

async fn gog_image(c: &reqwest::Client, kind: Kind, title: &str) -> Result<Option<Vec<u8>>, reqwest::Error> {
    let r: Option<GogResponse> = c
        .get("https://catalog.gog.com/v1/catalog")
        .query(&[("query", format!("like:{title}")), ("limit", "10".into()), ("locale", "en-US".into())])
        .send()
        .await?
        .json()
        .await
        .ok();
    let Some(url) = r.and_then(|r| {
        r.products
            .into_iter()
            .find(|p| p.product_type != "dlc" && titles_match(title, &p.title))
            .and_then(|p| match kind {
                Kind::Cover => p.cover_vertical,
                Kind::Banner => p.galaxy_background_image.or(p.cover_horizontal),
                Kind::Logo => p.logo,
            })
    }) else {
        return Ok(None);
    };
    get_image(c, &url).await
}

const EDITION_WORDS: [&str; 13] = [
    "the final cut",
    "remastered",
    "definitive edition",
    "game of the year edition",
    "goty edition",
    "complete edition",
    "deluxe edition",
    "enhanced edition",
    "ultimate edition",
    "gold edition",
    "standard edition",
    "directors cut",
    "anniversary edition",
];

fn norm(s: &str) -> String {
    s.chars()
        .filter(|c| !matches!(c, '™' | '®' | '©' | '\'' | '’'))
        .map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn strip_edition(s: &str) -> String {
    let mut n = norm(s);
    for w in EDITION_WORDS {
        if let Some(rest) = n.strip_suffix(w) {
            n = rest.trim_end().to_string();
        }
    }
    n
}

/// Whether a store's product name is the same game as `title`. Trademark signs,
/// punctuation and edition names don't matter; a different game in the same series does.
pub fn titles_match(title: &str, candidate: &str) -> bool {
    let (a, b) = (norm(title), norm(candidate));
    !a.is_empty() && (a == b || strip_edition(title) == strip_edition(candidate))
}

/// Copy an image the user picked to be the cover or banner for `key`.
pub fn set_custom(cache: &Path, key: &str, kind: Kind, src: &Path) -> Result<(), String> {
    let ext = src.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).unwrap_or_default();
    if !IMAGE_EXTS.contains(&ext.as_str()) {
        return Err("Choose a JPG, PNG or WebP image.".into());
    }
    let dir = cache.join("custom");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    clear_custom(cache, key, kind);
    std::fs::copy(src, dir.join(format!("{}{}", cache_name(key), kind.suffix())).with_extension(ext))
        .map_err(|e| format!("Couldn't copy the image. {}", checkpoint_core::explain::io(&e)))?;
    Ok(())
}

pub fn clear_custom(cache: &Path, key: &str, kind: Kind) {
    while let Some(p) = custom_image(cache, key, kind) {
        if std::fs::remove_file(&p).is_err() {
            break;
        }
    }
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
    use super::*;

    #[test]
    fn decodes_percent_escapes() {
        assert_eq!(percent_decode("Hollow%20Knight"), "Hollow Knight");
        assert_eq!(percent_decode("steam%3A999"), "steam:999");
        assert_eq!(percent_decode("Pok%C3%A9mon"), "Pokémon");
        assert_eq!(percent_decode("bad%2"), "bad%2");
    }

    #[test]
    fn titles_match_ignores_marks_and_editions() {
        assert!(titles_match("The Last of Us Part II Remastered", "The Last of Us™ Part II Remastered"));
        assert!(titles_match("Assassin's Creed Odyssey", "Assassin’s Creed® Odyssey"));
        assert!(titles_match("Batman: Arkham Origins", "Batman™: Arkham Origins"));
        assert!(titles_match("Disco Elysium", "Disco Elysium - The Final Cut"));
        assert!(titles_match("Cyberpunk 2077", "Cyberpunk 2077: Ultimate Edition"));
        assert!(titles_match("Skyrim Special Edition", "Skyrim Special Edition"));
        assert!(!titles_match("Doom", "Doom Eternal"));
        assert!(!titles_match("It Takes Two", "It Takes Another Two"));
        assert!(!titles_match("", ""));
    }

    /// Hits the real stores: `cargo test -p checkpoint live_cover -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn live_cover_lookup() {
        let cases: [(Option<u32>, &str); 6] = [
            (None, "It Takes Two"),
            (Some(2531310), "The Last of Us Part II Remastered"),
            (None, "Assassin's Creed Odyssey"),
            (Some(1811260), "FIFA 23"),
            (None, "Batman: Arkham Origins"),
            (None, "Frostpunk 2"),
        ];
        for (id, title) in cases {
            let r = tauri::async_runtime::block_on(find_image(Kind::Cover, id, Some(title)));
            let found = r.as_ref().map(|o| o.as_ref().map(|b| b.len()));
            println!("{title}: {found:?}");
            assert!(matches!(found, Ok(Some(n)) if n > 10_000), "{title}");
        }
        let gog = tauri::async_runtime::block_on(async { gog_image(&client().unwrap(), Kind::Cover, "Cyberpunk 2077").await });
        println!("GOG Cyberpunk 2077: {:?}", gog.as_ref().map(|o| o.as_ref().map(|b| b.len())));
        assert!(matches!(gog, Ok(Some(_))));
        for (id, title) in [(Some(1551360), "Forza Horizon 5"), (None, "Hades")] {
            let r = tauri::async_runtime::block_on(find_image(Kind::Banner, id, Some(title)));
            println!("banner {title}: {:?}", r.as_ref().map(|o| o.as_ref().map(|b| b.len())));
            assert!(matches!(r, Ok(Some(n)) if n.len() > 10_000), "banner {title}");
        }
        let gog = tauri::async_runtime::block_on(async { gog_image(&client().unwrap(), Kind::Banner, "Cyberpunk 2077").await });
        assert!(matches!(gog, Ok(Some(_))));
        for (id, title) in [(Some(1551360), "Forza Horizon 5"), (None, "Hades"), (None, "Cyberpunk 2077")] {
            let r = tauri::async_runtime::block_on(find_image(Kind::Logo, id, Some(title)));
            println!("logo {title}: {:?}", r.as_ref().map(|o| o.as_ref().map(|b| b.len())));
            assert!(matches!(r, Ok(Some(ref b)) if b.starts_with(b"\x89PNG")), "logo {title}");
        }
        let none = tauri::async_runtime::block_on(find_image(Kind::Cover, None, Some("Zzqx Not A Real Game 9481")));
        assert!(matches!(none, Ok(None)));
    }

    #[test]
    fn cache_names_are_safe_and_distinct() {
        let a = cache_name("steam:999");
        let b = cache_name("Steam 999");
        assert_ne!(a, b);
        assert!(a.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'));
    }

    #[test]
    fn custom_cover_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let img = dir.path().join("pic.PNG");
        std::fs::write(&img, b"png").unwrap();
        assert!(set_custom(dir.path(), "Hades", Kind::Cover, &dir.path().join("x.txt")).is_err());
        set_custom(dir.path(), "Hades", Kind::Cover, &img).unwrap();
        assert!(custom_cover(dir.path(), "Hades").unwrap().ends_with(format!("{}.png", cache_name("Hades"))));
        clear_custom(dir.path(), "Hades", Kind::Cover);
        assert!(custom_cover(dir.path(), "Hades").is_none());
    }

    #[test]
    fn banner_and_cover_are_kept_apart() {
        let dir = tempfile::tempdir().unwrap();
        let img = dir.path().join("wide.jpg");
        std::fs::write(&img, b"jpg").unwrap();
        set_custom(dir.path(), "Hades", Kind::Banner, &img).unwrap();
        assert!(custom_cover(dir.path(), "Hades").is_none());
        let banner = custom_image(dir.path(), "Hades", Kind::Banner).unwrap();
        assert!(banner.ends_with(format!("{}-banner.jpg", cache_name("Hades"))));
        set_custom(dir.path(), "Hades", Kind::Cover, &img).unwrap();
        clear_custom(dir.path(), "Hades", Kind::Cover);
        assert_eq!(custom_image(dir.path(), "Hades", Kind::Banner), Some(banner));
    }

    #[test]
    fn banner_is_asked_for_in_the_query() {
        assert!(Kind::from_query(None) == Kind::Cover);
        assert!(Kind::from_query(Some("v=3")) == Kind::Cover);
        assert!(Kind::from_query(Some("banner")) == Kind::Banner);
        assert!(Kind::from_query(Some("banner&v=3")) == Kind::Banner);
        assert!(Kind::from_query(Some("v=3&banner")) == Kind::Banner);
    }

    #[test]
    fn logo_is_asked_for_in_the_query() {
        assert!(Kind::from_query(Some("logo")) == Kind::Logo);
        assert!(Kind::from_query(Some("logo&v=2")) == Kind::Logo);
        assert!(Kind::from_query(Some("v=2&logo")) == Kind::Logo);
    }

    #[test]
    fn logo_is_cached_apart_from_cover_and_banner() {
        assert_eq!(Kind::Logo.suffix(), "-logo");
        assert_eq!(Kind::Logo.cached_ext(), "png");
        assert_eq!(Kind::Banner.cached_ext(), "jpg");
        assert_eq!(Kind::Cover.cached_ext(), "jpg");
    }
}

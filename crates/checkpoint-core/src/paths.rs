//! Save-path placeholders: expansion, glob resolution and "templatizing"
//! absolute paths back into portable templates.

use std::path::{Path, PathBuf};

/// Values for every placeholder the save-path database uses.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PathContext {
    pub home: Option<PathBuf>,
    pub app_data: Option<PathBuf>,
    pub local_app_data: Option<PathBuf>,
    pub local_app_data_low: Option<PathBuf>,
    pub documents: Option<PathBuf>,
    pub public: Option<PathBuf>,
    pub program_data: Option<PathBuf>,
    pub win_dir: Option<PathBuf>,
    pub os_user: Option<String>,
    /// Store library root (e.g. a Steam library folder).
    pub root: Option<PathBuf>,
    /// Install folder name.
    pub game: Option<String>,
    /// Full install path.
    pub base: Option<PathBuf>,
    /// The Saved Games folder when Windows reports it (it can be moved to another drive).
    pub saved_games: Option<PathBuf>,
}

impl PathContext {
    /// A copy of this context bound to a specific game installation.
    pub fn for_game(&self, root: Option<PathBuf>, base: Option<PathBuf>) -> PathContext {
        let mut ctx = self.clone();
        ctx.game = base
            .as_ref()
            .and_then(|b| b.file_name())
            .map(|n| n.to_string_lossy().into_owned());
        ctx.root = root;
        ctx.base = base;
        ctx
    }
}

fn to_slash(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/").trim_end_matches('/').to_string()
}

/// Expand a template like `<winAppData>/Studio/Game/*.sav`. Returns `None` when a
/// placeholder it needs has no value in `ctx`. Output uses `/` separators.
pub fn expand(template: &str, ctx: &PathContext) -> Option<String> {
    let mut out = String::with_capacity(template.len() + 32);
    let mut rest = template;
    // Saved Games and Documents can be moved (another drive, OneDrive): follow the real folder.
    for (prefix, real) in [("<home>/Saved Games", &ctx.saved_games), ("<home>/Documents", &ctx.documents)] {
        let Some(real) = real else { continue };
        let Some(tail) = template.strip_prefix(prefix) else { continue };
        if tail.is_empty() || tail.starts_with('/') {
            out.push_str(&to_slash(real));
            rest = tail;
            break;
        }
    }
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        let after = &rest[start..];
        let Some(end) = after.find('>') else {
            out.push_str(after);
            rest = "";
            break;
        };
        let name = &after[1..end];
        let value: Option<String> = match name {
            "home" => ctx.home.as_deref().map(to_slash),
            "winAppData" => ctx.app_data.as_deref().map(to_slash),
            "winLocalAppData" => ctx.local_app_data.as_deref().map(to_slash),
            "winLocalAppDataLow" => ctx
                .local_app_data_low
                .as_deref()
                .map(to_slash)
                .or_else(|| ctx.home.as_deref().map(|h| format!("{}/AppData/LocalLow", to_slash(h)))),
            "winDocuments" => ctx.documents.as_deref().map(to_slash),
            "winPublic" => ctx.public.as_deref().map(to_slash),
            "winProgramData" => ctx.program_data.as_deref().map(to_slash),
            "winDir" => ctx.win_dir.as_deref().map(to_slash),
            "osUserName" => ctx.os_user.clone(),
            "root" => ctx.root.as_deref().map(to_slash),
            "game" => ctx.game.clone(),
            "base" => ctx.base.as_deref().map(to_slash),
            "storeUserId" | "storeGameId" => Some("*".to_string()),
            // Unknown placeholder: keep literally so it never matches anything real.
            _ => return None,
        };
        out.push_str(&value?);
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    Some(out)
}

/// True when the pattern contains glob wildcards. Only `*` and `?` count:
/// square brackets are common in real folder names and are always literal.
pub fn has_glob(pattern: &str) -> bool {
    pattern.contains(['*', '?'])
}

/// Split a pattern into its longest glob-free directory prefix and the remaining
/// pattern (if any). `C:/a/b*/c` → (`C:/a`, Some(`b*/c`)).
pub fn split_static_prefix(pattern: &str) -> (PathBuf, Option<String>) {
    if !has_glob(pattern) {
        return (PathBuf::from(pattern), None);
    }
    let parts: Vec<&str> = pattern.split('/').collect();
    let idx = parts.iter().position(|p| has_glob(p)).unwrap_or(parts.len());
    let prefix = parts[..idx].join("/");
    let rest = parts[idx..].join("/");
    (PathBuf::from(if prefix.is_empty() { "/".to_string() } else { prefix }), Some(rest))
}

/// Resolve a (possibly globbed) expanded pattern to existing paths.
/// Matching is case-insensitive, as on Windows.
pub fn resolve_glob(pattern: &str) -> Vec<PathBuf> {
    if !has_glob(pattern) {
        let p = PathBuf::from(pattern);
        return if p.exists() { vec![p] } else { vec![] };
    }
    let (prefix, _) = split_static_prefix(pattern);
    if !prefix.exists() {
        return vec![];
    }
    let opts = glob::MatchOptions { case_sensitive: false, require_literal_separator: true, require_literal_leading_dot: false };
    // Brackets in real folder names (e.g. "Game [EU]") must stay literal.
    let escaped: String = pattern
        .chars()
        .map(|c| match c {
            '[' => "[[]".to_string(),
            ']' => "[]]".to_string(),
            c => c.to_string(),
        })
        .collect();
    match glob::glob_with(&escaped, opts) {
        Ok(paths) => paths.filter_map(Result::ok).collect(),
        Err(_) => vec![],
    }
}

/// Turn an absolute path into a portable template by replacing the longest
/// known folder prefix with its placeholder. Comparison ignores case and
/// separator style. Paths under no known folder are returned unchanged.
/// Byte length of the part of `s` that matches `prefix` ignoring case, or `None`.
/// Lengths are measured in `s` itself: a case variant can have a different UTF-8 length.
fn ci_prefix_len(s: &str, prefix: &str) -> Option<usize> {
    let target: Vec<char> = prefix.chars().flat_map(char::to_lowercase).collect();
    let mut i = 0;
    for (byte, ch) in s.char_indices() {
        if i == target.len() {
            return Some(byte);
        }
        for lc in ch.to_lowercase() {
            if target.get(i) != Some(&lc) {
                return None;
            }
            i += 1;
        }
    }
    (i == target.len()).then_some(s.len())
}

pub fn templatize(abs: &Path, ctx: &PathContext) -> String {
    let path = to_slash(abs);
    let low = ctx
        .local_app_data_low
        .clone()
        .or_else(|| ctx.home.as_ref().map(|h| h.join("AppData").join("LocalLow")));
    let candidates: [(&str, Option<&Path>); 10] = [
        ("<base>", ctx.base.as_deref()),
        ("<home>/Saved Games", ctx.saved_games.as_deref()),
        ("<winLocalAppDataLow>", low.as_deref()),
        ("<winLocalAppData>", ctx.local_app_data.as_deref()),
        ("<winAppData>", ctx.app_data.as_deref()),
        ("<winDocuments>", ctx.documents.as_deref()),
        ("<winPublic>", ctx.public.as_deref()),
        ("<winProgramData>", ctx.program_data.as_deref()),
        ("<winDir>", ctx.win_dir.as_deref()),
        ("<home>", ctx.home.as_deref()),
    ];
    let mut best: Option<(&str, usize)> = None;
    for (name, value) in candidates {
        let Some(v) = value else { continue };
        let v = to_slash(v);
        if v.is_empty() {
            continue;
        }
        let Some(n) = ci_prefix_len(&path, &v) else { continue };
        let at_boundary = n == path.len() || path.as_bytes()[n] == b'/';
        if at_boundary && best.map_or(true, |(_, len)| n > len) {
            best = Some((name, n));
        }
    }
    match best {
        Some((name, len)) => format!("{}{}", name, &path[len..]),
        None => path,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> PathContext {
        PathContext {
            home: Some("C:/Users/Ana".into()),
            app_data: Some("C:/Users/Ana/AppData/Roaming".into()),
            local_app_data: Some("C:/Users/Ana/AppData/Local".into()),
            local_app_data_low: None,
            documents: Some("C:/Users/Ana/Documents".into()),
            public: Some("C:/Users/Public".into()),
            program_data: Some("C:/ProgramData".into()),
            win_dir: Some("C:/Windows".into()),
            os_user: Some("Ana".into()),
            root: None,
            game: None,
            base: None,
            saved_games: None,
        }
    }

    #[test]
    fn saved_games_follows_the_real_folder() {
        let mut c = ctx();
        assert_eq!(expand("<home>/Saved Games/Studio/X", &c).unwrap(), "C:/Users/Ana/Saved Games/Studio/X");
        c.saved_games = Some("D:/Games/Saved Games".into());
        assert_eq!(expand("<home>/Saved Games/Studio/X", &c).unwrap(), "D:/Games/Saved Games/Studio/X");
        assert_eq!(expand("<home>/Saved Games", &c).unwrap(), "D:/Games/Saved Games");
        assert_eq!(expand("<home>/Saved GamesX/Y", &c).unwrap(), "C:/Users/Ana/Saved GamesX/Y");
    }

    #[test]
    fn documents_under_home_follows_the_real_folder() {
        let mut c = ctx();
        c.documents = Some("C:/Users/Ana/OneDrive/Documents".into());
        assert_eq!(expand("<home>/Documents/My Games/X", &c).unwrap(), "C:/Users/Ana/OneDrive/Documents/My Games/X");
        assert_eq!(expand("<home>/DocumentsX", &c).unwrap(), "C:/Users/Ana/DocumentsX");
    }

    #[test]
    fn moved_saved_games_templatizes_back() {
        let mut c = ctx();
        c.saved_games = Some("D:/Games/Saved Games".into());
        assert_eq!(templatize(Path::new("D:/Games/Saved Games/Studio/X"), &c), "<home>/Saved Games/Studio/X");
        assert_eq!(templatize(Path::new("C:/Users/Ana/Saved Games/Studio/X"), &c), "<home>/Saved Games/Studio/X");
    }

    #[test]
    fn expands_known_placeholders() {
        let c = ctx();
        assert_eq!(expand("<winAppData>/Studio/Game", &c).unwrap(), "C:/Users/Ana/AppData/Roaming/Studio/Game");
        assert_eq!(
            expand("<winLocalAppDataLow>/Team Cherry/Hollow Knight/*.dat", &c).unwrap(),
            "C:/Users/Ana/AppData/LocalLow/Team Cherry/Hollow Knight/*.dat"
        );
        assert_eq!(expand("<home>/Saved Games/<osUserName>", &c).unwrap(), "C:/Users/Ana/Saved Games/Ana");
        let g = c.for_game(Some("D:/SteamLibrary".into()), Some("D:/SteamLibrary/steamapps/common/Celeste".into()));
        assert_eq!(expand("<base>/Saves", &g).unwrap(), "D:/SteamLibrary/steamapps/common/Celeste/Saves");
        assert_eq!(expand("<root>/x/<game>", &g).unwrap(), "D:/SteamLibrary/x/Celeste");
    }

    #[test]
    fn missing_base_returns_none() {
        assert_eq!(expand("<base>/Saves", &ctx()), None);
        assert_eq!(expand("<unknownThing>/x", &ctx()), None);
    }

    #[test]
    fn store_user_id_becomes_glob() {
        let g = ctx().for_game(Some("C:/Steam".into()), None);
        assert_eq!(expand("<root>/userdata/<storeUserId>/504230/remote", &g).unwrap(), "C:/Steam/userdata/*/504230/remote");
    }

    #[test]
    fn templatize_prefers_longest_prefix() {
        let c = ctx();
        assert_eq!(
            templatize(Path::new("C:\\Users\\Ana\\AppData\\LocalLow\\Team Cherry"), &c),
            "<winLocalAppDataLow>/Team Cherry"
        );
        assert_eq!(templatize(Path::new("C:/Users/Ana/AppData/Local/Foo"), &c), "<winLocalAppData>/Foo");
        assert_eq!(templatize(Path::new("c:/users/ana/Saved Games/X"), &c), "<home>/Saved Games/X");
        // A sibling folder that merely shares a prefix string must not match.
        assert_eq!(templatize(Path::new("C:/Users/Anabel/x"), &c), "C:/Users/Anabel/x");
        assert_eq!(templatize(Path::new("E:/Games/Saves"), &c), "E:/Games/Saves");
    }

    #[test]
    fn templatize_roundtrip_unicode_and_redirected_documents() {
        let mut c = ctx();
        c.home = Some("C:/Users/Zoë Ångström".into());
        c.documents = Some("C:/Users/Zoë Ångström/OneDrive/Documents".into());
        let original = Path::new("C:/Users/Zoë Ångström/OneDrive/Documents/My Games/Ünïcode Game [EU]");
        let t = templatize(original, &c);
        assert_eq!(t, "<winDocuments>/My Games/Ünïcode Game [EU]");
        // On another PC the same template lands in that user's documents.
        let mut other = ctx();
        other.documents = Some("D:/Docs".into());
        assert_eq!(expand(&t, &other).unwrap(), "D:/Docs/My Games/Ünïcode Game [EU]");
        assert_eq!(expand(&t, &c).unwrap(), to_slash(original));
    }

    #[test]
    fn templatize_case_mismatch_with_different_byte_lengths() {
        // The registry spells the profile with a Kelvin sign (3 bytes) and the file system with
        // "K" (1 byte); both lowercase to "k". Turkish dotted capital I lowercases to two chars.
        let mut c = ctx();
        c.home = Some("C:/Users/\u{212A}im".into());
        assert_eq!(templatize(Path::new("C:/Users/Kim/AppData/x"), &c), "<home>/AppData/x");
        c.home = Some("C:/Users/\u{130}lker".into());
        assert_eq!(templatize(Path::new("C:/Users/i\u{307}lker/Saves"), &c), "<home>/Saves");
        // No panic and no match when only part of a character lines up.
        assert_eq!(templatize(Path::new("C:/Users/ilker/Saves"), &c), "C:/Users/ilker/Saves");
    }

    #[test]
    fn split_prefix_and_glob_resolution() {
        let dir = tempfile::tempdir().unwrap();
        let base = to_slash(dir.path());
        std::fs::create_dir_all(dir.path().join("Game [EU]/slot1")).unwrap();
        std::fs::write(dir.path().join("Game [EU]/slot1/save.DAT"), b"x").unwrap();
        std::fs::write(dir.path().join("Game [EU]/slot1/other.txt"), b"x").unwrap();
        let (p, rest) = split_static_prefix(&format!("{base}/Game [EU]/*/save.dat"));
        assert_eq!(p, PathBuf::from(format!("{base}/Game [EU]")));
        assert_eq!(rest.as_deref(), Some("*/save.dat"));
        let found = resolve_glob(&format!("{base}/Game [EU]/*/*.dat"));
        assert_eq!(found.len(), 1);
        assert!(resolve_glob(&format!("{base}/Missing/*.dat")).is_empty());
    }
}

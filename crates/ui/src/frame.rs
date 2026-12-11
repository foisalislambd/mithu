//! Frame state logic shared by both editions.
//!
//! The Servo build (`crates/shell`) and Mithu Lite (`app/mithu-lite`)
//! paint the same chrome from [`crate::chrome`]; this module is the
//! matching shared behaviour behind that paint: omnibox suggestions,
//! popup-entrance tracking, bookmark persistence, text editing, and
//! tab-search selection. One implementation, so a UI/UX fix lands in
//! both editions at once. Engine-specific work (webview creation,
//! navigation, focus) stays in each edition.

use std::time::Instant;

use crate::chrome::{self, Suggestion};
use crate::pages::{self, Bookmark, Prefs, Visit};

/// Which popups are open, for entrance-animation tracking. The
/// submenu is excluded on purpose: it rides its parent menu's
/// entrance.
#[derive(Clone, Copy, Default)]
pub struct PopupSet {
    pub menu: bool,
    pub tab_search: bool,
    pub extensions: bool,
    pub profile: bool,
    pub downloads: bool,
    pub page_info: bool,
    pub bookmark_editor: bool,
    pub group_editor: bool,
    /// A site-permission prompt (the Servo build; Lite passes false).
    pub permission: bool,
    /// The omnibox suggestion dropdown has rows.
    pub suggestions: bool,
}

impl PopupSet {
    /// A signature of the open-popup set: any change means a
    /// different popup (or none) most recently opened.
    pub fn signature(&self) -> u64 {
        let flags = [
            self.menu,
            self.tab_search,
            self.extensions,
            self.profile,
            self.downloads,
            self.page_info,
            self.bookmark_editor,
            self.group_editor,
            self.permission,
            self.suggestions,
        ];
        flags
            .iter()
            .enumerate()
            .fold(0u64, |sig, (bit, open)| sig | ((*open as u64) << bit))
    }
}

/// Track popup entrances for the frame's slide animation: when the
/// open-popup signature changes, the newest entrance starts now;
/// closing everything clears it.
pub fn popup_transition(
    sig: u64,
    prev_sig: u64,
    prev_since: Option<Instant>,
    now: Instant,
) -> Option<Instant> {
    if sig == prev_sig {
        prev_since
    } else if sig != 0 {
        Some(now)
    } else {
        None
    }
}

/// The host's raw omnibox matches, in the order they have always
/// been produced: bookmarks first, then history most-recent-first,
/// deduplicated by URL, capped at six rows. History reads
/// `prefs.history`, where visits are recorded with page titles; a
/// visit whose stored title is the URL itself stays single-line
/// instead of repeating the URL.
pub fn suggestions<'a>(
    omnibox: &str,
    focused: bool,
    bookmarks: impl IntoIterator<Item = (&'a str, &'a str)>,
    history: &[Visit],
) -> Vec<Suggestion> {
    if !focused {
        return Vec::new();
    }
    let needle = omnibox.to_ascii_lowercase();
    if needle.is_empty() {
        return Vec::new();
    }
    let mut out: Vec<Suggestion> = Vec::new();
    for (title, url) in bookmarks {
        if title.to_ascii_lowercase().contains(&needle)
            || url.to_ascii_lowercase().contains(&needle)
        {
            out.push(Suggestion::bookmark(title.to_string(), url.to_string()));
        }
    }
    for visit in history.iter().rev() {
        if out.len() >= 6 {
            break;
        }
        if (visit.url.to_ascii_lowercase().contains(&needle)
            || visit.title.to_ascii_lowercase().contains(&needle))
            && !out.iter().any(|row| row.url == visit.url)
        {
            let title = if visit.title == visit.url {
                String::new()
            } else {
                visit.title.clone()
            };
            out.push(Suggestion::history(title, visit.url.clone()));
        }
    }
    out
}

/// The dropdown rows for the current omnibox text: the raw matches
/// shaped by the frame model (search row, cap).
pub fn suggestion_list<'a>(
    omnibox: &str,
    focused: bool,
    bookmarks: impl IntoIterator<Item = (&'a str, &'a str)>,
    history: &[Visit],
) -> Vec<Suggestion> {
    if !focused {
        return Vec::new();
    }
    chrome::build_suggestions(omnibox, suggestions(omnibox, focused, bookmarks, history))
}

/// Write the bookmark mirror back to prefs and save. The mirror
/// predates folders: an entry already stored keeps its folder, a
/// new one lands on the bar. (Star toggles used to mutate only the
/// mirror, so they vanished at the next prefs sync.)
pub fn persist_bookmarks(prefs: &mut Prefs, mirror: &[(String, String)]) {
    let stored: std::collections::HashMap<&str, &str> = prefs
        .bookmarks
        .iter()
        .map(|mark| (mark.url.as_str(), mark.folder.as_str()))
        .collect();
    prefs.bookmarks = mirror
        .iter()
        .map(|(title, url)| Bookmark {
            title: title.clone(),
            url: url.clone(),
            folder: stored
                .get(url.as_str())
                .map(|folder| folder.to_string())
                .unwrap_or_else(|| "Bookmarks bar".into()),
        })
        .collect();
    pages::save(&pages::path(), prefs);
    pages::sync_runtime(prefs);
}

/// The stored bookmark for `url`, as (title, folder), if any.
pub fn bookmark_existing(prefs: &Prefs, url: &str) -> Option<(String, String)> {
    prefs
        .bookmarks
        .iter()
        .find(|mark| mark.url == url)
        .map(|mark| (mark.title.clone(), mark.folder.clone()))
}

/// Open `path` in the OS file manager; with `folder`, reveal its
/// containing folder instead.
pub fn reveal_path(path: &str, folder: bool) {
    let target = if folder {
        std::path::Path::new(path)
            .parent()
            .map(|dir| dir.to_path_buf())
            .unwrap_or_else(|| std::path::PathBuf::from(path))
    } else {
        std::path::PathBuf::from(path)
    };
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", &target.display().to_string()])
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(&target).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(&target).spawn();
    }
}

/// Byte index of the `cursor`-th char (the caret is counted in
/// chars, not bytes).
pub fn byte_at(text: &str, cursor: usize) -> usize {
    text.char_indices()
        .nth(cursor)
        .map(|(index, _)| index)
        .unwrap_or(text.len())
}

/// Insert at the caret, replacing a select-all first.
pub fn insert_char(text: &mut String, cursor: &mut usize, select_all: &mut bool, ch: char) {
    if *select_all {
        text.clear();
        *cursor = 0;
        *select_all = false;
    }
    let byte = byte_at(text, *cursor);
    text.insert(byte, ch);
    *cursor += 1;
}

/// Backspace at the caret, or clear a select-all. Returns whether
/// anything changed.
pub fn backspace(text: &mut String, cursor: &mut usize, select_all: &mut bool) -> bool {
    if *select_all {
        text.clear();
        *cursor = 0;
        *select_all = false;
        return true;
    }
    if *cursor == 0 {
        return false;
    }
    *cursor -= 1;
    let byte = byte_at(text, *cursor);
    text.remove(byte);
    true
}

/// Arrow keys in the tab-search panel: the new selection within
/// the filtered list, or `None` when there are no matches.
pub fn tab_search_move(sel: Option<usize>, dir: i32, matches: usize) -> Option<usize> {
    if matches == 0 {
        return None;
    }
    Some(match sel {
        Some(sel) => (sel as i32 + dir).clamp(0, matches as i32 - 1) as usize,
        None if dir >= 0 => 0,
        None => matches - 1,
    })
}

/// Enter in the tab-search panel: the selected match, or the
/// first match when nothing is selected.
pub fn tab_search_target(sel: Option<usize>, matches: &[usize]) -> Option<usize> {
    sel.and_then(|sel| matches.get(sel).copied())
        .or_else(|| matches.first().copied())
}

/// URL equality ignoring trailing slashes.
pub fn same_url(left: &str, right: &str) -> bool {
    left.trim_end_matches('/') == right.trim_end_matches('/')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn visit(title: &str, url: &str) -> Visit {
        Visit {
            title: title.into(),
            url: url.into(),
            at: 0,
        }
    }

    #[test]
    fn popup_signature_bits_are_stable() {
        assert_eq!(PopupSet::default().signature(), 0);
        let set = PopupSet {
            menu: true,
            suggestions: true,
            ..Default::default()
        };
        assert_eq!(set.signature(), (1 << 0) | (1 << 9));
        let now = Instant::now();
        assert_eq!(popup_transition(1, 0, None, now), Some(now));
        assert_eq!(popup_transition(1, 1, Some(now), now), Some(now));
        assert_eq!(popup_transition(0, 1, Some(now), now), None);
    }

    #[test]
    fn suggestions_bookmarks_then_history_deduped() {
        let marks = [("Example", "https://example.com/")];
        let history = [
            visit("https://example.com/", "https://example.com/"),
            visit("Example docs", "https://example.org/docs"),
        ];
        let rows = suggestions("example", true, marks, &history);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].url, "https://example.com/");
        assert_eq!(rows[1].title, "Example docs");
        assert!(suggestions("", true, marks, &history).is_empty());
        assert!(suggestions("example", false, marks, &history).is_empty());
    }

    #[test]
    fn text_editing_uses_char_caret() {
        let mut text = "aé".to_string();
        let (mut cursor, mut all) = (2, false);
        insert_char(&mut text, &mut cursor, &mut all, 'b');
        assert_eq!(text, "aéb");
        assert!(backspace(&mut text, &mut cursor, &mut all));
        assert_eq!(text, "aé");
        all = true;
        assert!(backspace(&mut text, &mut cursor, &mut all));
        assert!(text.is_empty() && !all);
        assert!(!backspace(&mut text, &mut cursor, &mut all));
    }

    #[test]
    fn tab_search_selection_wraps_to_ends() {
        assert_eq!(tab_search_move(None, 1, 3), Some(0));
        assert_eq!(tab_search_move(None, -1, 3), Some(2));
        assert_eq!(tab_search_move(Some(2), 1, 3), Some(2));
        assert_eq!(tab_search_move(None, 1, 0), None);
        assert_eq!(tab_search_target(Some(1), &[4, 5]), Some(5));
        assert_eq!(tab_search_target(None, &[4, 5]), Some(4));
        assert_eq!(tab_search_target(None, &[]), None);
        assert!(same_url("https://a.test/", "https://a.test"));
    }
}

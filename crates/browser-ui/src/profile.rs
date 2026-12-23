//! Profile data is an authoritative snapshot from the embedder.
use super::*;
#[derive(Clone, Debug)]
pub struct Extension {
    pub id: Id,
    pub name: String,
    pub description: String,
    pub version: String,
    pub permissions: Vec<String>,
    pub enabled: bool,
    pub pinned: bool,
}
#[derive(Clone, Debug)]
pub struct Record {
    pub id: Id,
    pub name: String,
    pub detail: String,
}
#[derive(Debug, Clone, Default)]
pub struct Profile {
    pub extensions: Vec<Extension>,
    pub bookmarks: Vec<Record>,
    pub history: Vec<Record>,
    pub downloads: Vec<Record>,
    pub block_third_party: bool,
    pub ask_download: bool,
    pub search_provider: String,
    pub restore_session: bool,
    pub default_browser: bool,
    pub language: String,
    /// Zero selects the default web content size of 16 px.
    pub font_size: u8,
    pub hardware_acceleration: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Settings,
    Startup,
    Languages,
    Accessibility,
    Extensions,
    History,
    Bookmarks,
    Downloads,
    Privacy,
    Details(Id),
    Remove(Id),
    Clear,
    Search,
}
impl Screen {
    pub fn searchable(self) -> bool {
        matches!(
            self,
            Self::Settings | Self::Extensions | Self::History | Self::Downloads | Self::Bookmarks
        )
    }
    pub fn name(self) -> &'static str {
        use Screen::*;
        match self {
            Settings => "Settings",
            Startup => "On startup",
            Languages => "Languages",
            Accessibility => "Accessibility",
            Extensions => "Extensions",
            History => "History",
            Bookmarks => "Bookmarks",
            Downloads => "Downloads",
            Privacy => "Privacy and security",
            Details(_) => "Extension details",
            Remove(_) => "Remove extension?",
            Clear => "Clear browsing history?",
            Search => "Search engine",
        }
    }
    pub fn parent(self) -> Option<Self> {
        use Screen::*;
        match self {
            Details(_) => Some(Extensions),
            Remove(id) => Some(Details(id)),
            Privacy | Search | Startup | Languages | Accessibility => Some(Settings),
            Clear => Some(Privacy),
            _ => None,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Request {
    Enable(Id, bool),
    Pin(Id, bool),
    Uninstall(Id),
    Launch(Id),
    ChooseExtension,
    BlockThirdParty(bool),
    AskDownload(bool),
    SetProvider(&'static str),
    ClearHistory,
    OpenDownload(Id),
    RemoveBookmark(Id),
    Forget(Id),
    NewPrivateWindow,
    NewWindow,
    Fullscreen(Id),
    SiteSettings(Id),
    SetMuted(Id, bool),
    RestoreSession(bool),
    MakeDefault,
    SetLanguage(&'static str),
    SetFontSize(u8),
    HardwareAcceleration(bool),
    Find(Id),
    Print(Id),
    Zoom(Id, i8),
    SiteControls(Id),
}
impl Ui {
    pub fn screen(&self) -> Option<Screen> {
        self.screen
    }
    pub fn set_profile(&mut self, p: Profile) {
        self.pick = None;
        self.profile = p;
        if let Some(Screen::Details(id) | Screen::Remove(id)) = self.screen {
            if !self.profile.extensions.iter().any(|e| e.id == id) {
                self.edit = None;
                self.filter.clear();
                self.trail.clear();
                self.screen = Some(Screen::Extensions);
                self.offset = 0;
            }
        }
    }
    pub fn profile(&self) -> &Profile {
        &self.profile
    }
    pub fn suggestions(&self) -> Vec<(String, Action)> {
        let Some(value) = self.editing() else {
            return vec![];
        };
        if self.screen.is_some() {
            return vec![];
        }
        let q = value.trim().to_lowercase();
        let mut matches = vec![];
        let mut seen = vec![];
        for t in self.tabs.iter().rev().filter(|t| {
            t.id != self.current
                && self.panel_for(t.id).is_none()
                && !t.page.url.is_empty()
                && t.page.url != "about:blank"
        }) {
            if seen.contains(&t.page.url.as_str()) {
                continue;
            }
            if format!("{} {}", t.page.title, t.page.url)
                .to_lowercase()
                .contains(&q)
            {
                seen.push(t.page.url.as_str());
                matches.push((
                    format!(
                        "{}   ·   Switch to tab",
                        if t.page.title.is_empty() {
                            &t.page.url
                        } else {
                            &t.page.title
                        }
                    ),
                    Action::Select(t.id),
                ));
                if matches.len() == 4 {
                    return matches;
                }
            }
        }
        for (saved, r) in self
            .profile
            .bookmarks
            .iter()
            .map(|r| (true, r))
            .chain(self.profile.history.iter().map(|r| (false, r)))
        {
            if seen.contains(&r.detail.as_str()) {
                continue;
            }
            if format!("{} {}", r.name, r.detail)
                .to_lowercase()
                .contains(&q)
            {
                seen.push(r.detail.as_str());
                matches.push((
                    format!("{}   ·   {}", r.name, r.detail),
                    Action::Visit(r.id, saved),
                ));
                if matches.len() == 4 {
                    return matches;
                }
            }
        }
        for (i, (name, url)) in self.shortcuts.iter().enumerate() {
            if seen.contains(&url.as_str()) {
                continue;
            }
            if format!("{name} {url}").to_lowercase().contains(&q) {
                matches.push((format!("{name}   ·   {url}"), Action::Shortcut(i)));
                if matches.len() == 4 {
                    break;
                }
            }
        }
        matches
    }
    /// Logical shortcuts after platform-specific key translation.
    pub fn shortcut(&self, key: &str) -> Option<Action> {
        use Action::*;
        Some(match key {
            "Ctrl+F" if self.screen.is_some_and(Screen::searchable) => Filter,
            "Ctrl+L" | "Alt+D" => Address,
            "Ctrl+T" => New,
            "Ctrl+N" => Ask(Request::NewWindow),
            "F11" => Ask(Request::Fullscreen(self.current)),
            "Ctrl+W" => Close(self.current),
            "Ctrl+Shift+T" => Reopen,
            "Ctrl+Tab" => Cycle(1),
            "Ctrl+Shift+Tab" => Cycle(-1),
            "Ctrl+H" => History,
            "Ctrl+J" => Downloads,
            "Ctrl+Shift+O" => Bookmarks,
            "Ctrl+Shift+B" => BookmarksBar,
            "Ctrl+D" => Bookmark,
            "Alt+Left" => Back,
            "Alt+Right" => Forward,
            "Ctrl+R" | "F5" => Reload,
            "Escape" => Dismiss,
            "Ctrl+F" => Ask(Request::Find(self.current)),
            "Ctrl+P" => Ask(Request::Print(self.current)),
            "Ctrl+Shift+N" => Ask(Request::NewPrivateWindow),
            "Ctrl++" => Ask(Request::Zoom(self.current, 1)),
            "Ctrl+-" => Ask(Request::Zoom(self.current, -1)),
            "Ctrl+0" => Ask(Request::Zoom(self.current, 0)),
            "Ctrl+9" => Select(self.tabs.last()?.id),
            _ => {
                let n = key.strip_prefix("Ctrl+")?.parse::<usize>().ok()?;
                if !(1..=8).contains(&n) {
                    return None;
                }
                Select(self.tabs.get(n - 1)?.id)
            }
        })
    }
}

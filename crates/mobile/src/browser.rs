//! The mobile shell model: the browser state the phone hosts drive.
//!
//! The desktop editions each keep this state in their host (the Servo
//! shell's `Browser`, Lite's `Model`); the phone shells share one
//! implementation here instead. The model owns tabs and their session
//! history, the omnibox edit buffer and its suggestions, the overflow
//! menu and tab-switcher state, bookmarks, and the download records.
//! It renders through `mithu_ui::mobile` (the Chrome-for-Android-shaped
//! frame) and turns hits back into navigation and effects; the host
//! (an Android/iOS web-view shell, or a Rust host for the Servo
//! edition) executes the effects against its web view.
//!
//! Internal pages are the shared generated documents: menu entries
//! open them through [`Effect::OpenInternal`], and the asset bundle
//! from [`crate::install_assets`] carries the HTML for them.

use mithu_text::FontBook;
use mithu_ui::chrome::{DownloadRow, Secure, Suggestion};
use mithu_ui::mobile::{self, MenuAction};
use mithu_ui::{chrome, parse_location};

use super::Edition;

pub const NEW_TAB_URL: &str = "mithu://newtab";

#[derive(Clone, Debug)]
pub struct Tab {
    pub title: String,
    pub url: String,
    pub history: Vec<String>,
    pub history_index: usize,
    pub loading: bool,
    pub private: bool,
}

impl Tab {
    fn new(url: &str, private: bool) -> Tab {
        Tab {
            title: if url == NEW_TAB_URL {
                "New Tab".into()
            } else {
                String::new()
            },
            url: url.to_string(),
            history: vec![url.to_string()],
            history_index: 0,
            loading: false,
            private,
        }
    }

    fn push(&mut self, url: &str) {
        self.history.truncate(self.history_index + 1);
        self.history.push(url.to_string());
        self.history_index += 1;
        self.url = url.to_string();
        self.loading = true;
    }
}

/// Side effects a host executes after [`Browser::apply`]. The model
/// never touches a web view itself.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    /// Load this URL in the active tab's web view.
    Load(String),
    /// Open a shared internal document (`mithu://history`, …). Hosts
    /// serve these from the asset bundle or the page generator.
    OpenInternal(String),
    /// Show the page-info surface for the active tab.
    PageInfo,
    /// Hand this URL to the platform share sheet.
    Share(String),
    /// Offer to pin this page to the home screen.
    AddToHome(String),
    /// Open the in-page find UI.
    FindInPage,
    /// The desktop-site preference changed; the host reloads with the
    /// matching user agent.
    DesktopSite(bool),
}

pub struct Browser {
    pub edition: Edition,
    pub tabs: Vec<Tab>,
    pub active: usize,
    /// The omnibox edit buffer; meaningful while `editing`.
    pub omnibox: String,
    pub editing: bool,
    /// Keyboard-chosen suggestion row while editing.
    pub suggestion: Option<usize>,
    pub menu_open: bool,
    pub switcher_open: bool,
    pub switcher_scroll: f32,
    pub desktop_site: bool,
    /// (title, url) in the order they were added.
    pub bookmarks: Vec<(String, String)>,
    /// (title, url), most recent first: the suggestion source, fed by
    /// the host as pages finish loading.
    pub history: Vec<(String, String)>,
    pub downloads: Vec<DownloadRow>,
}

impl Browser {
    pub fn new(edition: Edition) -> Browser {
        Browser {
            edition,
            tabs: vec![Tab::new(NEW_TAB_URL, false)],
            active: 0,
            omnibox: String::new(),
            editing: false,
            suggestion: None,
            menu_open: false,
            switcher_open: false,
            switcher_scroll: 0.0,
            desktop_site: false,
            bookmarks: Vec::new(),
            history: Vec::new(),
            downloads: Vec::new(),
        }
    }

    pub fn tab(&self) -> &Tab {
        &self.tabs[self.active]
    }

    fn tab_mut(&mut self) -> &mut Tab {
        &mut self.tabs[self.active]
    }

    pub fn new_tab(&mut self, private: bool) -> Vec<Effect> {
        self.tabs.push(Tab::new(NEW_TAB_URL, private));
        self.active = self.tabs.len() - 1;
        self.switcher_open = false;
        self.menu_open = false;
        self.editing = false;
        vec![Effect::Load(NEW_TAB_URL.into())]
    }

    pub fn close_tab(&mut self, index: usize) -> Vec<Effect> {
        if index >= self.tabs.len() {
            return Vec::new();
        }
        self.tabs.remove(index);
        if self.tabs.is_empty() {
            // A browser with no tabs shows a fresh new-tab page, like
            // the reference closing its last tab into a new window.
            self.tabs.push(Tab::new(NEW_TAB_URL, false));
            self.active = 0;
        } else if self.active >= self.tabs.len() {
            self.active = self.tabs.len() - 1;
        } else if index < self.active {
            self.active -= 1;
        }
        self.editing = false;
        vec![Effect::Load(self.tab().url.clone())]
    }

    pub fn select_tab(&mut self, index: usize) -> Vec<Effect> {
        if index >= self.tabs.len() {
            return Vec::new();
        }
        self.active = index;
        self.switcher_open = false;
        self.editing = false;
        vec![Effect::Load(self.tab().url.clone())]
    }

    /// Navigate the active tab to omnibox text (a URL or a search).
    pub fn navigate(&mut self, text: &str) -> Vec<Effect> {
        let url = parse_location(text).to_string();
        self.tab_mut().push(&url);
        self.editing = false;
        self.suggestion = None;
        vec![Effect::Load(url)]
    }

    pub fn back(&mut self) -> Vec<Effect> {
        let tab = self.tab_mut();
        if tab.history_index == 0 {
            return Vec::new();
        }
        tab.history_index -= 1;
        tab.url = tab.history[tab.history_index].clone();
        tab.loading = true;
        vec![Effect::Load(tab.url.clone())]
    }

    pub fn forward(&mut self) -> Vec<Effect> {
        let tab = self.tab_mut();
        if tab.history_index + 1 >= tab.history.len() {
            return Vec::new();
        }
        tab.history_index += 1;
        tab.url = tab.history[tab.history_index].clone();
        tab.loading = true;
        vec![Effect::Load(tab.url.clone())]
    }

    pub fn reload(&mut self) -> Vec<Effect> {
        self.tab_mut().loading = true;
        vec![Effect::Load(self.tab().url.clone())]
    }

    /// The host reports a finished load: title in, spinner off, and
    /// the visit joins the suggestion history (never for private tabs
    /// or internal pages).
    pub fn finish_load(&mut self, title: &str) {
        let (url, private, title) = {
            let tab = self.tab_mut();
            tab.loading = false;
            if !title.is_empty() {
                tab.title = title.to_string();
            }
            (tab.url.clone(), tab.private, tab.title.clone())
        };
        if !private && !url.starts_with("mithu://") && !url.is_empty() {
            self.history.retain(|(_, seen)| seen != &url);
            self.history.insert(0, (title, url));
            self.history.truncate(200);
        }
    }

    pub fn bookmarked(&self) -> bool {
        self.bookmarks.iter().any(|(_, url)| url == &self.tab().url)
    }

    pub fn toggle_bookmark(&mut self) {
        let (title, url) = (self.tab().title.clone(), self.tab().url.clone());
        if self.bookmarked() {
            self.bookmarks.retain(|(_, seen)| seen != &url);
        } else {
            self.bookmarks.push((title, url));
        }
    }

    /// Begin editing: the buffer starts from the current page (empty
    /// on the new-tab page, where the reference starts blank too).
    pub fn focus_omnibox(&mut self) {
        self.editing = true;
        self.suggestion = None;
        self.omnibox = if self.tab().url == NEW_TAB_URL {
            String::new()
        } else {
            self.tab().url.clone()
        };
    }

    /// The dropdown rows for the current edit buffer.
    pub fn suggestions(&self) -> Vec<Suggestion> {
        if !self.editing || self.omnibox.trim().is_empty() {
            return Vec::new();
        }
        let needle = self.omnibox.to_lowercase();
        let mut matches: Vec<Suggestion> = Vec::new();
        for (title, url) in &self.bookmarks {
            if url.to_lowercase().contains(&needle) || title.to_lowercase().contains(&needle) {
                matches.push(Suggestion::bookmark(title.clone(), url.clone()));
            }
        }
        for (title, url) in &self.history {
            if matches.iter().any(|row| &row.url == url) {
                continue;
            }
            if url.to_lowercase().contains(&needle) || title.to_lowercase().contains(&needle) {
                matches.push(Suggestion::history(title.clone(), url.clone()));
            }
        }
        chrome::build_suggestions(&self.omnibox, matches)
    }

    /// Enter in the omnibox: a chosen row wins; otherwise the typed
    /// text itself is submitted (never row 0 by accident).
    pub fn submit(&mut self) -> Vec<Effect> {
        let rows = self.suggestions();
        if let Some(index) = self.suggestion {
            if let Some(row) = rows.get(index) {
                let target = row.url.clone();
                return self.navigate(&target);
            }
        }
        let text = self.omnibox.clone();
        self.navigate(&text)
    }

    /// The frame state for the current model, ready to paint.
    pub fn view<'a>(
        &self,
        fonts: &'a FontBook,
        width: f32,
        height: f32,
        scale: f32,
        dark: bool,
    ) -> mobile::State<'a> {
        let tab = self.tab();
        mobile::State {
            width,
            height,
            tabs: self
                .tabs
                .iter()
                .map(|tab| mobile::TabPaint {
                    title: if tab.title.is_empty() {
                        tab.url.clone()
                    } else {
                        tab.title.clone()
                    },
                    url: tab.url.clone(),
                    favicon: None,
                    private: tab.private,
                })
                .collect(),
            active: self.active,
            omnibox: if self.editing {
                self.omnibox.clone()
            } else {
                tab.url.clone()
            },
            omnibox_focused: self.editing,
            cursor: self.omnibox.chars().count(),
            secure: secure_of(&tab.url),
            bookmarked: self.bookmarked(),
            can_back: tab.history_index > 0,
            can_forward: tab.history_index + 1 < tab.history.len(),
            loading: tab.loading,
            progress: if tab.loading { 0.4 } else { 0.0 },
            suggestions: self.suggestions(),
            suggestion: self.suggestion,
            menu_open: self.menu_open,
            desktop_site: self.desktop_site,
            switcher: self.switcher_open,
            switcher_scroll: self.switcher_scroll,
            pointer: (-1.0, -1.0),
            pressed: false,
            fonts,
            scale,
            dark,
            lite: self.edition == Edition::Lite,
        }
    }

    /// Apply one frame hit: mutate the model, return host effects.
    pub fn apply(&mut self, hit: mobile::Hit) -> Vec<Effect> {
        use mobile::Hit;
        match hit {
            Hit::Omnibox => {
                self.focus_omnibox();
                Vec::new()
            }
            Hit::Unfocus => {
                self.editing = false;
                Vec::new()
            }
            Hit::PageInfo => {
                self.menu_open = false;
                vec![Effect::PageInfo]
            }
            Hit::Reload => self.reload(),
            Hit::TabSwitcher => {
                self.switcher_open = true;
                self.menu_open = false;
                Vec::new()
            }
            Hit::Menu => {
                self.menu_open = !self.menu_open;
                Vec::new()
            }
            Hit::MenuAction(action) => self.apply_menu(action),
            Hit::Suggestion(index) => {
                self.suggestion = Some(index);
                self.submit()
            }
            Hit::SwitcherClose => {
                self.switcher_open = false;
                Vec::new()
            }
            Hit::NewTab => self.new_tab(false),
            Hit::Tab(index) => self.select_tab(index),
            Hit::CloseTab(index) => self.close_tab(index),
            Hit::Content | Hit::None => Vec::new(),
        }
    }

    fn apply_menu(&mut self, action: MenuAction) -> Vec<Effect> {
        self.menu_open = false;
        match action {
            MenuAction::Forward => self.forward(),
            MenuAction::Reload => self.reload(),
            MenuAction::Star => {
                self.toggle_bookmark();
                Vec::new()
            }
            MenuAction::PageInfo => vec![Effect::PageInfo],
            MenuAction::NewTab => self.new_tab(false),
            MenuAction::PrivateTab => self.new_tab(true),
            MenuAction::History => vec![Effect::OpenInternal("mithu://history".into())],
            MenuAction::Downloads => vec![Effect::OpenInternal("mithu://downloads".into())],
            MenuAction::Bookmarks => vec![Effect::OpenInternal("mithu://bookmarks".into())],
            MenuAction::Share => vec![Effect::Share(self.tab().url.clone())],
            MenuAction::Find => vec![Effect::FindInPage],
            MenuAction::AddToHome => vec![Effect::AddToHome(self.tab().url.clone())],
            MenuAction::DesktopSite => {
                self.desktop_site = !self.desktop_site;
                vec![Effect::DesktopSite(self.desktop_site)]
            }
            MenuAction::Settings => vec![Effect::OpenInternal("mithu://settings".into())],
            MenuAction::Help => vec![Effect::OpenInternal("mithu://version".into())],
        }
    }
}

fn secure_of(url: &str) -> Secure {
    if url.starts_with("https://") {
        Secure::Https
    } else if url.starts_with("http://") {
        Secure::Http
    } else {
        Secure::Internal
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn browser() -> Browser {
        Browser::new(Edition::Lite)
    }

    #[test]
    fn navigation_parses_and_records_history() {
        let mut b = browser();
        let effects = b.navigate("example.com");
        assert_eq!(effects, vec![Effect::Load("https://example.com/".into())]);
        assert!(b.tab().loading);
        b.finish_load("Example Domain");
        assert!(!b.tab().loading);
        assert_eq!(b.tab().title, "Example Domain");
        assert_eq!(b.history.len(), 1);
        // A search goes to the configured engine, never a Google host.
        let effects = b.navigate("mithu browser");
        assert!(matches!(&effects[..], [Effect::Load(url)] if url.contains("duckduckgo.com")));
        // Back/forward walk the tab's own history.
        assert_eq!(b.back(), vec![Effect::Load("https://example.com/".into())]);
        let effects = b.forward();
        assert!(matches!(&effects[..], [Effect::Load(url)] if url.contains("duckduckgo.com")));
        // Back stops at the start of the tab's history.
        b.back();
        b.back();
        assert!(b.back().is_empty());
    }

    #[test]
    fn tabs_open_close_and_select() {
        let mut b = browser();
        b.navigate("example.com");
        b.new_tab(false);
        assert_eq!(b.tabs.len(), 2);
        assert_eq!(b.tab().url, NEW_TAB_URL);
        b.select_tab(0);
        assert_eq!(b.tab().url, "https://example.com/");
        // Closing the last tab leaves a fresh new-tab page.
        b.close_tab(0);
        b.close_tab(0);
        assert_eq!(b.tabs.len(), 1);
        assert_eq!(b.tab().url, NEW_TAB_URL);
    }

    #[test]
    fn private_tabs_stay_out_of_history() {
        let mut b = browser();
        b.new_tab(true);
        b.navigate("example.com");
        b.finish_load("Example");
        assert!(b.history.is_empty());
    }

    #[test]
    fn menu_actions_map_to_effects() {
        let mut b = browser();
        b.navigate("example.com");
        b.finish_load("Example");
        assert_eq!(
            b.apply(mobile::Hit::MenuAction(MenuAction::Downloads)),
            vec![Effect::OpenInternal("mithu://downloads".into())]
        );
        assert_eq!(
            b.apply(mobile::Hit::MenuAction(MenuAction::Share)),
            vec![Effect::Share("https://example.com/".into())]
        );
        assert_eq!(
            b.apply(mobile::Hit::MenuAction(MenuAction::DesktopSite)),
            vec![Effect::DesktopSite(true)]
        );
        assert!(b.desktop_site);
        // Star toggles the bookmark without an effect.
        assert!(
            b.apply(mobile::Hit::MenuAction(MenuAction::Star))
                .is_empty()
        );
        assert!(b.bookmarked());
        // The switcher opens and a card tap selects.
        assert!(b.apply(mobile::Hit::TabSwitcher).is_empty());
        assert!(b.switcher_open);
        b.new_tab(false);
        assert!(!b.switcher_open);
        assert_eq!(b.tabs.len(), 2);
    }

    #[test]
    fn suggestions_lead_with_the_search_row() {
        let mut b = browser();
        b.navigate("https://github.com/foisalislambd/mithu");
        b.finish_load("GitHub - mithu");
        b.focus_omnibox();
        b.omnibox = "git".into();
        let rows = b.suggestions();
        assert!(!rows.is_empty());
        // Enter submits the typed text (a search), not the first match.
        let effects = b.submit();
        assert!(matches!(&effects[..], [Effect::Load(url)] if url.contains("duckduckgo.com")));
        // Picking the history row navigates to it.
        b.focus_omnibox();
        b.omnibox = "git".into();
        let rows = b.suggestions();
        let history_at = rows
            .iter()
            .position(|row| row.kind == chrome::SuggestionKind::History)
            .expect("history row");
        let effects = b.apply(mobile::Hit::Suggestion(history_at));
        assert_eq!(
            effects,
            vec![Effect::Load(
                "https://github.com/foisalislambd/mithu".into()
            )]
        );
    }

    #[test]
    fn view_marks_lite_and_secure_state() {
        let fonts = FontBook::bundled();
        let mut b = browser();
        b.navigate("http://neverssl.com/");
        let view = b.view(&fonts, 390.0, 844.0, 1.0, false);
        assert!(view.lite);
        assert!(view.secure == Secure::Http);
        assert_eq!(view.tabs.len(), 1);
        let full = Browser::new(Edition::Servo);
        assert!(!full.view(&fonts, 390.0, 844.0, 1.0, true).lite);
    }
}

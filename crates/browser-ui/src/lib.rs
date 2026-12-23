//! Browser chrome with host-owned navigation, surfaces and storage.
#![forbid(unsafe_code)]
mod keyboard;
pub use keyboard::Focus;
mod profile;
pub use profile::*;
mod view;
pub use view::*;

pub type Id = u64;
#[derive(Clone, Debug, Default)]
pub struct Page {
    pub title: String,
    pub url: String,
    pub loading: bool,
    pub audible: bool,
    pub muted: bool,
    /// Zero indicates the default zoom (100%).
    pub zoom_percent: u16,
    pub can_back: bool,
    pub can_forward: bool,
    pub bookmarked: bool,
}
#[derive(Debug)]
pub struct Tab {
    pub id: Id,
    pub page: Page,
}

/// Host adapter should associate each page with its stable tab ID.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Request(Request),
    Create(Id),
    Close(Id),
    Activate(Id),
    Navigate(Id, String),
    Back(Id),
    Forward(Id),
    Reload(Id),
    Stop(Id),
    Bookmark(Id, bool),
    History,
    Bookmarks,
    Downloads,
    Settings,
}
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum Action {
    SubmitTyped,
    Filter,
    ClearFilter,
    Open(Screen),
    Ask(Request),
    Visit(Id, bool),
    Cycle(i32),
    Reopen,
    BookmarksBar,
    Home,
    Extensions,
    More(usize),
    Less(usize),
    Pick(i32),
    New,
    Close(Id),
    Select(Id),
    Back,
    Forward,
    Reload,
    Address,
    Submit,
    Bookmark,
    History,
    Bookmarks,
    Downloads,
    Settings,
    Tabs,
    Menu,
    Theme,
    Scenery,
    Shortcut(usize),
    Previous,
    Next,
    Dismiss,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Overlay {
    Menu,
    Tabs(usize),
    MenuPage(usize),
}

struct PanelState {
    screen: Screen,
    trail: Vec<Screen>,
    offset: usize,
    filter: String,
}
pub struct Ui {
    panels: std::collections::HashMap<Id, PanelState>,
    tabs: Vec<Tab>,
    current: Id,
    next: Id,
    edit: Option<String>,
    selected: bool,
    cursor: usize,
    overlay: Option<Overlay>,
    profile: Profile,
    screen: Option<Screen>,
    offset: usize,
    filter: String,
    trail: Vec<Screen>,
    closed: Vec<String>,
    pick: Option<usize>,
    pub bookmarks_bar: bool,
    pub dark: bool,
    pub scenery: bool,
    spinner_phase: f32,
    pub shortcuts: Vec<(String, String)>,
}
impl Default for Ui {
    fn default() -> Self {
        Self {
            panels: Default::default(),
            tabs: vec![Tab {
                id: 1,
                page: Page::default(),
            }],
            current: 1,
            next: 2,
            edit: None,
            selected: false,
            cursor: 0,
            overlay: None,
            profile: Profile::default(),
            screen: None,
            offset: 0,
            filter: String::new(),
            trail: vec![],
            closed: vec![],
            pick: None,
            bookmarks_bar: false,
            dark: false,
            scenery: false,
            spinner_phase: 0.,
            shortcuts: [
                ("YouTube", "https://youtube.com"),
                ("GitHub", "https://github.com"),
                ("Gmail", "https://mail.google.com"),
                ("Drive", "https://drive.google.com"),
                ("Spotify", "https://open.spotify.com"),
                ("Figma", "https://figma.com"),
                ("Maps", "https://maps.google.com"),
                ("Wikipedia", "https://wikipedia.org"),
            ]
            .into_iter()
            .map(|(a, b)| (a.into(), b.into()))
            .collect(),
        }
    }
}
impl Ui {
    pub fn tabs(&self) -> &[Tab] {
        &self.tabs
    }
    /// Host sync: replace the tab list with the host's real tabs
    /// (stable host ids, committed pages) and set the active tab.
    /// Screen, overlay and address editing state are preserved, so a
    /// host that owns webviews can publish authoritative tab data
    /// every frame without losing chrome state.
    pub fn sync_tabs(&mut self, tabs: Vec<Tab>, active: Id) {
        if tabs.is_empty() {
            return;
        }
        self.next = tabs.iter().map(|t| t.id).max().unwrap_or(0) + 1;
        self.current = if tabs.iter().any(|t| t.id == active) {
            active
        } else {
            tabs[0].id
        };
        self.tabs = tabs;
    }
    pub fn system_back(&self) -> Action {
        if self.overlay.is_some() || self.edit.is_some() {
            Action::Dismiss
        } else {
            Action::Back
        }
    }
    /// Call from the platform animation clock. One full turn takes 900 ms.
    pub fn animation_tick(&mut self, elapsed_ms: u64) -> bool {
        if !self.tabs.iter().any(|t| t.page.loading) {
            return false;
        }
        self.spinner_phase = (elapsed_ms % 900) as f32 / 900.;
        true
    }
    pub fn active(&self) -> Id {
        self.current
    }
    pub fn page(&self) -> &Page {
        &self
            .tabs
            .iter()
            .find(|t| t.id == self.current)
            .unwrap()
            .page
    }
    /// Returns false for late updates after a tab has closed.
    pub fn update(&mut self, id: Id, page: Page) -> bool {
        self.pick = None;
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) {
            tab.page = page;
            true
        } else {
            false
        }
    }
    pub fn editing(&self) -> Option<&str> {
        self.edit.as_deref()
    }
    /// Native IME adapters may supply the entire committed value.
    pub fn replace(&mut self, s: &str) {
        self.select_all();
        self.insert(s)
    }
    pub fn insert(&mut self, s: &str) {
        self.pick = None;
        if let Some(buf) = &mut self.edit {
            self.offset = 0;
            if self.selected {
                buf.clear();
                self.selected = false;
                self.cursor = 0;
            }
            let filtered: String = s
                .chars()
                .filter(|c| !c.is_control())
                .take(32768usize.saturating_sub(buf.chars().count()))
                .collect();
            buf.insert_str(self.cursor, &filtered);
            self.cursor += filtered.len();
        }
    }
    pub fn backspace(&mut self) {
        self.pick = None;
        if self.selected {
            self.replace("");
            return;
        }
        if let Some(buf) = &mut self.edit {
            self.offset = 0;
            if let Some((i, _)) = buf[..self.cursor].char_indices().next_back() {
                buf.drain(i..self.cursor);
                self.cursor = i
            }
        }
    }
    fn park_panel(&mut self) {
        if let Some(screen) = self.screen.take() {
            let state = PanelState {
                screen,
                trail: std::mem::take(&mut self.trail),
                offset: std::mem::take(&mut self.offset),
                filter: std::mem::take(&mut self.filter),
            };
            self.panels.insert(self.current, state);
        }
    }
    fn restore_panel(&mut self) {
        if let Some(state) = self.panels.remove(&self.current) {
            self.screen = Some(state.screen);
            self.trail = state.trail;
            self.filter = state.filter;
            self.offset = state.offset;
            if let Screen::Details(n) | Screen::Remove(n) = state.screen {
                if !self.profile.extensions.iter().any(|e| e.id == n) {
                    self.screen = Some(Screen::Extensions);
                    self.trail.clear();
                    self.offset = 0;
                }
            }
        }
    }
    fn panel_for(&self, id: Id) -> Option<Screen> {
        if id == self.current {
            self.screen
        } else {
            self.panels.get(&id).map(|p| p.screen)
        }
    }
    /// Dispatch only actions from the latest frame. Each command is delivered once.
    pub fn dispatch(&mut self, a: Action) -> Vec<Command> {
        use Action::*;
        let mut out = vec![];
        let a = if a == SubmitTyped {
            self.pick = None;
            Submit
        } else {
            a
        };
        let id = self.current;
        let from_internal = self.screen.is_some();
        if matches!(a,Select(n)|Close(n) if !self.tabs.iter().any(|t|t.id==n)) {
            return out;
        }
        if a == Reopen && self.closed.is_empty() {
            return out;
        }
        if a == Dismiss && self.overlay.is_some() {
            self.overlay = None;
            return out;
        }
        if a == Submit
            && self.screen.is_none()
            && self.edit.as_ref().is_some_and(|t| t.trim().is_empty())
            && self.pick.is_none()
        {
            self.edit = None;
            self.restore_panel();
            return out;
        }
        if from_internal && matches!(a, New | Select(_) | Cycle(_) | Close(_) | Reopen | Address) {
            self.park_panel();
            self.edit = None;
        }
        if self.screen.is_none() && a == Dismiss && self.panels.contains_key(&id) {
            self.edit = None;
            self.restore_panel();
            return out;
        }
        if self.screen.is_none()
            && matches!(a, Submit | Shortcut(_) | Visit(..) | Home)
            && !matches!(a,Submit if self.pick.is_some())
        {
            self.panels.remove(&id);
        }
        if from_internal && matches!(a, Reload | Forward) {
            return out;
        }
        if from_internal && matches!(a, Menu | Tabs | Previous | Next) {
            self.edit = None;
        }

        if a == Submit && self.edit.is_none() {
            return out;
        }

        if a == Back && self.edit.is_some() && self.screen.is_none() {
            return self.dispatch(Dismiss);
        }
        if a == Address && self.edit.is_some() && self.screen.is_none() {
            self.select_all();
            return out;
        }
        if matches!(
            a,
            Open(_) | Settings | Extensions | Downloads | History | Bookmarks
        ) {
            self.panels.remove(&id);
        }
        if from_internal
            && matches!(a, Settings | Bookmarks | History | Downloads | Extensions)
            && self.screen.is_some_and(|s| {
                matches!(
                    (s, a),
                    (Screen::Settings, Settings)
                        | (Screen::History, History)
                        | (Screen::Bookmarks, Bookmarks)
                        | (Screen::Downloads, Downloads)
                        | (Screen::Extensions, Extensions)
                )
            })
        {
            self.overlay = None;
            return out;
        }
        if self.screen.is_some() {
            if a == Filter {
                if self.edit.is_some() {
                    return out;
                }
                self.edit = Some(self.filter.clone());
                self.cursor = self.filter.len();
                self.selected = true;
                self.offset = 0;
                return out;
            }
            if a == ClearFilter {
                self.edit = None;
                self.filter.clear();
                self.offset = 0;
                return out;
            }
            if self.edit.is_some() {
                if matches!(a, Pick(_)) {
                    return out;
                }
                if a == Dismiss || a == Back {
                    self.edit = None;
                    self.offset = 0;
                    return out;
                }
                self.filter = self.edit.take().unwrap();
                if a == Submit {
                    return out;
                }
            }
        }
        if let Pick(delta) = a {
            let n = self.suggestions().len() as i64;
            let j = (self.pick.map_or(-1, |i| i as i64) + 1 + delta as i64).rem_euclid(n + 1);
            self.pick = if j == 0 { None } else { Some((j - 1) as usize) };
            return out;
        }
        let choice = self.pick.take();
        let a = if a == Submit {
            choice
                .and_then(|i| self.suggestions().get(i).map(|s| s.1))
                .unwrap_or(a)
        } else {
            a
        };
        if matches!(a, Dismiss | Back) && self.screen.is_some() {
            self.overlay = None;
            self.screen = self
                .trail
                .pop()
                .or_else(|| self.screen.and_then(Screen::parent));
            self.filter.clear();
            self.offset = 0;
            return out;
        }
        if !matches!(
            a,
            More(_)
                | Less(_)
                | Ask(_)
                | Theme
                | Scenery
                | BookmarksBar
                | Menu
                | Tabs
                | Previous
                | Next
        ) {
            if matches!(
                a,
                Open(_) | Settings | Extensions | History | Downloads | Bookmarks
            ) {
                if let Some(old) = self.screen {
                    if a == Open(old) {
                        return out;
                    }
                    if self.trail.len() >= 24 {
                        self.trail.remove(0);
                    }
                    self.trail.push(old);
                }
            } else {
                self.trail.clear();
            }
            self.filter.clear();
            self.screen = None;
            self.offset = 0;
        }
        let old = self.overlay.take();
        let edit = self.edit.take();
        self.selected = false;
        match a {
            Open(s) => self.screen = Some(s),
            Extensions => self.screen = Some(Screen::Extensions),
            Ask(req) => {
                if matches!(req, Request::Zoom(..)) {
                    self.overlay = old;
                }
                if matches!(req, Request::SetMuted(..)) {
                    self.overlay = old;
                }
                if matches!(req, Request::ClearHistory) && self.screen != Some(Screen::Clear) {
                    return out;
                }
                if let Request::Uninstall(n) = req {
                    if self.screen != Some(Screen::Remove(n)) {
                        return out;
                    }
                }
                out.push(Command::Request(req));
                if matches!(
                    req,
                    Request::Uninstall(_) | Request::ClearHistory | Request::SetProvider(_)
                ) {
                    self.screen = self
                        .trail
                        .pop()
                        .or_else(|| self.screen.and_then(Screen::parent));
                    self.filter.clear();
                    self.offset = 0;
                }
            }
            More(n) => self.offset = self.offset.saturating_add(n),
            Less(n) => self.offset = self.offset.saturating_sub(n),
            BookmarksBar => self.bookmarks_bar = !self.bookmarks_bar,
            Cycle(step) => {
                let pos = self.tabs.iter().position(|t| t.id == id).unwrap();
                let j = (pos as i64 + step as i64).rem_euclid(self.tabs.len() as i64) as usize;
                return self.dispatch(Select(self.tabs[j].id));
            }
            Reopen => {
                if let Some(url) = self.closed.pop() {
                    out.extend(self.dispatch(New));
                    if !url.is_empty() {
                        out.push(Command::Navigate(self.current, url));
                    }
                }
            }
            Visit(n, saved) => {
                if let Some(r) = (if saved {
                    &self.profile.bookmarks
                } else {
                    &self.profile.history
                })
                .iter()
                .find(|r| r.id == n)
                {
                    out.push(Command::Navigate(id, r.detail.clone()))
                }
            }
            Home => {
                if !self.page().url.is_empty() {
                    out.push(Command::Navigate(id, "about:blank".into()))
                }
            }
            New => {
                let n = self.next;
                self.next += 1;
                self.current = n;
                self.tabs.push(Tab {
                    id: n,
                    page: Page::default(),
                });
                out.extend([Command::Create(n), Command::Activate(n)]);
            }
            Select(n) if self.tabs.iter().any(|t| t.id == n) => {
                self.current = n;
                out.push(Command::Activate(n));
            }
            Close(n) => {
                if let Some(i) = self.tabs.iter().position(|t| t.id == n) {
                    self.closed.push(self.tabs.remove(i).page.url);
                    if self.closed.len() > 20 {
                        self.closed.remove(0);
                    }
                    if self.tabs.is_empty() {
                        out.extend(self.dispatch(New));
                    } else if n == id {
                        self.current = self.tabs[i.min(self.tabs.len() - 1)].id;
                        out.push(Command::Activate(self.current));
                    }
                    out.push(Command::Close(n));
                    if let Some(Overlay::Tabs(i)) = old {
                        self.overlay = Some(Overlay::Tabs(i.min(self.tabs.len() - 1)))
                    }
                }
            }
            Address => {
                self.edit = Some(if from_internal || self.page().url == "about:blank" {
                    String::new()
                } else {
                    self.page().url.clone()
                });
                self.cursor = self.edit.as_ref().unwrap().len();
                self.selected = true;
            }
            Submit => {
                if let Some(s) = edit {
                    if !s.trim().is_empty() {
                        out.push(Command::Navigate(id, s.trim().into()))
                    }
                }
            }
            Shortcut(i) => {
                if let Some((_, url)) = self.shortcuts.get(i) {
                    out.push(Command::Navigate(id, url.clone()))
                }
            }
            Back if self.page().can_back => out.push(Command::Back(id)),
            Forward if self.page().can_forward => out.push(Command::Forward(id)),
            Reload if self.page().loading => out.push(Command::Stop(id)),
            Reload if !self.page().url.is_empty() => out.push(Command::Reload(id)),
            Bookmark if !self.page().url.is_empty() => {
                out.push(Command::Bookmark(id, !self.page().bookmarked))
            }
            Bookmark | Bookmarks => {
                self.screen = Some(Screen::Bookmarks);
                out.push(Command::Bookmarks)
            }
            Settings => {
                self.screen = Some(Screen::Settings);
                out.push(Command::Settings)
            }
            History => {
                self.screen = Some(Screen::History);
                out.push(Command::History)
            }
            Downloads => {
                self.screen = Some(Screen::Downloads);
                out.push(Command::Downloads)
            }
            Scenery => self.scenery = !self.scenery,
            Theme => self.dark = !self.dark,
            Menu => self.overlay = Some(Overlay::Menu),
            Tabs => self.overlay = Some(Overlay::Tabs(0)),
            Previous | Next => {
                if let Some(Overlay::Menu | Overlay::MenuPage(_)) = old {
                    let n = if let Some(Overlay::MenuPage(n)) = old {
                        n
                    } else {
                        0
                    };
                    self.overlay = Some(Overlay::MenuPage(if a == Previous {
                        n.saturating_sub(1)
                    } else {
                        (n + 1).min(24)
                    }))
                } else if let Some(Overlay::Tabs(i)) = old {
                    self.overlay = Some(Overlay::Tabs(if a == Previous {
                        i.saturating_sub(1)
                    } else {
                        (i + 1).min(self.tabs.len() - 1)
                    }))
                }
            }
            _ => {}
        }
        if out.iter().any(|c| matches!(c, Command::Navigate(..))) {
            self.panels.remove(&self.current);
        }
        if let Close(n) = a {
            self.panels.remove(&n);
        }
        if matches!(a, Select(_) | Close(_)) {
            self.restore_panel();
        }
        out
    }
}
pub mod host;
pub mod landscape;

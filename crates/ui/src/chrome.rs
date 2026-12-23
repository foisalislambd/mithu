//! Desktop frame painted as a pixel clone of the Chromium desktop browser
//! frame (the "Chrome Refresh 2023" / GM3 design), without another browser's
//! name or mark.
//!
//! Every metric and color below is lifted from the Chromium sources (BSD-3,
//! see THIRD_PARTY_NOTICES.md) and cited next to its use:
//!
//! - `chrome/browser/ui/layout_constants.cc` (heights, paddings, icon sizes)
//! - `chrome/browser/ui/tabs/tab_style.cc` and
//!   `chrome/browser/ui/views/tabs/common/horizontal_tab_style_views.cc`
//!   (tab width, overlap, corner radii, separators, the tab path itself)
//! - `ui/color/ref_color_mixer.cc`, `ui/color/sys_color_mixer.cc`,
//!   `chrome/browser/ui/color/{material_chrome,tab_strip,omnibox}_color_mixer.cc`
//!   (the GM3 baseline palette and the tokens each surface uses)
//!
//! Shapes are rasterized with tiny-skia (anti-aliased paths, the same
//! rasterizer family Chromium uses) and composited into the 0RGB softbuffer.
//! The Mithu mark only appears where the other browser shows its own product
//! mark: the omnibox chip on internal pages.

use mithu_text::{glyph_top, FontBook, Glyph};
use resvg::tiny_skia::{self as sk, FillRule, Mask, Path, PathBuilder, Transform};

use crate::icons::{self, Kind};
use crate::{BOOKMARK_BAR_H, BTN, CAPTION_W, TAB_H, TOOLBAR_H};

const fn rgb(r: u32, g: u32, b: u32) -> u32 {
    (r << 16) | (g << 8) | b
}

// Layout constants (DIP). Names follow Chromium's LayoutConstant / TabStyle.

/// kTabStripPadding: gap above the tabs.
const TAB_STRIP_PADDING: f32 = 6.0;
/// TabStyle::GetTopCornerRadius.
const TAB_TOP_RADIUS: f32 = 10.0;
/// TabStyle::GetBottomCornerRadius == GetBottomExtensionWidth.
const TAB_EXTENSION: f32 = 12.0;
/// kTabWidth (232) + 2 * bottom extension.
const TAB_STANDARD_W: f32 = 232.0 + 2.0 * TAB_EXTENSION;
/// kSeparatorThickness / kSeparatorHeight / kSeparatorHorizontalMargin.
const SEPARATOR_W: f32 = 2.0;
const SEPARATOR_H: f32 = 16.0;
const SEPARATOR_MARGIN: f32 = 2.0;
/// TabStyle::GetTabOverlap = 2 * extension - (2 * margin + thickness).
const TAB_OVERLAP: f32 = 2.0 * TAB_EXTENSION - (2.0 * SEPARATOR_MARGIN + SEPARATOR_W);
/// kTabHorizontalPadding.
const TAB_H_PADDING: f32 = 8.0;
/// kTabPreTitlePadding / kTabAfterTitlePadding.
const TAB_PRE_TITLE: f32 = 8.0;
const TAB_AFTER_TITLE: f32 = 4.0;
/// gfx::kFaviconSize and kTabCloseButtonSize.
const FAVICON: f32 = 16.0;
const TAB_CLOSE: f32 = 16.0;
/// Height of the hover "squircle": kTabHeight - kTabStripPadding - overlap.
const TAB_HIGHLIGHT_H: f32 = 28.0;
/// Size of the new-tab and tab-search buttons in the strip.
const STRIP_BUTTON: f32 = 28.0;
/// TOOLBAR_INTERIOR_MARGIN (6, 6) and kToolbarIconDefaultMargin.
const TOOLBAR_MARGIN: f32 = 6.0;
const TOOLBAR_GAP: f32 = 2.0;
/// kLocationBarMargin.
const LOCATION_MARGIN: f32 = 9.0;
/// kLocationBarHeight.
const LOCATION_H: f32 = 34.0;
/// kToolbarButtonIconSize (refresh) and kLocationBarIconSize.
const TOOLBAR_ICON: f32 = 20.0;
const LOCATION_ICON: f32 = 16.0;
/// kLocationBarLeadingDecorationEdgePadding and the page-info icon padding.
const LEADING_EDGE: f32 = 5.0;
const PAGE_INFO_BUTTON: f32 = 24.0;
/// kLocationBarTrailingDecorationEdgePadding and the page-action button.
const TRAILING_EDGE: f32 = 12.0;
const PAGE_ACTION_BUTTON: f32 = 24.0;
/// kBookmarkBarButtonHeight, button image/label padding, max button width.
const BOOKMARK_BUTTON_H: f32 = 28.0;
const BOOKMARK_IMAGE_LABEL: f32 = 6.0;
const BOOKMARK_MAX_W: f32 = 150.0;
/// views::MenuConfig corner radius (refresh) and item height.
const MENU_RADIUS: f32 = 8.0;
const MENU_ROW: f32 = 32.0;
const MENU_SEP: f32 = 9.0;
/// Bubble / dialog corner radius (ChromeLayoutProvider, refresh).
const BUBBLE_RADIUS: f32 = 12.0;
/// Font sizes: the platform UI font is 12px; the omnibox is +2.
const UI_FONT: f32 = 12.0;
const OMNIBOX_FONT: f32 = 14.0;
const MENU_FONT: f32 = 13.0;

// Palette: the GM3 baseline tokens, light and dark.

struct Palette {
    /// kColorSysHeader: the frame / tab strip.
    frame: u32,
    /// kColorSysBase: toolbar, active tab, bookmark bar.
    toolbar: u32,
    /// kColorSysOmniboxContainer.
    omnibox: u32,
    /// kColorSysOnSurface: primary text.
    text: u32,
    /// kColorSysOnSurfaceSecondary/Subtle: toolbar icons, inactive titles, dim URL parts.
    text_secondary: u32,
    /// kColorSysStateDisabled over the toolbar.
    disabled: u32,
    /// kColorSysOnHeaderDivider: tab separators.
    tab_divider: u32,
    /// kColorTabBackgroundInactiveHoverFrameActive = 40% active over inactive.
    tab_hover: u32,
    /// kColorSysStateHoverOnSubtle (color, alpha) and the ripple.
    ink: (u32, u8),
    ink_pressed: (u32, u8),
    /// kColorToolbarContentAreaSeparator = kColorSysSurfaceVariant.
    content_separator: u32,
    /// Menus and bubbles.
    popup: u32,
    /// kColorSysDivider: menu separators.
    divider: u32,
    /// kColorSysPrimary.
    primary: u32,
    /// kColorSysInverseSurface / InverseOnSurface: tooltips.
    tooltip: u32,
    tooltip_text: u32,
    /// kColorSysTonalContainer.
    tonal: u32,
}

const LIGHT: Palette = Palette {
    frame: rgb(0xD3, 0xE3, 0xFD),          // ref primary90
    toolbar: rgb(0xFF, 0xFF, 0xFF),        // ref neutral100
    omnibox: rgb(0xED, 0xF2, 0xFA),        // surface4: #6991D6 @ 0x1E over #FFF
    text: rgb(0x1F, 0x1F, 0x1F),           // ref neutral10
    text_secondary: rgb(0x47, 0x47, 0x47), // ref neutral30
    disabled: rgb(0xA6, 0xA6, 0xA6),       // neutral10 @ 0x60 over neutral100
    tab_divider: rgb(0xA8, 0xC7, 0xFA),    // ref primary80
    tab_hover: rgb(0xE5, 0xEE, 0xFE),      // 40% #FFF over #D3E3FD
    ink: (rgb(0x1F, 0x1F, 0x1F), 0x0F),
    ink_pressed: (rgb(0x1F, 0x1F, 0x1F), 0x14),
    content_separator: rgb(0xE1, 0xE3, 0xE1), // ref neutral-variant90
    popup: rgb(0xFF, 0xFF, 0xFF),
    divider: rgb(0xD3, 0xE3, 0xFD),        // ref primary90
    primary: rgb(0x0B, 0x57, 0xD0),        // ref primary40
    tooltip: rgb(0x30, 0x30, 0x30),        // ref neutral20
    tooltip_text: rgb(0xF2, 0xF2, 0xF2),   // ref neutral95
    tonal: rgb(0xD3, 0xE3, 0xFD),
};

const DARK: Palette = Palette {
    frame: rgb(0x1F, 0x20, 0x20),          // ref neutral12
    toolbar: rgb(0x3C, 0x3C, 0x3C),        // ref neutral25
    omnibox: rgb(0x28, 0x28, 0x28),        // ref neutral15
    text: rgb(0xE3, 0xE3, 0xE3),           // ref neutral90
    text_secondary: rgb(0xC7, 0xC7, 0xC7), // ref neutral80
    disabled: rgb(0x8B, 0x8B, 0x8B),       // neutral90 @ 0x60 over neutral25
    tab_divider: rgb(0x3C, 0x3C, 0x3C),    // ref neutral25
    tab_hover: rgb(0x2B, 0x2C, 0x2C),      // 40% #3C3C3C over #1F2020
    ink: (rgb(0xFD, 0xFC, 0xFB), 0x1A),
    ink_pressed: (rgb(0xFD, 0xFC, 0xFB), 0x29),
    content_separator: rgb(0x44, 0x47, 0x46), // ref neutral-variant30
    popup: rgb(0x28, 0x28, 0x28),
    divider: rgb(0x5E, 0x5E, 0x5E),        // ref neutral40
    primary: rgb(0xA8, 0xC7, 0xFA),        // ref primary80
    tooltip: rgb(0xE3, 0xE3, 0xE3),        // ref neutral90
    tooltip_text: rgb(0x1F, 0x1F, 0x1F),   // ref neutral10
    tonal: rgb(0x00, 0x4A, 0x77),          // ref secondary30
};

/// Windows-style caption close hover.
const CAPTION_CLOSE_HOVER: u32 = rgb(0xC4, 0x2B, 0x1C);

/// Tab group colors (GM3 tab-group tokens, frame active, light).
const GROUP_COLOR: [u32; 8] = [
    rgb(0x0B, 0x57, 0xD0),
    rgb(0xB3, 0x26, 0x1E),
    rgb(0xA1, 0x6C, 0x00),
    rgb(0x14, 0x6C, 0x2E),
    rgb(0xB0, 0x1B, 0x7A),
    rgb(0x84, 0x30, 0xD4),
    rgb(0x00, 0x7B, 0x83),
    rgb(0xB0, 0x52, 0x00),
];

thread_local! {
    static PAINT_SCALE: std::cell::Cell<f32> = const { std::cell::Cell::new(1.0) };
    static PAINT_DARK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn begin_paint(state: &State<'_>) {
    PAINT_SCALE.set(unit(state.scale));
    PAINT_DARK.set(state.dark);
}

fn paint_scale() -> f32 {
    PAINT_SCALE.get()
}

fn dip(logical: f32) -> f32 {
    snap(logical, paint_scale())
}

fn pal() -> &'static Palette {
    if PAINT_DARK.get() { &DARK } else { &LIGHT }
}

#[derive(Clone, Copy)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    fn contains(self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }

    fn right(self) -> f32 {
        self.x + self.w
    }

    fn bottom(self) -> f32 {
        self.y + self.h
    }

    fn center(self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Secure {
    Https,
    Http,
    Internal,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Popup {
    App,
    Context,
}

pub struct TabPaint {
    pub title: String,
    /// The tab's current URL (the tab-search filter matches on it).
    pub url: String,
    pub favicon: Option<(u32, u32, Vec<u8>)>,
    /// 0 is ungrouped. 1–8 are the tab-group colors.
    pub group: u8,
    pub group_name: String,
    /// Hidden member of a collapsed group. The first tab of the group stays visible.
    pub collapsed: bool,
    /// Pinned tabs render compact (favicon only) in the strip's pinned
    /// region, have no close button, and drag only within that region.
    /// Hosts keep pinned tabs as a prefix of the tab order.
    pub pinned: bool,
}

pub struct State<'a> {
    pub width: f32,
    pub height: f32,
    pub tabs: Vec<TabPaint>,
    pub active: usize,
    pub omnibox: String,
    pub omnibox_focused: bool,
    pub cursor: usize,
    pub secure: Secure,
    pub bookmarked: bool,
    pub bookmarks: Vec<(String, String)>,
    pub bookmarks_open: bool,
    pub can_back: bool,
    pub can_forward: bool,
    pub loading: bool,
    pub progress: f32,
    pub link_status: String,
    pub pointer: (f32, f32),
    pub pressed: bool,
    pub menu: Option<Popup>,
    pub menu_labels: Vec<String>,
    pub submenu_at: Option<usize>,
    pub submenu_labels: Vec<String>,
    pub tab_search: bool,
    /// Tab-search filter text and the selection (an index into the
    /// filtered list from [`tab_search_matches`]), owned by the host.
    pub tab_search_query: String,
    pub tab_search_sel: Option<usize>,
    /// Scroll offset (DIP) of the unpinned tab region when the strip
    /// overflows; the layout quantizes and clamps it (see
    /// [`max_tab_scroll`]). Owned by the host, like `tab_drag`.
    pub tab_scroll: f32,
    /// The host window is maximized: the middle caption button draws
    /// the Restore glyph instead of Maximize.
    pub maximized: bool,
    pub extensions: bool,
    pub profile: bool,
    /// Downloads in record order (oldest first), as stored. The toolbar
    /// downloads button shows when this is non-empty; the bubble lists
    /// the newest few.
    pub downloads: Vec<DownloadRow>,
    /// The downloads bubble is showing.
    pub downloads_open: bool,
    /// The bookmark editor bubble is open on this page.
    pub bookmark_editor: Option<BookmarkEditor>,
    /// The transient zoom bubble is showing, with this zoom factor
    /// (1.0 = 100%). The host owns the dismissal deadline and simply
    /// stops setting this when it passes.
    pub zoom_bubble: Option<f32>,
    /// The Delete-browsing-data dialog is open, with its selections.
    pub clear_data: Option<ClearData>,
    /// Entrance progress of the popup that most recently opened,
    /// 0..=1 as computed by [`popup_progress`]; 1.0 is the resting
    /// state. The host owns the clock (see [`popup_animating`]); paint
    /// slides popup cards up by the remaining fraction and hit testing
    /// ignores this field entirely, always using resting geometry.
    pub popup_progress: f32,
    /// Page-info popup (opened from the omnibox security chip) is showing.
    pub page_info: bool,
    /// In-progress tab drag, mirrored from the host so the strip can paint
    /// the dragged tab under the pointer.
    pub tab_drag: Option<TabDrag>,
    pub suggestions: Vec<Suggestion>,
    /// Explicitly chosen suggestion row (arrow keys or a hover does not
    /// count — only the keyboard selection is stored here). `None` means
    /// the pending action is the typed input itself, which is Chromium's
    /// default: Enter then submits what the user typed, never row 0.
    pub suggestion: Option<usize>,
    /// Inline-autocomplete suffix for the typed omnibox text, painted as
    /// selected text after it. Empty when there is no completion.
    pub completion: String,
    pub find_open: bool,
    /// The find field holds keyboard focus (the host routes keys to
    /// it): the find bar paints its caret. Only real keyboard focus
    /// sets this — pointer interaction with the bar's buttons does not.
    pub find_focused: bool,
    pub find_query: String,
    /// Latest find result as (current match, total matches), 1-based current.
    /// (0, 0) until the host reports a result via `set_find_count`.
    pub find_count: (u32, u32),
    pub fonts: &'a FontBook,
    /// Device pixels per logical pixel. 1.0, 1.25, 1.5, and 2.0 are the ones we snap.
    pub scale: f32,
    pub dark: bool,
    pub show_home: bool,
    pub group_editor: bool,
    pub permission_prompt: &'a str,
}

impl State<'_> {
    /// Record the latest find result: `current` is the 1-based index of the
    /// active match and `total` the number of matches in the page. Pass
    /// (0, 0) when a search found nothing or has not run yet; the find bar
    /// paints that as "0/0".
    pub fn set_find_count(&mut self, current: u32, total: u32) {
        self.find_count = if total == 0 { (0, 0) } else { (current, total) };
    }
}

/// What a suggestion row offers when it is chosen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SuggestionKind {
    History,
    Bookmark,
    /// Search the typed text with the configured engine. The row's `url`
    /// holds the query text itself; submitting it runs the text through
    /// the same location parser as typed input, which performs the search.
    Search,
}

/// One omnibox suggestion row. `title` is the page title when the host
/// knows one; a host that only has the URL leaves it empty and the row
/// paints as a single line. Titles are never invented here.
#[derive(Clone, PartialEq, Debug)]
pub struct Suggestion {
    pub title: String,
    pub url: String,
    pub kind: SuggestionKind,
}

impl Suggestion {
    pub fn history(title: String, url: String) -> Suggestion {
        Suggestion {
            title,
            url,
            kind: SuggestionKind::History,
        }
    }

    pub fn bookmark(title: String, url: String) -> Suggestion {
        Suggestion {
            title,
            url,
            kind: SuggestionKind::Bookmark,
        }
    }

    /// The "search for this text" row for a query that is not URL-like.
    pub fn search(query: &str) -> Suggestion {
        Suggestion {
            title: String::new(),
            url: query.to_string(),
            kind: SuggestionKind::Search,
        }
    }

    /// The row's main line: the title when there is one, else the URL
    /// (for a search row, the query text).
    pub fn primary(&self) -> &str {
        if self.title.is_empty() {
            &self.url
        } else {
            &self.title
        }
    }

    /// The row's dimmed second line, when the row has one: the URL under
    /// a title, or the engine the search row will use.
    pub fn secondary(&self) -> Option<String> {
        match self.kind {
            SuggestionKind::Search => Some(format!("Search {}", crate::search_engine_label())),
            _ if !self.title.is_empty() => Some(self.url.clone()),
            _ => None,
        }
    }

    /// Whether the row paints two lines. This is the single input to the
    /// row geometry, so paint and hit-testing always agree.
    fn two_line(&self) -> bool {
        self.kind == SuggestionKind::Search || !self.title.is_empty()
    }
}

/// Maximum rows in the omnibox dropdown, the cap both hosts have always
/// applied to their match lists.
pub const MAX_SUGGESTIONS: usize = 6;

/// Assemble the dropdown rows for `typed` from the host's matches. The
/// matches keep the order the host produced (bookmarks first, then
/// history most-recent-first). When the typed text is not URL-like, a
/// search row leads the list — it states what Enter will do with the
/// input — and the whole list is capped at [`MAX_SUGGESTIONS`].
pub fn build_suggestions(typed: &str, matches: Vec<Suggestion>) -> Vec<Suggestion> {
    let mut rows = Vec::with_capacity(matches.len() + 1);
    let query = typed.trim();
    if !query.is_empty() && !crate::is_url_like(query) {
        rows.push(Suggestion::search(query));
    }
    rows.extend(matches);
    rows.truncate(MAX_SUGGESTIONS);
    rows
}

/// The inline-autocomplete suffix for `typed`: the remainder of the
/// first history or bookmark row whose URL — or its host-and-path part
/// with the scheme stripped — extends the typed text. The match is a
/// case-insensitive prefix, as in Chromium. `None` when no row extends
/// the input (or the input is a search query, which never completes).
pub fn completion_suffix(typed: &str, rows: &[Suggestion]) -> Option<String> {
    if typed.is_empty() || typed.contains(' ') {
        return None;
    }
    for row in rows {
        if row.kind == SuggestionKind::Search {
            continue;
        }
        for candidate in [row.url.as_str(), strip_scheme(&row.url)] {
            if let Some(suffix) = extension_of(typed, candidate) {
                return Some(suffix);
            }
        }
    }
    None
}

fn strip_scheme(url: &str) -> &str {
    url.strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(url)
}

/// `candidate`'s remainder when it starts with `typed` (ASCII
/// case-insensitive) and is longer; `None` otherwise.
fn extension_of(typed: &str, candidate: &str) -> Option<String> {
    let mut rest = candidate.chars();
    for want in typed.chars() {
        match rest.next() {
            Some(got) if got.eq_ignore_ascii_case(&want) => {}
            _ => return None,
        }
    }
    let suffix: String = rest.collect();
    if suffix.is_empty() {
        None
    } else {
        Some(suffix)
    }
}

/// Advance the explicit suggestion selection the way Chromium's arrow
/// keys do: the typed input (reported as `None`) sits above row 0, Down
/// steps typed → row 0 → … → last row → typed, and Up runs the same
/// cycle backwards. With no rows there is never a selection.
pub fn cycle_selection(selection: Option<usize>, count: usize, delta: i32) -> Option<usize> {
    if count == 0 {
        return None;
    }
    let positions = count as i32 + 1;
    let current = selection.map(|index| index as i32 + 1).unwrap_or(0);
    let next = (current + delta).rem_euclid(positions);
    if next == 0 {
        None
    } else {
        Some((next - 1) as usize)
    }
}

/// The text Enter submits. An explicit selection wins and submits its
/// row (a search row submits the query text, which the location parser
/// turns into a search). With no selection the typed input is submitted
/// as-is — never the first row — with any inline completion accepted.
pub fn submit_text(
    typed: &str,
    rows: &[Suggestion],
    selection: Option<usize>,
    completion: Option<&str>,
) -> String {
    if let Some(index) = selection {
        if let Some(row) = rows.get(index) {
            return row.url.clone();
        }
    }
    match completion {
        Some(suffix) if !suffix.is_empty() => format!("{typed}{suffix}"),
        _ => typed.to_string(),
    }
}
/// One download as the frame paints it: a snapshot of the stored
/// record (`crate::pages::Download`) with the display name resolved.
/// `state` is the record's own word: "progressing", "done", "canceled",
/// or "error".
#[derive(Clone, PartialEq, Debug)]
pub struct DownloadRow {
    pub name: String,
    pub url: String,
    pub state: String,
    pub received: u64,
    pub total: Option<u64>,
}

impl From<&crate::pages::Download> for DownloadRow {
    fn from(item: &crate::pages::Download) -> Self {
        let name = std::path::Path::new(&item.path)
            .file_name()
            .and_then(|name| name.to_str())
            .filter(|name| !name.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| {
                // No file yet (or no name in the path): the URL's leaf.
                let leaf = item.url.rsplit('/').next().unwrap_or(&item.url);
                if leaf.is_empty() { item.url.clone() } else { leaf.to_string() }
            });
        Self {
            name,
            url: item.url.clone(),
            state: item.state.clone(),
            received: item.received,
            total: item.total,
        }
    }
}

impl DownloadRow {
    pub fn progressing(&self) -> bool {
        self.state == "progressing"
    }

    /// Fill fraction for the progress bar: `Some` when the total is
    /// known, `None` for the indeterminate bar (total unknown).
    pub fn progress(&self) -> Option<f32> {
        match self.total {
            Some(total) if total > 0 => {
                Some((self.received as f32 / total as f32).clamp(0.0, 1.0))
            }
            _ => None,
        }
    }

    /// The line under the file name: byte counts while downloading,
    /// the size when done, the state word otherwise.
    pub fn status_text(&self) -> String {
        match self.state.as_str() {
            "progressing" => match self.total {
                Some(total) => format!(
                    "{} of {}",
                    crate::pages::format_bytes(self.received),
                    crate::pages::format_bytes(total)
                ),
                None if self.received > 0 => {
                    format!("{} downloaded", crate::pages::format_bytes(self.received))
                }
                None => "Downloading".into(),
            },
            "done" => match self.total.or(Some(self.received)).filter(|size| *size > 0) {
                Some(size) => crate::pages::format_bytes(size),
                None => "Done".into(),
            },
            "canceled" => "Canceled".into(),
            "error" => "Download failed".into(),
            other => other.to_string(),
        }
    }
}

/// The action buttons a downloads-bubble row offers, in paint order.
/// Which set applies is a function of the row's state alone, so the
/// painter and the hit test cannot disagree.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DownloadAction {
    Open,
    Cancel,
    Retry,
    Remove,
}

impl DownloadAction {
    pub fn label(self) -> &'static str {
        match self {
            DownloadAction::Open => "Open",
            DownloadAction::Cancel => "Cancel",
            DownloadAction::Retry => "Retry",
            DownloadAction::Remove => "Remove",
        }
    }

    fn hit(self, index: usize) -> Hit {
        match self {
            DownloadAction::Open => Hit::DownloadOpen(index),
            DownloadAction::Cancel => Hit::DownloadCancel(index),
            DownloadAction::Retry => Hit::DownloadRetry(index),
            DownloadAction::Remove => Hit::DownloadRemove(index),
        }
    }
}

pub fn download_actions(row: &DownloadRow) -> &'static [DownloadAction] {
    match row.state.as_str() {
        "progressing" => &[DownloadAction::Cancel],
        "done" => &[DownloadAction::Open, DownloadAction::Remove],
        "canceled" | "error" => &[DownloadAction::Retry, DownloadAction::Remove],
        _ => &[DownloadAction::Remove],
    }
}

/// The bookmark editor bubble's model: the name field's text and caret.
/// The host owns it while the bubble is open and routes editing keys
/// to it; `Done` applies `name`, `Remove` deletes the bookmark.
#[derive(Clone, PartialEq, Debug)]
pub struct BookmarkEditor {
    pub url: String,
    pub name: String,
    pub folder: String,
    /// Caret position in `name`, in chars.
    pub cursor: usize,
    /// True when the star press just added this bookmark (the bubble
    /// title reads "Bookmark added"); false when editing an existing
    /// bookmark ("Edit bookmark").
    pub fresh: bool,
}

impl BookmarkEditor {
    pub fn new(url: &str, title: &str, folder: &str, fresh: bool) -> Self {
        Self {
            url: url.to_string(),
            name: title.to_string(),
            folder: if folder.is_empty() { "Bookmarks bar".into() } else { folder.to_string() },
            cursor: title.chars().count(),
            fresh,
        }
    }

    pub fn title(&self) -> &'static str {
        if self.fresh { "Bookmark added" } else { "Edit bookmark" }
    }

    pub fn insert(&mut self, ch: char) {
        if ch.is_control() {
            return;
        }
        let byte = self.name.char_indices().nth(self.cursor).map(|(byte, _)| byte).unwrap_or(self.name.len());
        self.name.insert(byte, ch);
        self.cursor += 1;
    }

    pub fn backspace(&mut self) {
        if self.cursor == 0 {
            return;
        }
        self.cursor -= 1;
        let byte = self.name.char_indices().nth(self.cursor).map(|(byte, _)| byte).unwrap_or(self.name.len());
        self.name.remove(byte);
    }

    pub fn move_cursor(&mut self, delta: i32) {
        let len = self.name.chars().count() as i32;
        self.cursor = (self.cursor as i32 + delta).clamp(0, len) as usize;
    }

    /// The title `Done` stores: the edited name, or the URL when the
    /// field was cleared (a bookmark row needs a label).
    pub fn applied_title(&self) -> String {
        let name = self.name.trim();
        if name.is_empty() { self.url.clone() } else { name.to_string() }
    }
}

/// Time ranges in the Delete-browsing-data dialog, in display order.
/// The keys are the `range` values of the `clear-data` command.
pub const CLEAR_RANGES: [(&str, &str); 5] = [
    ("Last hour", "hour"),
    ("Last 24 hours", "day"),
    ("Last 7 days", "week"),
    ("Last 4 weeks", "month"),
    ("All time", "all"),
];

/// Data types in the dialog, in display order: label, command `types`
/// key, and the line under the label.
pub const CLEAR_TYPES: [(&str, &str, &str); 3] = [
    ("Browsing history", "history", "Pages Mithu stored on this computer"),
    ("Download history", "downloads", "Removes the list. The files stay."),
    ("Site settings", "site", "Permission choices and per-site exceptions"),
];

/// The Delete-browsing-data dialog's selections. The defaults match
/// Chromium's: the shortest range, everything selected.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ClearData {
    /// Index into [`CLEAR_RANGES`].
    pub range: usize,
    pub history: bool,
    pub downloads: bool,
    pub site_data: bool,
}

impl Default for ClearData {
    fn default() -> Self {
        Self::new()
    }
}

impl ClearData {
    pub fn new() -> Self {
        Self { range: 0, history: true, downloads: true, site_data: true }
    }

    pub fn selected(&self, index: usize) -> bool {
        match index {
            0 => self.history,
            1 => self.downloads,
            _ => self.site_data,
        }
    }

    pub fn toggle(&mut self, index: usize) {
        match index {
            0 => self.history = !self.history,
            1 => self.downloads = !self.downloads,
            _ => self.site_data = !self.site_data,
        }
    }

    pub fn any_selected(&self) -> bool {
        self.history || self.downloads || self.site_data
    }

    /// The `mithu://do` command that performs the clearing, in the
    /// command layer both hosts already route prefs changes through.
    pub fn spec(&self) -> String {
        let mut types = Vec::new();
        if self.history {
            types.push(CLEAR_TYPES[0].1);
        }
        if self.downloads {
            types.push(CLEAR_TYPES[1].1);
        }
        if self.site_data {
            types.push(CLEAR_TYPES[2].1);
        }
        format!(
            "mithu://do?op=clear-data&range={}&types={}&back=mithu://settings/privacy",
            CLEAR_RANGES[self.range.min(CLEAR_RANGES.len() - 1)].1,
            types.join(",")
        )
    }
}

/// The zoom bubble's percentage label for a zoom factor.
pub fn zoom_percent(factor: f32) -> String {
    format!("{}%", (factor * 100.0).round() as u32)
}

/// Pointer travel (DIP) before a pressed tab becomes a drag.
const TAB_DRAG_THRESHOLD: f32 = 8.0;

/// State of a tab drag, owned by the host and mirrored into `State` for
/// painting. All coordinates are device pixels, like the rest of the frame.
/// The host presses a tab (`TabDrag::new`), feeds moves (`move_to`), paints
/// with the drag in `State::tab_drag`, and on release calls `finish` to learn
/// the reorder to apply, if any.
#[derive(Clone, Copy)]
pub struct TabDrag {
    /// Index of the dragged tab in the current order.
    pub tab: usize,
    /// Pointer x at the press.
    start_x: f32,
    /// Current pointer x.
    pub x: f32,
    /// Pointer x minus the tab view's left edge at the press.
    grab_dx: f32,
    /// Device-pixel distance the pointer must travel before the drag starts.
    threshold: f32,
    /// True once the threshold has been crossed.
    pub active: bool,
}

impl TabDrag {
    /// Begin a potential drag of `tab`, pressed at `pointer_x` with the tab
    /// view's left edge at `tab_view_x` (both device pixels).
    pub fn new(tab: usize, pointer_x: f32, tab_view_x: f32, scale: f32) -> TabDrag {
        TabDrag {
            tab,
            start_x: pointer_x,
            x: pointer_x,
            grab_dx: pointer_x - tab_view_x,
            threshold: snap(TAB_DRAG_THRESHOLD, scale),
            active: false,
        }
    }

    /// Begin a potential drag from a press on `tab` at `pointer_x`, taking
    /// the grab offset from the strip's current layout. `None` when the tab
    /// has no visible geometry (a collapsed group member, or out of range).
    pub fn begin(state: &State<'_>, tab: usize, pointer_x: f32) -> Option<TabDrag> {
        let tabs = tab_layout(state.width, &state.tabs, state.scale, state.tab_scroll).tabs;
        let geom = tabs.get(tab)?;
        if geom.view.w <= 0.0 {
            return None;
        }
        Some(TabDrag::new(tab, pointer_x, geom.view.x, state.scale))
    }

    /// Feed a pointer move. Returns true while the drag is active (the
    /// threshold has been crossed at least once).
    pub fn move_to(&mut self, x: f32) -> bool {
        self.x = x;
        if !self.active && (x - self.start_x).abs() >= self.threshold {
            self.active = true;
        }
        self.active
    }

    /// Left edge of the dragged tab if it followed the pointer freely.
    pub fn view_x(&self) -> f32 {
        self.x - self.grab_dx
    }

    /// The index the dragged tab would occupy if dropped now, expressed as
    /// its index in the final order: the host applies it as
    /// `let tab = tabs.remove(from); tabs.insert(to, tab)`.
    pub fn target_index(&self, state: &State<'_>) -> usize {
        let tabs = tab_layout(state.width, &state.tabs, state.scale, state.tab_scroll).tabs;
        let Some(geom) = tabs.get(self.tab) else { return self.tab };
        if geom.view.w <= 0.0 {
            return self.tab;
        }
        let Some((region, others)) = drag_region(state, &tabs, self.tab) else { return self.tab };
        if others.is_empty() {
            return self.tab;
        }
        let rank = drag_rank(self, &tabs, &region, &others);
        if rank < others.len() {
            let anchor = others[rank];
            // Insert immediately before `anchor` in the post-removal order.
            if anchor > self.tab { anchor - 1 } else { anchor }
        } else {
            // Drop after the last remaining tab.
            let anchor = others[others.len() - 1];
            if anchor > self.tab { anchor } else { anchor + 1 }
        }
    }

    /// End the drag: `Some((from, to))` when the drop reorders the strip,
    /// `None` when the drag never started or the tab lands back on its own
    /// slot. Indices follow `target_index`'s remove/insert convention.
    pub fn finish(&self, state: &State<'_>) -> Option<(usize, usize)> {
        if !self.active {
            return None;
        }
        let to = self.target_index(state);
        if to == self.tab { None } else { Some((self.tab, to)) }
    }
}

/// The dragged tab's drag region: the visible tabs sharing its
/// pinned state, in spatial order, split as (region, others). A drag
/// never crosses the pinned/unpinned boundary — Chromium keeps the
/// two regions separate, and dropping across it changes nothing (the
/// pinned state itself never changes by dragging).
fn drag_region(state: &State<'_>, tabs: &[TabGeom], dragged: usize) -> Option<(Vec<usize>, Vec<usize>)> {
    let pinned = state.tabs.get(dragged)?.pinned;
    let region: Vec<usize> = (0..tabs.len())
        .filter(|&index| {
            tabs[index].view.w > 0.0 && state.tabs.get(index).is_some_and(|tab| tab.pinned == pinned)
        })
        .collect();
    if !region.contains(&dragged) {
        return None;
    }
    let others: Vec<usize> = region.iter().copied().filter(|&index| index != dragged).collect();
    Some((region, others))
}

/// Left edges of the region's slots with the dragged tab lifted out:
/// consecutive from the region's first slot, each slot advancing by
/// its own tab's step (pinned and unpinned widths differ, so the
/// steps are per-tab, not uniform).
fn closed_positions(tabs: &[TabGeom], region: &[usize], others: &[usize]) -> Vec<f32> {
    let origin = tabs[region[0]].view.x;
    let mut out = Vec::with_capacity(others.len());
    let mut x = origin;
    for &index in others {
        out.push(x);
        x += tabs[index].step;
    }
    out
}

/// How many of the remaining tabs the dragged tab has passed: with
/// the dragged tab lifted out, the others occupy consecutive
/// "closed rank" slots from the region's first slot; the rank counts
/// their centers that lie left of the dragged tab's center.
fn drag_rank(drag: &TabDrag, tabs: &[TabGeom], region: &[usize], others: &[usize]) -> usize {
    let geom = &tabs[drag.tab];
    let closed = closed_positions(tabs, region, others);
    let center = drag_view_x(drag, tabs, region) + geom.view.w / 2.0;
    let mut rank = 0;
    for (slot, &index) in others.iter().enumerate() {
        if closed[slot] + tabs[index].view.w / 2.0 < center {
            rank += 1;
        } else {
            break;
        }
    }
    rank
}

/// The dragged tab's left edge, clamped so the tab stays inside its
/// own region's slot range (the pinned/unpinned wall).
fn drag_view_x(drag: &TabDrag, tabs: &[TabGeom], region: &[usize]) -> f32 {
    let Some(&first) = region.first() else { return drag.view_x() };
    let Some(&last) = region.last() else { return drag.view_x() };
    let lo = tabs[first].view.x;
    let hi = tabs[last].view.x + tabs[last].view.w - tabs[drag.tab].view.w;
    drag.view_x().clamp(lo, hi.max(lo))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hit {
    Drag,
    Minimize,
    Maximize,
    Close,
    Tab(usize),
    CloseTab(usize),
    NewTab,
    TabSearch,
    /// Scroll the overflowing tab strip by whole tab steps (-1/+1).
    TabScroll(i8),
    Back,
    Forward,
    Reload,
    Home,
    Omnibox,
    /// The omnibox security chip: toggles the page-info popup.
    PageInfo,
    Star,
    /// The toolbar downloads button: toggles the downloads bubble.
    Downloads,
    /// Downloads bubble row actions. The index is into `State::downloads`
    /// (record order), not the bubble's display order.
    DownloadOpen(usize),
    DownloadCancel(usize),
    DownloadRetry(usize),
    DownloadRemove(usize),
    /// The downloads bubble's footer: open the full downloads page.
    DownloadsAll,
    /// Bookmark editor bubble buttons.
    BookmarkRemove,
    BookmarkDone,
    /// Delete-browsing-data dialog controls.
    ClearRange(usize),
    ClearToggle(usize),
    ClearCancel,
    ClearConfirm,
    Extensions,
    Profile,
    Menu,
    Bookmark(usize),
    MenuItem(usize),
    SubmenuItem(usize),
    Zoom(i8),
    Suggestion(usize),
    /// Find bar buttons: the same actions as Shift+Enter, Enter, and Esc
    /// while the find bar has focus.
    FindPrevious,
    FindNext,
    FindClose,
    Panel,
    Content,
    GroupBar(usize),
    GroupCollapse,
    Ungroup,
    CloseGroup,
    GroupColor(u8),
    AllowPermission,
    BlockPermission,
    None,
}

struct TabGeom {
    /// The tab view bounds, including both bottom extensions.
    view: Rect,
    /// Hit-test region: the tab body widened into half of each separator gap.
    rect: Rect,
    close: Rect,
    favicon: Rect,
    title_left: f32,
    title_right: f32,
    /// Device-pixel distance to the next visible tab's left edge (its
    /// width minus the overlap). Drag slot math walks these per-tab
    /// steps because pinned and unpinned tabs differ in width.
    step: f32,
}

/// Everything the strip layout computes: tab geometry plus the strip
/// buttons and, when the unpinned region overflows, the scroll state.
struct StripGeom {
    tabs: Vec<TabGeom>,
    plus: Rect,
    search: Rect,
    /// [left, right] scroll buttons; zero rects unless overflowing.
    scroll_btns: [Rect; 2],
    /// Largest useful scroll offset (DIP); 0 unless overflowing.
    max_scroll: f32,
    /// The scroll offset (DIP) actually applied: the requested value
    /// clamped to `max_scroll` and quantized to whole tab steps.
    applied_scroll: f32,
    /// Viewport in DIP view coordinates the unpinned tabs scroll
    /// within; meaningful only when `max_scroll > 0`.
    view_left: f32,
    view_right: f32,
}

struct Tools {
    back: Rect,
    forward: Rect,
    reload: Rect,
    home: Rect,
    address: Rect,
    star: Rect,
    /// Zero-width when the profile has no downloads to show.
    downloads: Rect,
    extensions: Rect,
    profile: Rect,
    menu: Rect,
}

// Paint

/// How long a popup's entrance slide runs. Chromium's menu/bubble
/// entrance is a ~150 ms fade-and-rise; the slide here is the frame's
/// share of it (the painted frame has no per-surface alpha pass).
pub const POPUP_SLIDE_MS: u64 = 150;

/// Eased progress (0..=1) of a popup entrance that began at `started`,
/// sampled at `now`: an ease-out cubic over [`POPUP_SLIDE_MS`]. No
/// start, or a start that has run its course, is the resting 1.0.
pub fn popup_progress(started: Option<std::time::Instant>, now: std::time::Instant) -> f32 {
    let Some(started) = started else { return 1.0 };
    let elapsed = now.saturating_duration_since(started).as_millis() as f32;
    let t = (elapsed / POPUP_SLIDE_MS as f32).clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// Whether a popup entrance that began at `started` is still running
/// at `now` — hosts repaint (and keep their wake deadline short)
/// while this holds.
pub fn popup_animating(started: Option<std::time::Instant>, now: std::time::Instant) -> bool {
    started.is_some_and(|s| now.saturating_duration_since(s).as_millis() < POPUP_SLIDE_MS as u128)
}

/// The paint-only vertical offset of a popup card at the state's
/// entrance progress: cards start 6 DIP above their resting place and
/// settle into it. At progress 1.0 this is exactly 0, so a resting
/// frame paints byte-identically to a frame with no animation.
fn popup_dy(state: &State<'_>) -> f32 {
    (state.popup_progress.clamp(0.0, 1.0) - 1.0) * dip(6.0)
}

pub fn paint(pixels: &mut [u32], width: u32, height: u32, state: &State<'_>) {
    begin_paint(state);
    let p = pal();
    let w = state.width;
    let tab_h = dip(TAB_H);
    let bar = content_chrome(state);

    // Frame, toolbar + bookmark bar, and the 1px content-area separator.
    fill_rect(pixels, width, height, 0.0, 0.0, w, tab_h, p.frame);
    fill_rect(pixels, width, height, 0.0, tab_h, w, bar - tab_h, p.toolbar);
    fill_rect(pixels, width, height, 0.0, bar - 1.0, w, 1.0, p.content_separator);

    paint_tab_strip(pixels, width, height, state);
    paint_captions(pixels, width, height, state);

    let tools = state_tools(state);
    tool_icon(pixels, width, height, state, tools.back, Kind::Back, state.can_back);
    tool_icon(pixels, width, height, state, tools.forward, Kind::Forward, state.can_forward);
    let reload_kind = if state.loading { Kind::Stop } else { Kind::Reload };
    tool_icon(pixels, width, height, state, tools.reload, reload_kind, true);
    if state.show_home && tools.home.w > 0.0 {
        tool_icon(pixels, width, height, state, tools.home, Kind::Home, true);
    }

    // The bookmarks bar paints before the suggestion card: the dropdown
    // hangs over the bar, and its card must cover the chips there (the
    // rows themselves paint later, with the other overlays).
    if bookmarks_bar_visible(state.bookmarks_open, !state.bookmarks.is_empty()) {
        paint_bookmarks(pixels, width, height, state);
    }

    let popup_open = state.omnibox_focused && !state.suggestions.is_empty();
    // Popup cards paint at their resting place plus the entrance
    // slide; hit testing never sees the offset (it works from the
    // unshifted geometry), so a card is clickable at its final place
    // from the first frame.
    let slid_address = Rect {
        y: tools.address.y + popup_dy(state),
        ..tools.address
    };
    if popup_open {
        suggestions_card(pixels, width, height, state, slid_address);
    }
    paint_omnibox(pixels, width, height, state, &tools, popup_open);

    if tools.downloads.w > 0.0 {
        tool_icon(pixels, width, height, state, tools.downloads, Kind::Download, true);
        // A primary dot badges the button while any download runs.
        if state.downloads.iter().any(|row| row.progressing()) {
            let (cx, cy) = (tools.downloads.right() - dip(7.0), tools.downloads.y + dip(7.0));
            fill_circle(pixels, width, height, cx, cy, dip(3.5), p.primary);
        }
    }
    tool_icon(pixels, width, height, state, tools.extensions, Kind::Extensions, true);
    tool_icon(pixels, width, height, state, tools.profile, Kind::Avatar, true);
    tool_icon(pixels, width, height, state, tools.menu, Kind::Menu, true);

    if state.find_open {
        paint_find(pixels, width, height, state);
    }
    if popup_open {
        paint_suggestions(pixels, width, height, state, slid_address);
    }
    if state.tab_search {
        let search = tab_layout(state.width, &state.tabs, state.scale, state.tab_scroll).search;
        let search = Rect {
            y: search.y + popup_dy(state),
            ..search
        };
        paint_tab_search(pixels, width, height, state, search);
    }
    if state.extensions {
        paint_extensions(pixels, width, height, state);
    }
    if state.profile {
        paint_profile_card(pixels, width, height, state);
    }
    if state.downloads_open {
        paint_downloads(pixels, width, height, state);
    }
    if state.page_info {
        paint_page_info(pixels, width, height, state);
    }
    if state.bookmark_editor.is_some() {
        paint_bookmark_editor(pixels, width, height, state);
    }
    if state.zoom_bubble.is_some() {
        paint_zoom_bubble(pixels, width, height, state);
    }
    if let Some(popup) = state.menu {
        paint_menu(pixels, width, height, state, popup);
    }
    paint_status(pixels, width, height, state);
    if state.group_editor {
        paint_group_editor(pixels, width, height, state);
    }
    if !state.permission_prompt.is_empty() {
        paint_permission(pixels, width, height, state);
    }
    paint_tooltips(pixels, width, height, state, &tools);
    // The clear-data dialog is modal: it paints over everything else.
    if state.clear_data.is_some() {
        paint_clear_data(pixels, width, height, state);
    }
}

fn shift_geom(geom: &mut TabGeom, dx: f32) {
    if dx == 0.0 {
        return;
    }
    geom.view.x += dx;
    geom.rect.x += dx;
    geom.close.x += dx;
    geom.favicon.x += dx;
    geom.title_left += dx;
    geom.title_right += dx;
}

/// The tab layout the strip paints with. While a drag is active, the other
/// tabs close ranks around the insertion slot (the dragged tab's target
/// rank) and the dragged tab itself follows the pointer, clamped to the
/// strip's slot range.
fn strip_layout(state: &State<'_>) -> StripGeom {
    let mut geom = tab_layout(state.width, &state.tabs, state.scale, state.tab_scroll);
    let Some(drag) = state.tab_drag.filter(|drag| drag.active) else {
        return geom;
    };
    let Some(tab_geom) = geom.tabs.get(drag.tab) else { return geom };
    if tab_geom.view.w <= 0.0 {
        return geom;
    }
    let Some((region, others)) = drag_region(state, &geom.tabs, drag.tab) else { return geom };
    if others.is_empty() {
        return geom;
    }
    let rank = drag_rank(&drag, &geom.tabs, &region, &others);
    // Final slot order within the region: the others in order, the
    // dragged tab inserted at `rank`. Each tab shifts to its final
    // slot; the dragged tab paints under the pointer instead.
    let mut order: Vec<usize> = others.clone();
    order.insert(rank, drag.tab);
    let origin = geom.tabs[region[0]].view.x;
    let dragged_x = drag_view_x(&drag, &geom.tabs, &region);
    let mut x = origin;
    for &index in &order {
        let step = geom.tabs[index].step;
        let target = if index == drag.tab { dragged_x } else { x };
        let dx = target - geom.tabs[index].view.x;
        shift_geom(&mut geom.tabs[index], dx);
        x += step;
    }
    geom
}

fn paint_tab_strip(pixels: &mut [u32], width: u32, height: u32, state: &State<'_>) {
    let p = pal();
    let geom = strip_layout(state);
    let tabs: &[TabGeom] = &geom.tabs;
    let (plus, search) = (geom.plus, geom.search);
    let hovered_tab = tab_under(state.active, state.pointer, tabs);

    // Tab search sits at the leading edge of the strip (Windows/Linux layout).
    strip_button(pixels, width, height, state, search, Kind::TabSearch, dip(TOOLBAR_ICON));

    // Inactive tab highlights and separators first, then the active tab on top.
    let visible: Vec<usize> = (0..tabs.len()).filter(|index| tabs[*index].rect.w > 0.0).collect();
    for (slot, &index) in visible.iter().enumerate() {
        let geom = &tabs[index];
        let active = index == state.active;
        let hovered = hovered_tab == Some(index);
        if !active && hovered {
            let r = highlight_rect(geom.view);
            let radius = dip(TAB_TOP_RADIUS).min(r.w / 2.0);
            fill_round(pixels, width, height, r.x, r.y, r.w, r.h, radius, p.tab_hover);
        }
        // Trailing separator, hidden next to the active or hovered tab.
        let next = visible.get(slot + 1).copied();
        let next_lit = next.is_some_and(|n| n == state.active || hovered_tab == Some(n));
        if !active && !hovered && !next_lit {
            let x = geom.view.right() - dip(TAB_EXTENSION) + dip(SEPARATOR_MARGIN);
            let sh = dip(SEPARATOR_H);
            let y = (content_center_y() - sh / 2.0).round();
            fill_round(pixels, width, height, x, y, dip(SEPARATOR_W), sh, dip(1.0), p.tab_divider);
        }
    }
    if let Some(geom) = tabs.get(state.active).filter(|geom| geom.rect.w > 0.0) {
        if let Some(path) = active_tab_path(geom.view) {
            fill_path(pixels, width, height, &path, p.toolbar, 255);
        }
    }
    let dragging = state.tab_drag.filter(|drag| drag.active).map(|drag| drag.tab);
    for &index in &visible {
        if Some(index) == dragging {
            continue;
        }
        paint_tab_contents(pixels, width, height, state, &tabs[index], index, hovered_tab == Some(index));
    }
    // The dragged tab paints last, on top of the neighbours it overlaps.
    if let Some(index) = dragging {
        if let Some(geom) = tabs.get(index).filter(|geom| geom.rect.w > 0.0) {
            paint_tab_contents(pixels, width, height, state, geom, index, true);
        }
    }

    if geom.max_scroll > 0.0 {
        // A partially visible tab paints past the viewport's right
        // edge; cover that zone with the frame colour, then draw the
        // scroll buttons on top (the plus button follows as usual).
        let cover = Rect {
            x: snap(geom.view_right, state.scale),
            y: 0.0,
            w: (state.width - snap(geom.view_right, state.scale)).max(0.0),
            h: dip(TAB_H),
        };
        fill_rect(pixels, width, height, cover.x, cover.y, cover.w, cover.h, p.frame);
        paint_scroll_button(pixels, width, height, state, geom.scroll_btns[0], Dir::Left, geom.applied_scroll > 0.0);
        paint_scroll_button(
            pixels,
            width,
            height,
            state,
            geom.scroll_btns[1],
            Dir::Right,
            geom.applied_scroll < geom.max_scroll,
        );
    }

    strip_button(pixels, width, height, state, plus, Kind::Plus, dip(FAVICON));
}

/// A tab-strip scroll button, shown only while the strip overflows:
/// a chevron with the strip buttons' hover ink, greyed at the end of
/// the scroll range.
fn paint_scroll_button(
    pixels: &mut [u32],
    width: u32,
    height: u32,
    state: &State<'_>,
    rect: Rect,
    dir: Dir,
    enabled: bool,
) {
    let p = pal();
    if enabled && rect.contains(state.pointer.0, state.pointer.1) {
        let (ink, alpha) = if state.pressed { p.ink_pressed } else { p.ink };
        let (cx, cy) = rect.center();
        fill_circle_alpha(pixels, width, height, cx, cy, rect.w / 2.0, ink, alpha);
    }
    let color = if enabled { p.text } else { p.disabled };
    chevron(pixels, width, height, rect, dir, color);
}

/// The New Tab page carries no favicon in Chrome's tab strip.
fn is_new_tab_page(tab: &TabPaint) -> bool {
    tab.favicon.is_none() && tab.title == "New Tab"
}

fn tab_under(active: usize, (x, y): (f32, f32), tabs: &[TabGeom]) -> Option<usize> {
    if tabs.get(active).is_some_and(|geom| geom.rect.w > 0.0 && geom.rect.contains(x, y)) {
        return Some(active);
    }
    tabs.iter().position(|geom| geom.rect.w > 0.0 && geom.rect.contains(x, y))
}

fn paint_tab_contents(pixels: &mut [u32], width: u32, height: u32, state: &State<'_>, geom: &TabGeom, index: usize, hovered: bool) {
    let p = pal();
    let active = index == state.active;
    let tab = state.tabs.get(index);
    let fav = geom.favicon;
    let new_tab_page = tab.is_some_and(is_new_tab_page);
    if active && state.loading && !new_tab_page {
        paint_throbber(pixels, width, height, fav, p.primary);
    } else if let Some((fw, fh, bytes)) = tab.and_then(|tab| tab.favicon.as_ref()) {
        blit_favicon(pixels, width, height, fav.x, fav.y, fav.w, *fw, *fh, bytes);
    } else if !new_tab_page {
        // The default favicon is Chromium's globe.
        icons::blit(pixels, width, height, fav.x, fav.y, fav.w, Kind::Globe, p.text_secondary);
    }

    if let Some(group) = tab.map(|tab| tab.group).filter(|group| *group > 0) {
        let color = GROUP_COLOR[(group as usize - 1) % GROUP_COLOR.len()];
        let body_l = geom.view.x + dip(TAB_EXTENSION);
        let body_r = geom.view.right() - dip(TAB_EXTENSION);
        let y = dip(TAB_H) - dip(3.0);
        fill_round(pixels, width, height, body_l + dip(4.0), y, (body_r - body_l - dip(8.0)).max(dip(4.0)), dip(3.0), dip(1.5), color);
    }

    let show_close = geom.close.w > 0.0 && (active || hovered || geom.view.w >= dip(120.0));
    let title_right = if show_close { geom.title_right } else { geom.view.right() - dip(TAB_EXTENSION + TAB_H_PADDING) };
    if title_right - geom.title_left > dip(8.0) {
        let title = tab.map(|tab| tab.title.as_str()).filter(|title| !title.is_empty()).unwrap_or("New Tab");
        let baseline = text_baseline(content_center_y(), UI_FONT);
        let mut title_left = geom.title_left;
        if let Some(tab) = tab.filter(|tab| tab.group > 0 && !tab.group_name.is_empty() && group_head(&state.tabs, index)) {
            let color = GROUP_COLOR[(tab.group as usize - 1) % GROUP_COLOR.len()];
            let name_w = text_width(state.fonts, &tab.group_name, UI_FONT);
            let chip_w = (name_w + dip(12.0)).min(title_right - title_left);
            let chip_h = dip(18.0);
            fill_round(pixels, width, height, title_left, (content_center_y() - chip_h / 2.0).round(), chip_w, chip_h, dip(6.0), color);
            draw_text_fade(pixels, width, height, state.fonts, title_left + dip(6.0), baseline, UI_FONT, rgb(255, 255, 255), &tab.group_name, title_left, title_left + chip_w - dip(4.0), dip(8.0));
            title_left = (title_left + chip_w + dip(6.0)).min(title_right);
        }
        let color = if active { p.text } else { p.text_secondary };
        draw_text_fade(pixels, width, height, state.fonts, title_left, baseline, UI_FONT, color, title, title_left, title_right, dip(24.0));
    }

    if show_close {
        let over = geom.close.contains(state.pointer.0, state.pointer.1);
        if over {
            let (cx, cy) = geom.close.center();
            let (ink, alpha) = if state.pressed { p.ink_pressed } else { p.ink };
            fill_circle_alpha(pixels, width, height, cx, cy, dip(10.0), ink, alpha.saturating_mul(2));
        }
        icons::blit(pixels, width, height, geom.close.x, geom.close.y, geom.close.w, Kind::CloseTab, if active { p.text } else { p.text_secondary });
    }
}

fn paint_throbber(pixels: &mut [u32], width: u32, height: u32, rect: Rect, color: u32) {
    // Chromium's throbber: a 2 DIP arc that grows and shrinks while it spins.
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let t = (millis % 1333) as f32 / 1333.0;
    let start = t * std::f32::consts::TAU * 1.5;
    let sweep = std::f32::consts::PI * (0.35 + 0.9 * (t * std::f32::consts::PI).sin());
    let (cx, cy) = rect.center();
    let stroke = dip(2.0);
    let radius = rect.w / 2.0 - stroke / 2.0;
    let mut builder = PathBuilder::new();
    let steps = 24;
    for step in 0..=steps {
        let a = start + sweep * step as f32 / steps as f32;
        let (x, y) = (cx + radius * a.cos(), cy + radius * a.sin());
        if step == 0 { builder.move_to(x, y) } else { builder.line_to(x, y) }
    }
    stroke_path(pixels, width, height, builder, stroke, color);
}

fn stroke_path(pixels: &mut [u32], width: u32, height: u32, builder: PathBuilder, thickness: f32, color: u32) {
    if let Some(path) = builder.finish() {
        let stroke = sk::Stroke { width: thickness, line_cap: sk::LineCap::Round, line_join: sk::LineJoin::Round, ..sk::Stroke::default() };
        if let Some(outline) = path.stroke(&stroke, 1.0) {
            fill_path(pixels, width, height, &outline, color, 255);
        }
    }
}

fn strip_button(pixels: &mut [u32], width: u32, height: u32, state: &State<'_>, rect: Rect, kind: Kind, icon: f32) {
    let p = pal();
    if rect.contains(state.pointer.0, state.pointer.1) {
        let (ink, alpha) = if state.pressed { p.ink_pressed } else { p.ink };
        let (cx, cy) = rect.center();
        fill_circle_alpha(pixels, width, height, cx, cy, rect.w / 2.0, ink, alpha);
    }
    centered_icon(pixels, width, height, rect, kind, icon, p.text);
}

/// The omnibox security chip's rect, when the chip is shown: the field is
/// unfocused and displays a URL. While editing, or when the field is empty,
/// the leading decoration is a search glyph instead and there is no chip.
fn security_chip(state: &State<'_>, tools: &Tools) -> Option<Rect> {
    if state.omnibox_focused || omnibox_text(&state.omnibox).is_empty() {
        return None;
    }
    let a = tools.address;
    let cy = a.y + a.h / 2.0;
    let chip_h = dip(PAGE_INFO_BUTTON);
    let label = match state.secure {
        Secure::Https => "",
        Secure::Http => "Not secure",
        Secure::Internal => "Mithu",
    };
    let chip_w = if label.is_empty() {
        chip_h
    } else {
        (dip(6.0) + dip(LOCATION_ICON) + dip(4.0) + text_width(state.fonts, label, MENU_FONT) + dip(8.0)).round()
    };
    Some(Rect { x: a.x + dip(LEADING_EDGE), y: (cy - chip_h / 2.0).round(), w: chip_w, h: chip_h })
}

fn paint_omnibox(pixels: &mut [u32], width: u32, height: u32, state: &State<'_>, tools: &Tools, popup_open: bool) {
    let p = pal();
    let a = tools.address;
    let radius = a.h / 2.0;
    let hovered = a.contains(state.pointer.0, state.pointer.1) && !state.omnibox_focused;
    if !popup_open {
        if state.omnibox_focused {
            fill_round(pixels, width, height, a.x, a.y, a.w, a.h, radius, p.toolbar);
            stroke_round(pixels, width, height, a.x, a.y, a.w, a.h, radius, dip(2.0), p.primary);
        } else {
            let bg = if hovered { mix(p.ink.0, p.omnibox, p.ink.1) } else { p.omnibox };
            fill_round(pixels, width, height, a.x, a.y, a.w, a.h, radius, bg);
        }
    }

    let cy = a.y + a.h / 2.0;
    let icon = dip(LOCATION_ICON);
    let chip_x = a.x + dip(LEADING_EDGE);
    let chip_h = dip(PAGE_INFO_BUTTON);
    let chip_y = (cy - chip_h / 2.0).round();
    let shown = omnibox_text(&state.omnibox);
    let empty = shown.is_empty() && !state.omnibox_focused;
    let text_left;
    if state.omnibox_focused || empty {
        // Focused or empty: the leading decoration is the search glyph.
        icons::blit(pixels, width, height, (chip_x + (chip_h - icon) / 2.0).round(), (cy - icon / 2.0).round(), icon, Kind::Search, p.text_secondary);
        text_left = chip_x + chip_h + dip(6.0);
    } else {
        let (kind, label): (Option<Kind>, &str) = match state.secure {
            Secure::Https => (Some(Kind::PageInfo), ""),
            Secure::Http => (Some(Kind::NotSecure), "Not secure"),
            Secure::Internal => (None, "Mithu"),
        };
        // Same geometry the hit test uses; this branch only runs when the
        // chip is shown, so the fallback is unreachable.
        let chip = security_chip(state, tools).unwrap_or(Rect { x: chip_x, y: chip_y, w: chip_h, h: chip_h });
        if chip.contains(state.pointer.0, state.pointer.1) {
            // Hover deepens the chip's ink; a press deepens it further,
            // to the same pressed token the toolbar buttons use.
            let (ink, alpha) = if state.pressed { p.ink_pressed } else { (p.ink.0, p.ink.1.saturating_mul(2)) };
            fill_round_alpha(pixels, width, height, chip.x, chip.y, chip.w, chip.h, chip_h / 2.0, ink, alpha);
        }
        let icon_x = if label.is_empty() { (chip_x + (chip_h - icon) / 2.0).round() } else { chip_x + dip(6.0) };
        match kind {
            Some(kind) => icons::blit(pixels, width, height, icon_x, (cy - icon / 2.0).round(), icon, kind, p.text_secondary),
            None => crate::brand::blit(pixels, width, height, icon_x, (cy - icon / 2.0).round(), icon, icon, crate::brand::mark()),
        }
        if label.is_empty() {
            text_left = chip.right() + dip(6.0);
        } else {
            let color = if state.secure == Secure::Http { p.text_secondary } else { p.text };
            draw_text(pixels, width, height, state.fonts, icon_x + icon + dip(4.0), text_baseline(cy, MENU_FONT), MENU_FONT, color, label);
            // kLocationBarIconLabelBubbleSeparatorWidth with 8 DIP beside it.
            let sep_x = chip.right() + dip(2.0);
            fill_rect(pixels, width, height, sep_x, (cy - dip(8.0)).round(), dip(1.0).max(1.0), dip(16.0), p.tab_divider);
            text_left = sep_x + dip(9.0);
        }
    }

    let text_right = tools.star.x - dip(4.0);
    let baseline = text_baseline(cy, OMNIBOX_FONT);
    if empty {
        let placeholder = format!("Search {} or type a URL", crate::search_engine_label());
        draw_text_fade(pixels, width, height, state.fonts, text_left, baseline, OMNIBOX_FONT, p.text_secondary, &placeholder, text_left, text_right, dip(18.0));
    } else if state.omnibox_focused {
        // The text scrolls horizontally so the caret is always
        // visible: with a long URL and the caret at its end, an
        // unscrolled field would paint the caret past the star and
        // drop it, leaving the user typing blind.
        let caret_w = text_width(state.fonts, &shown.chars().take(state.cursor).collect::<String>(), OMNIBOX_FONT);
        let scroll = caret_scroll(caret_w + dip(2.0), text_right - text_left);
        let origin = text_left - scroll;
        draw_text_fade(pixels, width, height, state.fonts, origin, baseline, OMNIBOX_FONT, p.text, shown, text_left, text_right, dip(18.0));
        // The inline completion is painted as selected text: the typed
        // part stays plain, the suffix sits on the tonal selection wash,
        // and the caret stays at the boundary between them. It only
        // shows while the typed input is the pending action and the
        // caret is at its end.
        let completion = if state.suggestion.is_none() && state.cursor == shown.chars().count() {
            state.completion.as_str()
        } else {
            ""
        };
        if !completion.is_empty() {
            let suffix_x = origin + text_width(state.fonts, shown, OMNIBOX_FONT);
            let suffix_w = text_width(state.fonts, completion, OMNIBOX_FONT);
            if suffix_x < text_right {
                fill_rect(
                    pixels,
                    width,
                    height,
                    suffix_x.round(),
                    (cy - dip(9.0)).round(),
                    suffix_w.min(text_right - suffix_x),
                    dip(18.0),
                    p.tonal,
                );
                draw_text_fade(
                    pixels,
                    width,
                    height,
                    state.fonts,
                    suffix_x,
                    baseline,
                    OMNIBOX_FONT,
                    p.text,
                    completion,
                    text_left,
                    text_right,
                    dip(18.0),
                );
            }
        }
        let caret = origin + caret_w;
        if caret >= text_left && caret < text_right {
            fill_rect(pixels, width, height, caret.round(), (cy - dip(9.0)).round(), dip(1.0).max(1.0), dip(18.0), p.text);
        }
    } else {
        // Elided display: no scheme, the host emphasized, the rest dimmed.
        let (host, rest) = split_display_url(shown);
        draw_text_fade(pixels, width, height, state.fonts, text_left, baseline, OMNIBOX_FONT, p.text, host, text_left, text_right, dip(18.0));
        let host_w = text_width(state.fonts, host, OMNIBOX_FONT);
        if !rest.is_empty() && text_left + host_w < text_right {
            draw_text_fade(pixels, width, height, state.fonts, text_left + host_w, baseline, OMNIBOX_FONT, p.text_secondary, rest, text_left, text_right, dip(18.0));
        }
    }

    // Bookmark star.
    let star = tools.star;
    if star.contains(state.pointer.0, state.pointer.1) {
        let (cx, cy) = star.center();
        let (ink, alpha) = if state.pressed { p.ink_pressed } else { p.ink };
        fill_circle_alpha(pixels, width, height, cx, cy, star.w / 2.0, ink, alpha);
    }
    let (kind, color) = if state.bookmarked { (Kind::StarFilled, p.primary) } else { (Kind::Star, p.text_secondary) };
    centered_icon(pixels, width, height, star, kind, dip(TOOLBAR_ICON), color);
}

/// Split an elided URL into the emphasized host and the dimmed remainder.
fn split_display_url(url: &str) -> (&str, &str) {
    let Some(rest) = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://")) else {
        return (url, "");
    };
    let rest = rest.strip_prefix("www.").unwrap_or(rest);
    match rest.find('/') {
        Some(at) if &rest[at..] == "/" => (&rest[..at], ""),
        Some(at) => (&rest[..at], &rest[at..]),
        None => (rest, ""),
    }
}

fn content_center_y() -> f32 {
    // Tab contents are centered in the hover squircle (kTabStripPadding + 28/2).
    dip(TAB_STRIP_PADDING + TAB_HIGHLIGHT_H / 2.0)
}

/// Baseline that centers a line of `size` px text on `center_y`.
fn text_baseline(center_y: f32, size: f32) -> f32 {
    // Center the cap height (0.714 em for Noto Sans), which is where
    // views::Label's vertical centering lands Latin UI text.
    (center_y + snap(size, paint_scale()) * 0.714 / 2.0).round()
}

fn highlight_rect(view: Rect) -> Rect {
    Rect {
        x: view.x + dip(TAB_EXTENSION),
        y: dip(TAB_STRIP_PADDING),
        w: (view.w - 2.0 * dip(TAB_EXTENSION)).max(1.0),
        h: dip(TAB_HIGHLIGHT_H),
    }
}

/// HorizontalTabStyleViews::GetPath(kFill) for the active tab: a body with
/// 10 DIP top corners and 12 DIP concave flares into the toolbar.
fn active_tab_path(view: Rect) -> Option<Path> {
    const K: f32 = 0.552_284_8;
    let left = view.x;
    let right = view.right();
    let ext = dip(TAB_EXTENSION);
    let top = dip(TAB_STRIP_PADDING);
    let tab_bottom = dip(TAB_H);
    let extended_bottom = tab_bottom + dip(1.0);
    let tab_left = left + ext;
    let tab_right = right - ext;
    let rc = dip(TAB_TOP_RADIUS).min((tab_right - tab_left) / 2.0).max(0.0);
    let re = ext;
    let mut b = PathBuilder::new();
    b.move_to(left, extended_bottom);
    b.line_to(left, tab_bottom);
    // Bottom-left flare (concave), then the ascender and top-left corner.
    let (cx, cy) = (tab_left - re, tab_bottom - re);
    b.cubic_to(cx + K * re, cy + re, cx + re, cy + K * re, cx + re, cy);
    b.line_to(tab_left, top + rc);
    let (cx, cy) = (tab_left + rc, top + rc);
    b.cubic_to(cx - rc, cy - K * rc, cx - K * rc, cy - rc, cx, cy - rc);
    b.line_to(tab_right - rc, top);
    let (cx, cy) = (tab_right - rc, top + rc);
    b.cubic_to(cx + K * rc, cy - rc, cx + rc, cy - K * rc, cx + rc, cy);
    // Descender and the bottom-right flare.
    b.line_to(tab_right, tab_bottom - re);
    let (cx, cy) = (tab_right + re, tab_bottom - re);
    b.cubic_to(cx - re, cy + K * re, cx - K * re, cy + re, cx, cy + re);
    b.line_to(right, extended_bottom);
    b.close();
    b.finish()
}

// Hit testing

pub fn hit(state: &State<'_>, x: f32, y: f32) -> Hit {
    begin_paint(state);
    if !state.permission_prompt.is_empty() {
        let bar = permission_bar(state);
        if bar.contains(x, y) {
            if permission_button(bar, true).contains(x, y) {
                return Hit::AllowPermission;
            }
            if permission_button(bar, false).contains(x, y) {
                return Hit::BlockPermission;
            }
            return Hit::Panel;
        }
    }
    if let Some(clear) = state.clear_data {
        // Modal: every press lands on the dialog or is swallowed.
        let rect = clear_data_rect(state);
        if rect.contains(x, y) {
            for index in 0..CLEAR_RANGES.len() {
                if clear_range_rect(rect, index).contains(x, y) {
                    return Hit::ClearRange(index);
                }
            }
            for index in 0..CLEAR_TYPES.len() {
                if clear_type_rect(rect, index).contains(x, y) {
                    return Hit::ClearToggle(index);
                }
            }
            let (cancel, confirm) = clear_button_rects(rect);
            if cancel.contains(x, y) {
                return Hit::ClearCancel;
            }
            if confirm.contains(x, y) && clear.any_selected() {
                return Hit::ClearConfirm;
            }
        }
        return Hit::Panel;
    }
    if state.group_editor {
        let card = group_card(state);
        if card.contains(x, y) {
            if group_button(card, 0).contains(x, y) {
                return Hit::GroupCollapse;
            }
            if group_button(card, 1).contains(x, y) {
                return Hit::Ungroup;
            }
            if group_button(card, 2).contains(x, y) {
                return Hit::CloseGroup;
            }
            for (index, dot) in group_dots(card).iter().enumerate() {
                if dot.contains(x, y) {
                    return Hit::GroupColor((index as u8) + 1);
                }
            }
            return Hit::Panel;
        }
    }
    let tools = state_tools(state);
    if state.menu.is_some() {
        if let Some(hit) = menu_hit(state, x, y) {
            return hit;
        }
    }
    if state.tab_search {
        let search = tab_layout(state.width, &state.tabs, state.scale, state.tab_scroll).search;
        let rect = tab_search_rect(state, search);
        if rect.contains(x, y) {
            // Rows index the filtered list, not the tab order, and
            // only the rows the capped panel actually paints are live.
            let matches = tab_search_matches(&state.tabs, &state.tab_search_query);
            let pos = ((y - rect.y - dip(TAB_SEARCH_ROWS_Y)) / dip(MENU_ROW)).floor() as isize;
            if pos >= 0 && (pos as usize) < matches.len().min(tab_search_rows_that_fit(rect)) {
                return Hit::Tab(matches[pos as usize]);
            }
            return Hit::Panel;
        }
    }
    if state.extensions && extensions_rect(state).contains(x, y) {
        return Hit::Panel;
    }
    if state.profile && profile_rect(state).contains(x, y) {
        return Hit::Panel;
    }
    if state.downloads_open {
        let rect = downloads_rect(state);
        if rect.contains(x, y) {
            if downloads_footer_rect(state).contains(x, y) {
                return Hit::DownloadsAll;
            }
            for (pos, index) in download_display(state).into_iter().enumerate() {
                let row = &state.downloads[index];
                for (action, cell) in download_action_rects(state, pos, row) {
                    if cell.contains(x, y) {
                        return action.hit(index);
                    }
                }
            }
            return Hit::Panel;
        }
    }
    if state.bookmark_editor.is_some() {
        let rect = bookmark_editor_rect(state);
        if rect.contains(x, y) {
            let (remove, done) = bookmark_editor_buttons(state);
            if remove.contains(x, y) {
                return Hit::BookmarkRemove;
            }
            if done.contains(x, y) {
                return Hit::BookmarkDone;
            }
            return Hit::Panel;
        }
    }
    if state.zoom_bubble.is_some() {
        let rect = zoom_bubble_rect(state);
        if rect.contains(x, y) {
            let cells = zoom_bubble_cells(state);
            if cells[0].contains(x, y) {
                return Hit::Zoom(-1);
            }
            if cells[1].contains(x, y) {
                return Hit::Zoom(1);
            }
            if cells[2].contains(x, y) {
                return Hit::Zoom(0);
            }
            return Hit::Panel;
        }
    }
    if state.page_info && page_info_rect(state).contains(x, y) {
        return Hit::Panel;
    }
    if state.omnibox_focused && !state.suggestions.is_empty() {
        let rect = suggestion_rows_rect(state, tools.address);
        if rect.contains(x, y) {
            for index in 0..state.suggestions.len() {
                if suggestion_row_rect(state, tools.address, index).contains(x, y) {
                    return Hit::Suggestion(index);
                }
            }
            return Hit::Panel;
        }
    }
    if state.find_open {
        let rect = find_rect(state);
        if rect.contains(x, y) {
            let buttons = find_buttons(state);
            if buttons[0].contains(x, y) {
                return Hit::FindPrevious;
            }
            if buttons[1].contains(x, y) {
                return Hit::FindNext;
            }
            if buttons[2].contains(x, y) {
                return Hit::FindClose;
            }
            // The rest of the bar (its text field) swallows the click so it
            // never falls through to the page.
            return Hit::Panel;
        }
    }
    let tab_h = dip(TAB_H);
    let tool_h = dip(TOOLBAR_H);
    let book_h = dip(BOOKMARK_BAR_H);
    if y < tab_h {
        if let Some(caption) = caption_at(state.width, x, state.scale) {
            return caption;
        }
        let geom = tab_layout(state.width, &state.tabs, state.scale, state.tab_scroll);
        let (tabs, plus, search) = (&geom.tabs, geom.plus, geom.search);
        if plus.contains(x, y) {
            return Hit::NewTab;
        }
        if search.contains(x, y) {
            return Hit::TabSearch;
        }
        // A scroll chevron at its end paints greyed and is inert, like
        // Chromium's: the press falls through instead of scrolling nowhere.
        if geom.scroll_btns[0].contains(x, y) && geom.applied_scroll > 0.0 {
            return Hit::TabScroll(-1);
        }
        if geom.scroll_btns[1].contains(x, y) && geom.applied_scroll < geom.max_scroll {
            return Hit::TabScroll(1);
        }
        let Some(index) = tab_under(state.active, (x, y), tabs) else {
            return Hit::Drag;
        };
        let geom = &tabs[index];
        if geom.close.w > 0.0 && geom.close.contains(x, y) {
            return Hit::CloseTab(index);
        }
        if state.tabs.get(index).is_some_and(|tab| tab.group > 0) && y >= geom.rect.bottom() - dip(6.0) {
            return Hit::GroupBar(index);
        }
        return Hit::Tab(index);
    }
    if y < tab_h + tool_h {
        if tools.back.contains(x, y) && state.can_back {
            return Hit::Back;
        }
        if tools.forward.contains(x, y) && state.can_forward {
            return Hit::Forward;
        }
        if tools.reload.contains(x, y) {
            return Hit::Reload;
        }
        if state.show_home && tools.home.w > 0.0 && tools.home.contains(x, y) {
            return Hit::Home;
        }
        if tools.star.contains(x, y) {
            return Hit::Star;
        }
        if tools.downloads.w > 0.0 && tools.downloads.contains(x, y) {
            return Hit::Downloads;
        }
        if tools.extensions.contains(x, y) {
            return Hit::Extensions;
        }
        if tools.profile.contains(x, y) {
            return Hit::Profile;
        }
        if tools.menu.contains(x, y) {
            return Hit::Menu;
        }
        if let Some(chip) = security_chip(state, &tools) {
            if chip.contains(x, y) {
                return Hit::PageInfo;
            }
        }
        if tools.address.contains(x, y) {
            return Hit::Omnibox;
        }
        return Hit::None;
    }
    if bookmarks_bar_visible(state.bookmarks_open, !state.bookmarks.is_empty()) && y < tab_h + tool_h + book_h {
        for (index, rect) in bookmark_rects(state).into_iter().enumerate() {
            if rect.contains(x, y) {
                return Hit::Bookmark(index);
            }
        }
        return Hit::None;
    }
    if y >= content_chrome(state) {
        Hit::Content
    } else {
        Hit::None
    }
}

/// Which pointer button a press used. The frame itself is button-agnostic
/// except for the middle button, which has tab-strip semantics of its own.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PointerButton {
    Primary,
    Middle,
    Secondary,
}

/// Hit test for a press of a specific button. Primary and secondary presses
/// resolve exactly like `hit`. A middle press on a tab closes it (the same
/// path as the tab's close button); a middle press elsewhere in the frame is
/// swallowed, except over the page area, where it reports `Hit::Content` so
/// the host can give it page semantics (Chromium starts autoscroll).
pub fn hit_with_button(state: &State<'_>, x: f32, y: f32, button: PointerButton) -> Hit {
    if button != PointerButton::Middle {
        return hit(state, x, y);
    }
    begin_paint(state);
    if y < dip(TAB_H) {
        let tabs = tab_layout(state.width, &state.tabs, state.scale, state.tab_scroll).tabs;
        if let Some(index) = tab_under(state.active, (x, y), &tabs) {
            // Middle-clicking a pinned tab does nothing (Chromium):
            // pinned tabs have no close affordance at all.
            if state.tabs.get(index).is_some_and(|tab| tab.pinned) {
                return Hit::None;
            }
            return Hit::CloseTab(index);
        }
        return Hit::None;
    }
    if y >= content_chrome(state) {
        Hit::Content
    } else {
        Hit::None
    }
}

/// A blank state that keeps the geometry inputs of `state`.
#[cfg(test)]
fn shallow<'a>(state: &State<'a>) -> State<'a> {
    State {
        width: state.width,
        height: state.height,
        tabs: Vec::new(),
        active: state.active,
        omnibox: String::new(),
        omnibox_focused: false,
        cursor: 0,
        secure: state.secure,
        bookmarked: false,
        bookmarks: Vec::new(),
        bookmarks_open: state.bookmarks_open,
        can_back: false,
        can_forward: false,
        loading: false,
        progress: 0.0,
        link_status: String::new(),
        pointer: state.pointer,
        pressed: false,
        menu: None,
        menu_labels: Vec::new(),
        submenu_at: None,
        submenu_labels: Vec::new(),
        tab_search: false,
        tab_search_query: String::new(),
        tab_search_sel: None,
        tab_scroll: 0.0,
        maximized: false,
        extensions: false,
        profile: false,
        downloads: Vec::new(),
        downloads_open: false,
        bookmark_editor: None,
        zoom_bubble: None,
        clear_data: None,
        popup_progress: 1.0,
        page_info: false,
        tab_drag: None,
        suggestions: Vec::new(),
        suggestion: None,
        completion: String::new(),
        find_open: false,
        find_focused: false,
        find_query: String::new(),
        find_count: (0, 0),
        fonts: state.fonts,
        scale: state.scale,
        dark: state.dark,
        show_home: state.show_home,
        group_editor: false,
        permission_prompt: "",
    }
}

/// The bookmarks bar shows only when it is switched on AND at least
/// one bookmark exists: with no bookmarks the section hides entirely
/// and takes no layout space. Adding the first bookmark (or removing
/// the last) flips this immediately.
pub fn bookmarks_bar_visible(bookmarks_open: bool, has_bookmarks: bool) -> bool {
    bookmarks_open && has_bookmarks
}

pub fn chrome_height(bookmarks_open: bool, scale: f32) -> f32 {
    let scale = unit(scale);
    let mut top = snap(TAB_H, scale) + snap(TOOLBAR_H, scale);
    if bookmarks_open {
        top += snap(BOOKMARK_BAR_H, scale);
    }
    top
}

pub fn content_chrome(state: &State<'_>) -> f32 {
    chrome_height(
        bookmarks_bar_visible(state.bookmarks_open, !state.bookmarks.is_empty()),
        state.scale,
    )
}

fn unit(scale: f32) -> f32 {
    if scale.is_finite() && scale >= 1.0 { scale } else { 1.0 }
}

fn snap(logical: f32, scale: f32) -> f32 {
    (logical * unit(scale)).round()
}

fn box_px(x: f32, y: f32, w: f32, h: f32, scale: f32) -> Rect {
    let x0 = snap(x, scale);
    let y0 = snap(y, scale);
    let x1 = snap(x + w, scale).max(x0 + 1.0);
    let y1 = snap(y + h, scale).max(y0 + 1.0);
    Rect { x: x0, y: y0, w: x1 - x0, h: y1 - y0 }
}

fn group_head(tabs: &[TabPaint], index: usize) -> bool {
    let Some(tab) = tabs.get(index) else {
        return false;
    };
    if tab.group == 0 {
        return false;
    }
    tabs.iter().take(index).all(|other| other.group != tab.group || other.collapsed)
}

/// Smallest tab view width (DIP): the shrink floor. Below it the
/// strip scrolls instead of shrinking further (Chromium's behaviour).
const TAB_MIN_W: f32 = TAB_OVERLAP + 22.0;
/// Horizontal space a scroll button takes at one end of the
/// overflowing unpinned region: the button plus its gap.
const SCROLL_ZONE: f32 = STRIP_BUTTON + 4.0;

/// Leading x of the first tab view, after the tab-search button.
const TABS_LEFT: f32 = 8.0 + STRIP_BUTTON + 6.0 - TAB_EXTENSION;
/// Space kept after the new-tab button: a drag handle plus the captions.
const STRIP_TRAILING: f32 = 8.0 + STRIP_BUTTON + 24.0 + CAPTION_W * 3.0;

fn tab_layout(width_px: f32, tabs_in: &[TabPaint], scale: f32, scroll: f32) -> StripGeom {
    let scale = unit(scale);
    let width = width_px / scale;
    let count = tabs_in.len().max(1);
    let zero = |x: f32| Rect { x: snap(x, scale), y: 0.0, w: 0.0, h: 0.0 };
    let top = TAB_STRIP_PADDING;
    let center = TAB_STRIP_PADDING + TAB_HIGHLIGHT_H / 2.0;
    let half_gap = (2.0 * SEPARATOR_MARGIN + SEPARATOR_W) / 2.0;
    // Spatial order: the pinned region first (hosts keep pinned tabs as
    // a prefix of the tab order), then the unpinned tabs. Collapsed
    // group members get no geometry, as before.
    let phantom = tabs_in.is_empty();
    let mut order: Vec<usize> = Vec::with_capacity(count);
    if phantom {
        order.push(0);
    } else {
        for pinned in [true, false] {
            for (index, tab) in tabs_in.iter().enumerate() {
                if tab.pinned == pinned && !tab.collapsed {
                    order.push(index);
                }
            }
        }
    }
    let pinned_count = order.iter().filter(|&&index| !phantom && tabs_in[index].pinned).count();
    let unpinned: Vec<usize> = order[pinned_count..].to_vec();
    // Geometry per tab, filled in spatial order then stored by index.
    let mut placed: Vec<(usize, TabGeom)> = Vec::with_capacity(count);
    let mut fill = |index: usize, x: f32, tab_w: f32, no_icon: bool| {
        let view = box_px(x, 0.0, tab_w, TAB_H, scale);
        let rect = box_px(x + TAB_EXTENSION - half_gap, top, tab_w - 2.0 * TAB_EXTENSION + 2.0 * half_gap, TAB_H - top, scale);
        let inner_l = x + TAB_EXTENSION + TAB_H_PADDING;
        let inner_r = x + tab_w - TAB_EXTENSION - TAB_H_PADDING;
        let narrow = inner_r - inner_l < FAVICON + TAB_PRE_TITLE + 16.0;
        let fav_x = if narrow { (inner_l + inner_r) / 2.0 - FAVICON / 2.0 } else { inner_l };
        let favicon = box_px(fav_x, center - FAVICON / 2.0, FAVICON, FAVICON, scale);
        let close = if inner_r - inner_l >= FAVICON + TAB_CLOSE + 4.0 {
            box_px(inner_r - TAB_CLOSE, center - TAB_CLOSE / 2.0, TAB_CLOSE, TAB_CLOSE, scale)
        } else {
            zero(inner_r)
        };
        // Chrome's New Tab page has no favicon, so its title starts at the icon slot.
        let title_left = if no_icon { snap(inner_l, scale) } else { snap(inner_l + FAVICON + TAB_PRE_TITLE, scale) };
        let title_right = if narrow {
            title_left
        } else if close.w > 0.0 {
            close.x - snap(TAB_AFTER_TITLE, scale)
        } else {
            snap(inner_r, scale)
        };
        placed.push((index, TabGeom { view, rect, close, favicon, title_left, title_right, step: 0.0 }));
    };
    let no_icon = |index: usize| !phantom && is_new_tab_page(&tabs_in[index]);
    let mut x = TABS_LEFT;
    let mut last_body_right = x + TAB_EXTENSION;
    // Pinned region: favicon-only tabs at the minimum width. At 40 DIP
    // the standard fill centres the favicon and yields no close button
    // and no title, exactly Chromium's pinned rendering.
    for &index in &order[..pinned_count] {
        fill(index, x, TAB_MIN_W, no_icon(index));
        last_body_right = x + TAB_MIN_W - TAB_EXTENSION;
        x += TAB_MIN_W - TAB_OVERLAP;
    }
    let ux0 = x;
    // Unpinned region: shrink-to-fit down to the minimum width, then
    // scroll (Chromium switches to a scrolling strip at the same floor).
    let shown = unpinned.len().max(1);
    let available = (width - ux0 - STRIP_TRAILING).max(TAB_MIN_W);
    let ideal = (available - TAB_OVERLAP) / shown as f32 + TAB_OVERLAP;
    let overflow = !unpinned.is_empty() && ideal < TAB_MIN_W;
    let tab_w = if overflow { TAB_MIN_W } else { ideal.clamp(TAB_MIN_W, TAB_STANDARD_W) };
    let step_dip = tab_w - TAB_OVERLAP;
    let button_y = TAB_STRIP_PADDING + (TAB_HIGHLIGHT_H - STRIP_BUTTON) / 2.0;
    let mut scroll_btns = [zero(0.0), zero(0.0)];
    let mut max_scroll = 0.0;
    let mut applied_scroll = 0.0;
    let mut view_left = ux0;
    let mut view_right = width;
    let mut plus_x = last_body_right + 8.0;
    if overflow {
        // Scroll buttons flank the unpinned region; the plus button
        // takes its fully-scrolled position against the captions.
        view_left = ux0 + SCROLL_ZONE;
        plus_x = width - STRIP_TRAILING + 8.0;
        view_right = plus_x - SCROLL_ZONE - 4.0 + TAB_EXTENSION;
        let content = unpinned.len() as f32 * step_dip + TAB_OVERLAP;
        let viewport = view_right - view_left;
        max_scroll = ((content - viewport) / step_dip).ceil().max(0.0) * step_dip;
        let steps = (scroll / step_dip).round().clamp(0.0, max_scroll / step_dip);
        applied_scroll = steps * step_dip;
        scroll_btns = [
            box_px(ux0 + 2.0, button_y, STRIP_BUTTON, STRIP_BUTTON, scale),
            box_px(plus_x - SCROLL_ZONE, button_y, STRIP_BUTTON, STRIP_BUTTON, scale),
        ];
    }
    let first_x = if overflow { view_left } else { ux0 };
    let mut ux = first_x - applied_scroll;
    for &index in &unpinned {
        fill(index, ux, tab_w, no_icon(index));
        last_body_right = ux + tab_w - TAB_EXTENSION;
        ux += step_dip;
    }
    if !overflow {
        plus_x = last_body_right + 8.0;
    }
    // Slot steps in device pixels, from the placed positions; the
    // spatially last visible tab's step is its width minus the overlap.
    for pair in 0..placed.len() {
        let step = if pair + 1 < placed.len() {
            placed[pair + 1].1.view.x - placed[pair].1.view.x
        } else {
            (placed[pair].1.view.w - snap(TAB_OVERLAP, scale)).max(0.0)
        };
        placed[pair].1.step = step;
    }
    if overflow {
        // Tabs whose body lies wholly outside the viewport get no
        // geometry; a partially visible tab keeps its view (the strip
        // painter covers the button zone) but its hit rect is clipped
        // to the viewport.
        let body_l = view_left + TAB_EXTENSION;
        let body_r = view_right - TAB_EXTENSION;
        let clip_r = snap(view_right, scale);
        for (index, geom) in &mut placed {
            if !unpinned.contains(index) {
                continue;
            }
            let gx = geom.view.x / scale;
            if gx + TAB_MIN_W - TAB_EXTENSION <= body_l || gx + TAB_EXTENSION >= body_r {
                let at = geom.view.x;
                *geom = TabGeom { view: zero(at / scale), rect: zero(at / scale), close: zero(at / scale), favicon: zero(at / scale), title_left: 0.0, title_right: 0.0, step: geom.step };
            } else if geom.rect.right() > clip_r {
                geom.rect.w = (clip_r - geom.rect.x).max(0.0);
            }
        }
    }
    let mut tabs: Vec<TabGeom> = (0..count)
        .map(|_| TabGeom { view: zero(TABS_LEFT), rect: zero(TABS_LEFT), close: zero(TABS_LEFT), favicon: zero(TABS_LEFT), title_left: 0.0, title_right: 0.0, step: 0.0 })
        .collect();
    for (index, geom) in placed {
        tabs[index] = geom;
    }
    if !phantom {
        for (index, tab) in tabs_in.iter().enumerate() {
            if tab.collapsed {
                tabs[index] = TabGeom { view: zero(TABS_LEFT), rect: zero(TABS_LEFT), close: zero(TABS_LEFT), favicon: zero(TABS_LEFT), title_left: 0.0, title_right: 0.0, step: 0.0 };
            }
        }
    }
    let plus = box_px(plus_x, button_y, STRIP_BUTTON, STRIP_BUTTON, scale);
    let search = box_px(8.0, button_y, STRIP_BUTTON, STRIP_BUTTON, scale);
    StripGeom { tabs, plus, search, scroll_btns, max_scroll, applied_scroll, view_left, view_right }
}

/// The largest scroll offset (DIP) the strip can use for this state:
/// zero unless the unpinned region overflows.
pub fn max_tab_scroll(state: &State<'_>) -> f32 {
    tab_layout(state.width, &state.tabs, state.scale, state.tab_scroll).max_scroll
}

/// Clamp a candidate scroll offset (DIP) to the strip's useful range.
pub fn clamp_tab_scroll(state: &State<'_>, offset: f32) -> f32 {
    offset.clamp(0.0, max_tab_scroll(state))
}

/// The scroll offset (DIP) nearest the state's current one that leaves
/// the active tab fully visible in an overflowing strip. Hosts apply
/// it after activation changes so keyboard tab switches scroll the
/// strip, as in Chromium. Returns the applied offset unchanged when
/// the active tab is pinned, hidden, or already visible.
pub fn tab_scroll_to_visible(state: &State<'_>) -> f32 {
    let geom = tab_layout(state.width, &state.tabs, state.scale, state.tab_scroll);
    if geom.max_scroll <= 0.0 {
        return 0.0;
    }
    let Some(tab) = state.tabs.get(state.active) else { return geom.applied_scroll };
    if tab.pinned || tab.collapsed {
        return geom.applied_scroll;
    }
    // The active tab's unscrolled view position: in an overflowing
    // strip every unpinned tab sits at the minimum width, so it is
    // the viewport's left edge plus one step per unpinned tab before
    // it. (Reading it from a layout will not work: the layout zeroes
    // tabs that are scrolled out of view.)
    let step = TAB_MIN_W - TAB_OVERLAP;
    let rank = state
        .tabs
        .iter()
        .take(state.active + 1)
        .filter(|tab| !tab.collapsed && !tab.pinned)
        .count()
        - 1;
    let x0 = geom.view_left + rank as f32 * step;
    let body_left = x0 + TAB_EXTENSION;
    let body_right = x0 + TAB_MIN_W - TAB_EXTENSION;
    let lo = (body_right - (geom.view_right - TAB_EXTENSION)).max(0.0);
    let hi = (body_left - geom.view_left - TAB_EXTENSION).max(lo);
    let target = geom.applied_scroll.clamp(lo, hi);
    let mut quantized = (target / step).round() * step;
    if quantized < lo {
        quantized = (lo / step).ceil() * step;
    }
    if quantized > hi {
        quantized = (hi / step).floor() * step;
    }
    quantized.clamp(0.0, geom.max_scroll)
}

fn toolbar(width_px: f32, scale: f32, show_home: bool, show_downloads: bool) -> Tools {
    let scale = unit(scale);
    let width = width_px / scale;
    let y = TAB_H + (TOOLBAR_H - BTN) / 2.0;
    let mut x = TOOLBAR_MARGIN;
    let place = |x: &mut f32| {
        let rect = box_px(*x, y, BTN, BTN, scale);
        *x += BTN + TOOLBAR_GAP;
        rect
    };
    let back = place(&mut x);
    let forward = place(&mut x);
    let reload = place(&mut x);
    let home = if show_home { place(&mut x) } else { Rect { x: snap(x, scale), y: snap(y, scale), w: 0.0, h: 0.0 } };
    let left = x - TOOLBAR_GAP + LOCATION_MARGIN;
    let menu_x = width - TOOLBAR_MARGIN - BTN;
    let profile_x = menu_x - TOOLBAR_GAP - BTN;
    let extensions_x = profile_x - TOOLBAR_GAP - BTN;
    // The downloads button takes the slot left of extensions when the
    // profile has downloads; without it the layout is the classic one.
    let downloads_x = extensions_x - TOOLBAR_GAP - BTN;
    let menu = box_px(menu_x, y, BTN, BTN, scale);
    let profile = box_px(profile_x, y, BTN, BTN, scale);
    let extensions = box_px(extensions_x, y, BTN, BTN, scale);
    let downloads = if show_downloads {
        box_px(downloads_x, y, BTN, BTN, scale)
    } else {
        Rect { x: snap(extensions_x, scale), y: snap(y, scale), w: 0.0, h: 0.0 }
    };
    let right_edge = if show_downloads { downloads_x } else { extensions_x };
    let address_w = (right_edge - LOCATION_MARGIN - left).max(80.0);
    let ly = TAB_H + (TOOLBAR_H - LOCATION_H) / 2.0;
    let address = box_px(left, ly, address_w, LOCATION_H, scale);
    // Page-action button: 20 DIP icon, the trailing edge padding is measured to the icon.
    let star_size = PAGE_ACTION_BUTTON + 4.0;
    let star_x = left + address_w - TRAILING_EDGE - TOOLBAR_ICON - (star_size - TOOLBAR_ICON) / 2.0;
    let star = box_px(star_x, ly + (LOCATION_H - star_size) / 2.0, star_size, star_size, scale);
    Tools { back, forward, reload, home, address, star, downloads, extensions, profile, menu }
}

/// The toolbar layout for a state: the downloads slot appears exactly
/// when the state carries downloads.
fn state_tools(state: &State<'_>) -> Tools {
    toolbar(state.width, state.scale, state.show_home, !state.downloads.is_empty())
}

fn bookmark_rects(state: &State<'_>) -> Vec<Rect> {
    let y = dip(TAB_H) + dip(TOOLBAR_H);
    let mut x = dip(TOOLBAR_MARGIN + 2.0);
    let mut rects = Vec::new();
    for (title, _) in &state.bookmarks {
        let text = text_width(state.fonts, title, UI_FONT);
        let w = (dip(8.0) + dip(FAVICON) + dip(BOOKMARK_IMAGE_LABEL) + text + dip(8.0)).min(dip(BOOKMARK_MAX_W)).round();
        if x + w > state.width - dip(8.0) {
            break;
        }
        rects.push(Rect { x, y, w, h: dip(BOOKMARK_BUTTON_H) });
        x += w;
    }
    rects
}

pub fn caption_at(width: f32, x: f32, scale: f32) -> Option<Hit> {
    let caption = snap(CAPTION_W, scale);
    if x >= width - caption {
        Some(Hit::Close)
    } else if x >= width - caption * 2.0 {
        Some(Hit::Maximize)
    } else if x >= width - caption * 3.0 {
        Some(Hit::Minimize)
    } else {
        None
    }
}

fn paint_captions(pixels: &mut [u32], width: u32, height: u32, state: &State<'_>) {
    let p = pal();
    let caption = dip(CAPTION_W);
    // The hover fill spans the full strip height, the same region
    // `caption_at` hit-tests (and Chromium's caption buttons use):
    // at 34 DIP the bottom 6 DIP of the strip clicked with no fill.
    let cap_h = dip(TAB_H);
    // A maximized window's middle button restores: it draws the
    // Restore glyph (two overlapping windows) instead of Maximize.
    let middle = if state.maximized { Kind::Restore } else { Kind::Maximize };
    let specs = [
        (state.width - caption * 3.0, Kind::Minimize, Hit::Minimize),
        (state.width - caption * 2.0, middle, Hit::Maximize),
        (state.width - caption, Kind::Close, Hit::Close),
    ];
    for (x, kind, which) in specs {
        let rect = Rect { x, y: 0.0, w: caption, h: cap_h };
        let over = rect.contains(state.pointer.0, state.pointer.1);
        let mut color = p.text;
        if over && which == Hit::Close {
            fill_rect(pixels, width, height, x, 0.0, caption, rect.h, CAPTION_CLOSE_HOVER);
            color = rgb(255, 255, 255);
        } else if over {
            fill_rect_alpha(pixels, width, height, x, 0.0, caption, rect.h, p.ink.0, p.ink.1.saturating_mul(2));
        }
        centered_icon(pixels, width, height, rect, kind, dip(16.0), color);
    }
}

fn centered_icon(pixels: &mut [u32], width: u32, height: u32, rect: Rect, kind: Kind, size: f32, color: u32) {
    let icon = size.max(1.0);
    icons::blit(pixels, width, height, (rect.x + (rect.w - icon) / 2.0).round(), (rect.y + (rect.h - icon) / 2.0).round(), icon, kind, color);
}

fn tool_icon(pixels: &mut [u32], width: u32, height: u32, state: &State<'_>, rect: Rect, kind: Kind, enabled: bool) {
    let p = pal();
    if enabled && rect.contains(state.pointer.0, state.pointer.1) {
        let (ink, alpha) = if state.pressed { p.ink_pressed } else { p.ink };
        fill_round_alpha(pixels, width, height, rect.x, rect.y, rect.w, rect.h, rect.h / 2.0, ink, alpha);
    }
    centered_icon(pixels, width, height, rect, kind, dip(TOOLBAR_ICON), if enabled { p.text_secondary } else { p.disabled });
}

fn paint_tooltips(pixels: &mut [u32], width: u32, height: u32, state: &State<'_>, tools: &Tools) {
    if state.menu.is_some() || state.pressed {
        return;
    }
    let strip = tab_layout(state.width, &state.tabs, state.scale, state.tab_scroll);
    let (plus, search) = (strip.plus, strip.search);
    let reload_tip = if state.loading { "Stop loading this page" } else { "Reload this page" };
    let tips = [
        (plus, "New tab", true),
        (search, "Search tabs", true),
        (tools.back, "Click to go back, hold to see history", state.can_back),
        (tools.forward, "Click to go forward, hold to see history", state.can_forward),
        (tools.reload, reload_tip, true),
        (tools.home, "Open the home page", state.show_home && tools.home.w > 0.0),
        (tools.star, "Bookmark this tab", true),
        (tools.downloads, "Downloads", tools.downloads.w > 0.0),
        (tools.extensions, "Extensions", true),
        (tools.profile, "Profile", true),
        (tools.menu, "Customize and control Mithu", true),
    ];
    for (anchor, label, enabled) in tips {
        if enabled {
            tip(pixels, width, height, state, anchor, label);
        }
    }
}

fn paint_bookmarks(pixels: &mut [u32], width: u32, height: u32, state: &State<'_>) {
    let p = pal();
    let top = dip(TAB_H) + dip(TOOLBAR_H);
    if state.bookmarks.is_empty() {
        let baseline = text_baseline(top + dip(BOOKMARK_BUTTON_H) / 2.0, UI_FONT);
        draw_text(pixels, width, height, state.fonts, dip(16.0), baseline, UI_FONT, p.text_secondary, "For quick access, place your bookmarks here on the bookmarks bar.");
        return;
    }
    for ((title, _), rect) in state.bookmarks.iter().zip(bookmark_rects(state)) {
        if rect.contains(state.pointer.0, state.pointer.1) {
            let (ink, alpha) = if state.pressed { p.ink_pressed } else { p.ink };
            fill_round_alpha(pixels, width, height, rect.x, rect.y, rect.w, rect.h, rect.h / 2.0, ink, alpha);
        }
        let icon = dip(FAVICON);
        let cy = rect.y + rect.h / 2.0;
        icons::blit(pixels, width, height, rect.x + dip(8.0), (cy - icon / 2.0).round(), icon, Kind::Globe, p.text_secondary);
        let left = rect.x + dip(8.0) + icon + dip(BOOKMARK_IMAGE_LABEL);
        draw_text_fade(pixels, width, height, state.fonts, left, text_baseline(cy, UI_FONT), UI_FONT, p.text_secondary, title, left, rect.right() - dip(8.0), dip(12.0));
    }
}

fn find_rect(state: &State<'_>) -> Rect {
    let w = dip(372.0);
    Rect { x: state.width - w - dip(16.0), y: content_chrome(state) - dip(1.0), w, h: dip(48.0) }
}

/// The find bar's three buttons — previous, next, close — in paint order.
/// Shared by the painter and the hit test so they cannot drift apart.
fn find_buttons(state: &State<'_>) -> [Rect; 3] {
    let r = find_rect(state);
    let cy = r.y + r.h / 2.0;
    let mut x = r.right() - dip(12.0) - dip(28.0) * 3.0;
    let mut cells = [Rect { x: 0.0, y: 0.0, w: 0.0, h: 0.0 }; 3];
    for cell in &mut cells {
        *cell = Rect { x, y: (cy - dip(14.0)).round(), w: dip(28.0), h: dip(28.0) };
        x += dip(28.0);
    }
    cells
}

/// The find bar's match counter: "3/12" once the host reports results, and
/// "0/0" for the no-result state (nothing searched yet, or no matches).
fn find_count_text(current: u32, total: u32) -> String {
    if total == 0 { "0/0".into() } else { format!("{current}/{total}") }
}

fn paint_find(pixels: &mut [u32], width: u32, height: u32, state: &State<'_>) {
    let p = pal();
    let r = find_rect(state);
    elevated(pixels, width, height, r, dip(BUBBLE_RADIUS), p.popup);
    let cy = r.y + r.h / 2.0;
    let text = if state.find_query.is_empty() { "Find in page" } else { state.find_query.as_str() };
    let color = if state.find_query.is_empty() { p.text_secondary } else { p.text };
    let buttons = find_buttons(state);
    let controls = buttons[0].x - dip(8.0);
    // The query scrolls like the omnibox text: a long query keeps its
    // caret (always at the end here) inside the field instead of
    // painting it under the count and buttons.
    let text_x = r.x + dip(16.0);
    let query_w = text_width(state.fonts, &state.find_query, MENU_FONT);
    let scroll = caret_scroll(query_w + dip(2.0), controls - dip(48.0) - text_x);
    draw_text_fade(pixels, width, height, state.fonts, text_x - scroll, text_baseline(cy, MENU_FONT), MENU_FONT, color, text, text_x, controls - dip(48.0), dip(12.0));
    if state.find_focused {
        // The caret marks the insertion point while the field holds
        // keyboard focus: after the query text, or at the field's
        // left edge while the placeholder shows.
        let caret_x = text_x - scroll + query_w;
        if caret_x >= text_x && caret_x < controls - dip(4.0) {
            fill_rect(
                pixels,
                width,
                height,
                caret_x.round(),
                (cy - dip(9.0)).round(),
                dip(1.0).max(1.0),
                dip(18.0),
                p.text,
            );
        }
    }
    if !state.find_query.is_empty() {
        let count = find_count_text(state.find_count.0, state.find_count.1);
        let cw = text_width(state.fonts, &count, UI_FONT);
        draw_text(pixels, width, height, state.fonts, controls - cw - dip(8.0), text_baseline(cy, UI_FONT), UI_FONT, p.text_secondary, &count);
    }
    fill_rect(pixels, width, height, controls, (cy - dip(12.0)).round(), dip(1.0).max(1.0), dip(24.0), p.divider);
    for (glyph, cell) in buttons.into_iter().enumerate() {
        if cell.contains(state.pointer.0, state.pointer.1) {
            // Pressed buttons deepen their ink, like the toolbar's.
            let (ink, alpha) = if state.pressed { p.ink_pressed } else { p.ink };
            let (cx, ccy) = cell.center();
            fill_circle_alpha(pixels, width, height, cx, ccy, cell.w / 2.0, ink, alpha);
        }
        match glyph {
            0 => chevron(pixels, width, height, cell, Dir::Up, p.text_secondary),
            1 => chevron(pixels, width, height, cell, Dir::Down, p.text_secondary),
            _ => centered_icon(pixels, width, height, cell, Kind::CloseTab, dip(16.0), p.text_secondary),
        }
    }
}

#[derive(Clone, Copy)]
enum Dir {
    Up,
    Down,
    Left,
    Right,
}

fn chevron(pixels: &mut [u32], width: u32, height: u32, cell: Rect, dir: Dir, color: u32) {
    let (cx, cy) = cell.center();
    let s = dip(4.0);
    let mut b = PathBuilder::new();
    match dir {
        Dir::Up => {
            b.move_to(cx - s, cy + s / 2.0);
            b.line_to(cx, cy - s / 2.0);
            b.line_to(cx + s, cy + s / 2.0);
        }
        Dir::Down => {
            b.move_to(cx - s, cy - s / 2.0);
            b.line_to(cx, cy + s / 2.0);
            b.line_to(cx + s, cy - s / 2.0);
        }
        Dir::Right => {
            b.move_to(cx - s / 2.0, cy - s);
            b.line_to(cx + s / 2.0, cy);
            b.line_to(cx - s / 2.0, cy + s);
        }
        Dir::Left => {
            b.move_to(cx + s / 2.0, cy - s);
            b.line_to(cx - s / 2.0, cy);
            b.line_to(cx + s / 2.0, cy + s);
        }
    }
    stroke_path(pixels, width, height, b, dip(1.5).max(1.0), color);
}

/// Height (DIP) of a two-line suggestion row: the 14px primary line
/// over the 12px secondary line, padded. Single-line rows keep the
/// menu row height the dropdown has always used.
const SUGGESTION_ROW_TWO_LINE: f32 = 48.0;

fn suggestion_row_height(row: &Suggestion) -> f32 {
    if row.two_line() {
        SUGGESTION_ROW_TWO_LINE
    } else {
        MENU_ROW
    }
}

/// The rect of suggestion row `index`. Row heights are the dropdown's
/// single geometry source: paint and hit-testing both lay rows out
/// through here, so a click always lands on the row it was painted on.
fn suggestion_row_rect(state: &State<'_>, address: Rect, index: usize) -> Rect {
    let mut y = address.bottom() + dip(4.0);
    for row in state.suggestions.iter().take(index) {
        y += dip(suggestion_row_height(row));
    }
    let h = state
        .suggestions
        .get(index)
        .map(|row| dip(suggestion_row_height(row)))
        .unwrap_or(0.0);
    Rect {
        x: address.x,
        y,
        w: address.w,
        h,
    }
}

fn suggestion_rows_rect(state: &State<'_>, address: Rect) -> Rect {
    let h: f32 = state
        .suggestions
        .iter()
        .map(|row| dip(suggestion_row_height(row)))
        .sum();
    Rect {
        x: address.x,
        y: address.bottom() + dip(4.0),
        w: address.w,
        h,
    }
}
fn suggestions_card(pixels: &mut [u32], width: u32, height: u32, state: &State<'_>, address: Rect) {
    let p = pal();
    let rows = suggestion_rows_rect(state, address);
    let card = Rect { x: address.x, y: address.y, w: address.w, h: rows.bottom() + dip(8.0) - address.y };
    elevated(pixels, width, height, card, address.h / 2.0, p.popup);
}

fn paint_suggestions(
    pixels: &mut [u32],
    width: u32,
    height: u32,
    state: &State<'_>,
    address: Rect,
) {
    let p = pal();
    fill_rect(
        pixels,
        width,
        height,
        address.x + dip(16.0),
        address.bottom(),
        address.w - dip(32.0),
        dip(1.0).max(1.0),
        p.divider,
    );
    for (index, suggestion) in state.suggestions.iter().enumerate() {
        let row = suggestion_row_rect(state, address, index);
        if state.suggestion == Some(index) || row.contains(state.pointer.0, state.pointer.1) {
            fill_rect_alpha(
                pixels, width, height, row.x, row.y, row.w, row.h, p.ink.0, p.ink.1,
            );
        }
        let cy = row.y + row.h / 2.0;
        let icon = dip(LOCATION_ICON);
        // One glyph per kind, in the frame's existing icon language: the
        // clock for history, the filled star (in the primary colour, as
        // in the omnibox itself) for bookmarks, the magnifier for search.
        let (kind, color) = match suggestion.kind {
            SuggestionKind::History => (Kind::History, p.text_secondary),
            SuggestionKind::Bookmark => (Kind::StarFilled, p.primary),
            SuggestionKind::Search => (Kind::Search, p.text_secondary),
        };
        icons::blit(
            pixels,
            width,
            height,
            (row.x + dip(LEADING_EDGE) + (dip(PAGE_INFO_BUTTON) - icon) / 2.0).round(),
            (cy - icon / 2.0).round(),
            icon,
            kind,
            color,
        );
        let left = row.x + dip(LEADING_EDGE + PAGE_INFO_BUTTON + 6.0);
        let right = row.right() - dip(16.0);
        match suggestion.secondary() {
            Some(secondary) => {
                let title_cy = row.y + dip(15.0);
                draw_text_fade(
                    pixels,
                    width,
                    height,
                    state.fonts,
                    left,
                    text_baseline(title_cy, OMNIBOX_FONT),
                    OMNIBOX_FONT,
                    p.text,
                    suggestion.primary(),
                    left,
                    right,
                    dip(16.0),
                );
                let url_cy = row.y + dip(33.0);
                draw_text_fade(
                    pixels,
                    width,
                    height,
                    state.fonts,
                    left,
                    text_baseline(url_cy, UI_FONT),
                    UI_FONT,
                    p.text_secondary,
                    &secondary,
                    left,
                    right,
                    dip(16.0),
                );
            }
            None => {
                draw_text_fade(
                    pixels,
                    width,
                    height,
                    state.fonts,
                    left,
                    text_baseline(cy, OMNIBOX_FONT),
                    OMNIBOX_FONT,
                    p.text,
                    suggestion.primary(),
                    left,
                    right,
                    dip(16.0),
                );
            }
        }
    }
}
/// Vertical offset (DIP) of the first result row inside the
/// tab-search panel: top padding, the filter field, and a gap.
const TAB_SEARCH_ROWS_Y: f32 = 48.0;

/// The tabs the tab-search panel lists for `query`: indices into
/// `tabs`, in tab order, whose title or URL contains the query
/// (case-insensitive substring). An empty query lists every tab.
pub fn tab_search_matches(tabs: &[TabPaint], query: &str) -> Vec<usize> {
    let needle = query.trim().to_lowercase();
    tabs.iter()
        .enumerate()
        .filter(|(_, tab)| {
            needle.is_empty()
                || tab.title.to_lowercase().contains(&needle)
                || tab.url.to_lowercase().contains(&needle)
        })
        .map(|(index, _)| index)
        .collect()
}

fn tab_search_rect(state: &State<'_>, anchor: Rect) -> Rect {
    let w = dip(320.0);
    let rows = tab_search_matches(&state.tabs, &state.tab_search_query).len().max(1);
    let y = anchor.bottom() + dip(6.0);
    let natural = dip(TAB_SEARCH_ROWS_Y) + rows as f32 * dip(MENU_ROW) + dip(8.0);
    // The panel never runs past the window's bottom edge: with many
    // tabs the uncapped height is taller than the window, and the
    // lower rows would paint over the page outside the card and be
    // unreachable. Rows past the cap are clipped (see
    // `tab_search_rows_that_fit`); the filter narrows the list, as in
    // Chromium, whose panel is likewise height-capped (it scrolls —
    // scrolling needs a host-owned offset the frame does not have).
    let h = natural.min((state.height - y - dip(8.0)).max(dip(TAB_SEARCH_ROWS_Y) + dip(8.0)));
    Rect { x: anchor.x.min(state.width - w - dip(8.0)).max(dip(8.0)), y, w, h }
}

/// How many result rows fit inside the (possibly height-capped)
/// tab-search panel. The painter and the hit test both clip to this,
/// so a clipped row is neither painted nor clickable.
fn tab_search_rows_that_fit(panel: Rect) -> usize {
    let avail = panel.h - dip(TAB_SEARCH_ROWS_Y) - dip(8.0);
    (avail / dip(MENU_ROW)).floor().max(0.0) as usize
}

/// The filter field at the panel's top: the single geometry source
/// for painting and hit testing (the find bar's pattern).
fn tab_search_input_rect(state: &State<'_>, anchor: Rect) -> Rect {
    let panel = tab_search_rect(state, anchor);
    Rect { x: panel.x + dip(12.0), y: panel.y + dip(8.0), w: panel.w - dip(24.0), h: dip(32.0) }
}

/// The rect of result row `pos` (an index into the filtered list).
fn tab_search_row_rect(state: &State<'_>, anchor: Rect, pos: usize) -> Rect {
    let panel = tab_search_rect(state, anchor);
    Rect { x: panel.x, y: panel.y + dip(TAB_SEARCH_ROWS_Y) + pos as f32 * dip(MENU_ROW), w: panel.w, h: dip(MENU_ROW) }
}

fn paint_tab_search(pixels: &mut [u32], width: u32, height: u32, state: &State<'_>, anchor: Rect) {
    let p = pal();
    let rect = tab_search_rect(state, anchor);
    elevated(pixels, width, height, rect, dip(BUBBLE_RADIUS), p.popup);
    // Filter field: an omnibox-toned pill with a search glyph, the
    // query (or its placeholder), and the caret at the end of the text.
    let input = tab_search_input_rect(state, anchor);
    fill_round(pixels, width, height, input.x, input.y, input.w, input.h, input.h / 2.0, p.omnibox);
    // The filter field holds keyboard focus for as long as the panel
    // is open (both hosts route the panel's keys to it), so it wears
    // the omnibox's focus ring.
    stroke_round(
        pixels,
        width,
        height,
        input.x,
        input.y,
        input.w,
        input.h,
        input.h / 2.0,
        dip(2.0),
        p.primary,
    );
    let icon = dip(16.0);
    icons::blit(
        pixels,
        width,
        height,
        input.x + dip(10.0),
        input.y + (input.h - icon) / 2.0,
        icon,
        Kind::Search,
        p.text_secondary,
    );
    let cy = input.y + input.h / 2.0;
    let text_x = input.x + dip(10.0) + icon + dip(8.0);
    if state.tab_search_query.is_empty() {
        draw_text(
            pixels,
            width,
            height,
            state.fonts,
            text_x,
            text_baseline(cy, UI_FONT),
            UI_FONT,
            p.text_secondary,
            "Search tabs",
        );
        // The caret marks the insertion point even before any typing,
        // matching the caret the non-empty query gets below.
        fill_rect(
            pixels,
            width,
            height,
            text_x,
            input.y + dip(7.0),
            dip(1.5).max(1.0),
            input.h - dip(14.0),
            p.primary,
        );
    } else {
        // The query is clipped to the pill and scrolls to keep the
        // caret visible: it used to be drawn unclipped, so a long
        // filter painted straight past the pill and the panel edge.
        let query_w = text_width(state.fonts, &state.tab_search_query, UI_FONT);
        let clip_right = input.right() - dip(10.0);
        let scroll = caret_scroll(query_w + dip(2.0), clip_right - text_x);
        draw_text_fade(
            pixels,
            width,
            height,
            state.fonts,
            text_x - scroll,
            text_baseline(cy, UI_FONT),
            UI_FONT,
            p.text,
            &state.tab_search_query,
            text_x,
            clip_right,
            dip(8.0),
        );
        let caret_x = text_x - scroll + query_w;
        if caret_x < clip_right {
            fill_rect(pixels, width, height, caret_x, input.y + dip(7.0), dip(1.5).max(1.0), input.h - dip(14.0), p.primary);
        }
    }
    let matches = tab_search_matches(&state.tabs, &state.tab_search_query);
    let visible = tab_search_rows_that_fit(rect);
    if matches.is_empty() {
        if visible >= 1 {
            let row = tab_search_row_rect(state, anchor, 0);
            draw_text(
                pixels,
                width,
                height,
                state.fonts,
                row.x + dip(16.0),
                text_baseline(row.y + row.h / 2.0, MENU_FONT),
                MENU_FONT,
                p.text_secondary,
                "No matching tabs",
            );
        }
        return;
    }
    for (pos, &index) in matches.iter().take(visible).enumerate() {
        let tab = &state.tabs[index];
        let row = tab_search_row_rect(state, anchor, pos);
        if state.tab_search_sel == Some(pos) || row.contains(state.pointer.0, state.pointer.1) {
            fill_rect_alpha(pixels, width, height, row.x, row.y, row.w, row.h, p.ink.0, p.ink.1);
        }
        let cy = row.y + row.h / 2.0;
        let icon = dip(FAVICON);
        if let Some((fw, fh, bytes)) = tab.favicon.as_ref() {
            blit_favicon(pixels, width, height, row.x + dip(16.0), (cy - icon / 2.0).round(), icon, *fw, *fh, bytes);
        } else {
            icons::blit(pixels, width, height, row.x + dip(16.0), (cy - icon / 2.0).round(), icon, Kind::Globe, p.text_secondary);
        }
        if index == state.active {
            fill_round(pixels, width, height, row.x, row.y + dip(6.0), dip(3.0), row.h - dip(12.0), dip(1.5), p.primary);
        }
        let left = row.x + dip(16.0) + icon + dip(12.0);
        draw_text_fade(pixels, width, height, state.fonts, left, text_baseline(cy, MENU_FONT), MENU_FONT, p.text, &tab.title, left, row.right() - dip(16.0), dip(16.0));
    }
}

fn extensions_rect(state: &State<'_>) -> Rect {
    let tools = state_tools(state);
    let w = dip(320.0);
    Rect { x: (tools.extensions.right() - w).min(state.width - w - dip(8.0)).max(dip(8.0)), y: tools.extensions.bottom() + dip(6.0), w, h: dip(100.0) }
}

fn profile_rect(state: &State<'_>) -> Rect {
    let tools = state_tools(state);
    let w = dip(320.0);
    Rect { x: (tools.profile.right() - w).min(state.width - w - dip(8.0)).max(dip(8.0)), y: tools.profile.bottom() + dip(6.0), w, h: dip(196.0) }
}


fn paint_extensions(pixels: &mut [u32], width: u32, height: u32, state: &State<'_>) {
    let p = pal();
    let rect = extensions_rect(state);
    let rect = Rect {
        y: rect.y + popup_dy(state),
        ..rect
    };
    elevated(pixels, width, height, rect, dip(BUBBLE_RADIUS), p.popup);
    draw_text(pixels, width, height, state.fonts, rect.x + dip(20.0), rect.y + dip(32.0), 15.0, p.text, "Extensions");
    draw_text(pixels, width, height, state.fonts, rect.x + dip(20.0), rect.y + dip(58.0), MENU_FONT, p.text_secondary, "No extensions installed");
    draw_text(pixels, width, height, state.fonts, rect.x + dip(20.0), rect.y + dip(82.0), MENU_FONT, p.primary, "Manage extensions");
}

fn paint_profile_card(pixels: &mut [u32], width: u32, height: u32, state: &State<'_>) {
    let p = pal();
    let rect = profile_rect(state);
    let rect = Rect {
        y: rect.y + popup_dy(state),
        ..rect
    };
    elevated(pixels, width, height, rect, dip(BUBBLE_RADIUS), p.popup);
    // Header: tonal band with the generic signed-out avatar.
    let header = Rect { x: rect.x + dip(8.0), y: rect.y + dip(8.0), w: rect.w - dip(16.0), h: dip(104.0) };
    fill_round(pixels, width, height, header.x, header.y, header.w, header.h, dip(8.0), mix(p.tonal, p.popup, 0x80));
    let disc = dip(56.0);
    let cx = header.x + header.w / 2.0;
    let cy = header.y + dip(12.0) + disc / 2.0;
    fill_circle(pixels, width, height, cx, cy, disc / 2.0, p.popup);
    icons::blit(pixels, width, height, (cx - dip(20.0)).round(), (cy - dip(20.0)).round(), dip(40.0), Kind::Avatar, p.text_secondary);
    let name = "Person 1";
    let nw = text_width(state.fonts, name, 14.0);
    draw_text(pixels, width, height, state.fonts, cx - nw / 2.0, header.y + dip(92.0), 14.0, p.text, name);
    let mut y = header.bottom() + dip(8.0);
    for (kind, label) in [(Kind::Settings, "Customize profile"), (Kind::Avatar, "Manage profiles")] {
        let row = Rect { x: rect.x, y, w: rect.w, h: dip(MENU_ROW) };
        if row.contains(state.pointer.0, state.pointer.1) {
            fill_rect_alpha(pixels, width, height, row.x, row.y, row.w, row.h, p.ink.0, p.ink.1);
        }
        let cy = row.y + row.h / 2.0;
        icons::blit(pixels, width, height, row.x + dip(20.0), (cy - dip(10.0)).round(), dip(20.0), kind, p.text_secondary);
        draw_text(pixels, width, height, state.fonts, row.x + dip(56.0), text_baseline(cy, MENU_FONT), MENU_FONT, p.text, label);
        y += dip(MENU_ROW);
    }
}

/// Page-info popup: anchored under the omnibox, left-aligned with it, like
/// Chromium's bubble anchored to the security chip.
fn page_info_rect(state: &State<'_>) -> Rect {
    let tools = state_tools(state);
    let w = dip(360.0);
    let x = tools.address.x.min(state.width - w - dip(8.0)).max(dip(8.0));
    Rect { x, y: tools.address.bottom() + dip(6.0), w, h: dip(112.0) }
}

fn paint_page_info(pixels: &mut [u32], width: u32, height: u32, state: &State<'_>) {
    let p = pal();
    let rect = page_info_rect(state);
    let rect = Rect {
        y: rect.y + popup_dy(state),
        ..rect
    };
    elevated(pixels, width, height, rect, dip(BUBBLE_RADIUS), p.popup);
    let left = rect.x + dip(20.0);
    let right = rect.right() - dip(20.0);
    // Title: the host for web pages, the address itself for internal ones.
    let shown = omnibox_text(&state.omnibox);
    let (host, _) = split_display_url(shown);
    let title = if host.is_empty() { "New Tab" } else { host };
    draw_text_fade(pixels, width, height, state.fonts, left, rect.y + dip(34.0), 15.0, p.text, title, left, right, dip(12.0));
    // Security state, mirroring the chip's three states.
    let cy = rect.y + dip(64.0);
    let icon = dip(LOCATION_ICON);
    let icon_y = (cy - icon / 2.0).round();
    let (label, label_color) = match state.secure {
        Secure::Https => {
            icons::blit(pixels, width, height, left, icon_y, icon, Kind::PageInfo, p.text_secondary);
            ("Connection is secure", p.text)
        }
        Secure::Http => {
            icons::blit(pixels, width, height, left, icon_y, icon, Kind::NotSecure, p.text_secondary);
            ("Connection is not secure", p.text)
        }
        Secure::Internal => {
            crate::brand::blit(pixels, width, height, left, icon_y, icon, icon, crate::brand::mark());
            ("Internal Mithu page", p.text)
        }
    };
    draw_text_fade(pixels, width, height, state.fonts, left + icon + dip(12.0), text_baseline(cy, MENU_FONT), MENU_FONT, label_color, label, left + icon + dip(12.0), right, dip(12.0));
    // The full address, dimmed, under the security line.
    if !shown.is_empty() {
        draw_text_fade(pixels, width, height, state.fonts, left, rect.y + dip(94.0), UI_FONT, p.text_secondary, shown, left, right, dip(12.0));
    }
}

// Downloads bubble: anchored under the toolbar downloads button, like
// the extensions panel is anchored under its own button.

/// Rows the downloads bubble lists at most; the page shows the rest.
const MAX_DOWNLOAD_ROWS: usize = 5;
const DOWNLOADS_W: f32 = 360.0;
const DOWNLOADS_HEADER_H: f32 = 46.0;
const DOWNLOAD_ROW_H: f32 = 56.0;
const DOWNLOADS_FOOTER_H: f32 = 38.0;

/// Indices into `state.downloads` in display order: newest first,
/// capped at [`MAX_DOWNLOAD_ROWS`]. Hit results carry these absolute
/// indices, so hosts index their stored list directly.
fn download_display(state: &State<'_>) -> Vec<usize> {
    let mut indices: Vec<usize> = (0..state.downloads.len()).collect();
    indices.reverse();
    indices.truncate(MAX_DOWNLOAD_ROWS);
    indices
}

fn downloads_rect(state: &State<'_>) -> Rect {
    let tools = state_tools(state);
    let w = dip(DOWNLOADS_W);
    let rows = download_display(state).len() as f32;
    let h = dip(DOWNLOADS_HEADER_H) + rows * dip(DOWNLOAD_ROW_H) + dip(DOWNLOADS_FOOTER_H);
    Rect {
        x: (tools.downloads.right() - w).min(state.width - w - dip(8.0)).max(dip(8.0)),
        y: tools.downloads.bottom() + dip(6.0),
        w,
        h,
    }
}

fn download_row_rect(state: &State<'_>, pos: usize) -> Rect {
    let rect = downloads_rect(state);
    Rect {
        x: rect.x,
        y: rect.y + dip(DOWNLOADS_HEADER_H) + pos as f32 * dip(DOWNLOAD_ROW_H),
        w: rect.w,
        h: dip(DOWNLOAD_ROW_H),
    }
}

fn downloads_footer_rect(state: &State<'_>) -> Rect {
    let rect = downloads_rect(state);
    Rect { x: rect.x, y: rect.bottom() - dip(DOWNLOADS_FOOTER_H), w: rect.w, h: dip(DOWNLOADS_FOOTER_H) }
}

/// A row's action pills, right-aligned in paint order. The single
/// geometry source for the row's buttons, shared by paint and hit.
fn download_action_rects(state: &State<'_>, pos: usize, row: &DownloadRow) -> Vec<(DownloadAction, Rect)> {
    let row_rect = download_row_rect(state, pos);
    let actions = download_actions(row);
    let widths: Vec<f32> = actions
        .iter()
        .map(|action| text_width(state.fonts, action.label(), UI_FONT) + dip(20.0))
        .collect();
    let total: f32 = widths.iter().sum::<f32>() + dip(6.0) * (actions.len().saturating_sub(1)) as f32;
    let mut x = row_rect.right() - dip(16.0) - total;
    let mut cells = Vec::with_capacity(actions.len());
    for (action, w) in actions.iter().zip(widths) {
        cells.push((
            *action,
            Rect { x, y: row_rect.y + (row_rect.h - dip(24.0)) / 2.0, w, h: dip(24.0) },
        ));
        x += w + dip(6.0);
    }
    cells
}

fn paint_downloads(pixels: &mut [u32], width: u32, height: u32, state: &State<'_>) {
    let p = pal();
    // Card, rows, action cells and footer all paint shifted by the
    // entrance slide; their hit rects stay at the resting geometry.
    let dy = popup_dy(state);
    let rect = downloads_rect(state);
    let rect = Rect {
        y: rect.y + dy,
        ..rect
    };
    elevated(pixels, width, height, rect, dip(BUBBLE_RADIUS), p.popup);
    let cy = rect.y + dip(DOWNLOADS_HEADER_H) / 2.0;
    icons::blit(pixels, width, height, rect.x + dip(20.0), (cy - dip(10.0)).round(), dip(20.0), Kind::Download, p.text_secondary);
    draw_text(pixels, width, height, state.fonts, rect.x + dip(52.0), text_baseline(cy, 15.0), 15.0, p.text, "Downloads");
    for (pos, index) in download_display(state).into_iter().enumerate() {
        let row = &state.downloads[index];
        let row_rect = download_row_rect(state, pos);
        let row_rect = Rect {
            y: row_rect.y + dy,
            ..row_rect
        };
        if row_rect.contains(state.pointer.0, state.pointer.1) {
            fill_rect_alpha(pixels, width, height, row_rect.x, row_rect.y, row_rect.w, row_rect.h, p.ink.0, p.ink.1);
        }
        let cells: Vec<(DownloadAction, Rect)> = download_action_rects(state, pos, row)
            .into_iter()
            .map(|(action, cell)| {
                (
                    action,
                    Rect {
                        y: cell.y + dy,
                        ..cell
                    },
                )
            })
            .collect();
        let text_right = cells.first().map(|(_, cell)| cell.x - dip(12.0)).unwrap_or_else(|| row_rect.right() - dip(16.0));
        // A file-type glyph leads the row; the name, status and
        // progress bar all start after it.
        icons::blit(pixels, width, height, (row_rect.x + dip(16.0)).round(), (row_rect.y + dip(11.0)).round(), dip(28.0), download_file_icon(&row.name), p.text_secondary);
        let left = row_rect.x + dip(56.0);
        draw_text_fade(pixels, width, height, state.fonts, left, row_rect.y + dip(24.0), MENU_FONT, p.text, &row.name, left, text_right, dip(12.0));
        draw_text_fade(pixels, width, height, state.fonts, left, row_rect.y + dip(44.0), UI_FONT, p.text_secondary, &row.status_text(), left, text_right, dip(12.0));
        if row.progressing() {
            let bar = Rect { x: left, y: row_rect.bottom() - dip(7.0), w: (row_rect.right() - dip(16.0) - left).max(0.0), h: dip(3.0) };
            fill_round(pixels, width, height, bar.x, bar.y, bar.w, bar.h, bar.h / 2.0, p.divider);
            let filled = match row.progress() {
                Some(fraction) => bar.w * fraction,
                // No total: an indeterminate segment, a third of the track.
                None => bar.w / 3.0,
            };
            if filled > 0.0 {
                fill_round(pixels, width, height, bar.x, bar.y, filled, bar.h, bar.h / 2.0, p.primary);
            }
        }
        for (action, cell) in cells {
            stroke_round(pixels, width, height, cell.x, cell.y, cell.w, cell.h, cell.h / 2.0, dip(1.0), p.divider);
            if cell.contains(state.pointer.0, state.pointer.1) {
                let (ink, alpha) = if state.pressed { p.ink_pressed } else { p.ink };
                fill_round_alpha(pixels, width, height, cell.x, cell.y, cell.w, cell.h, cell.h / 2.0, ink, alpha);
            }
            let label = action.label();
            let tw = text_width(state.fonts, label, UI_FONT);
            draw_text(pixels, width, height, state.fonts, cell.x + (cell.w - tw) / 2.0, text_baseline(cell.y + cell.h / 2.0, UI_FONT), UI_FONT, p.primary, label);
        }
    }
    let footer = downloads_footer_rect(state);
    let footer = Rect {
        y: footer.y + dy,
        ..footer
    };
    fill_rect(pixels, width, height, footer.x, footer.y, footer.w, dip(1.0).max(1.0), p.divider);
    if footer.contains(state.pointer.0, state.pointer.1) {
        fill_rect_alpha(pixels, width, height, footer.x, footer.y, footer.w, footer.h, p.ink.0, p.ink.1);
    }
    draw_text(pixels, width, height, state.fonts, footer.x + dip(20.0), text_baseline(footer.y + footer.h / 2.0, MENU_FONT), MENU_FONT, p.primary, "See all downloads");
}

// Bookmark editor bubble: anchored under the omnibox, right-aligned
// with it — the mirror of the page-info bubble at the other end.

fn bookmark_editor_rect(state: &State<'_>) -> Rect {
    let tools = state_tools(state);
    let w = dip(320.0);
    let x = (tools.address.right() - w).min(state.width - w - dip(8.0)).max(dip(8.0));
    Rect { x, y: tools.address.bottom() + dip(6.0), w, h: dip(190.0) }
}

fn bookmark_editor_field(state: &State<'_>) -> Rect {
    let rect = bookmark_editor_rect(state);
    Rect { x: rect.x + dip(16.0), y: rect.y + dip(48.0), w: rect.w - dip(32.0), h: dip(36.0) }
}

/// The editor's Remove (left) and Done (right) buttons.
fn bookmark_editor_buttons(state: &State<'_>) -> (Rect, Rect) {
    let rect = bookmark_editor_rect(state);
    let y = rect.bottom() - dip(48.0);
    let done_w = text_width(state.fonts, "Done", UI_FONT) + dip(28.0);
    let remove_w = text_width(state.fonts, "Remove", UI_FONT) + dip(28.0);
    let done = Rect { x: rect.right() - dip(16.0) - done_w, y, w: done_w, h: dip(32.0) };
    let remove = Rect { x: rect.x + dip(16.0), y, w: remove_w, h: dip(32.0) };
    (remove, done)
}

fn paint_bookmark_editor(pixels: &mut [u32], width: u32, height: u32, state: &State<'_>) {
    let Some(editor) = &state.bookmark_editor else { return };
    let p = pal();
    // Card, field and buttons all paint shifted by the entrance
    // slide; their hit rects stay at the resting geometry.
    let dy = popup_dy(state);
    let rect = bookmark_editor_rect(state);
    let rect = Rect {
        y: rect.y + dy,
        ..rect
    };
    elevated(pixels, width, height, rect, dip(BUBBLE_RADIUS), p.popup);
    let left = rect.x + dip(16.0);
    draw_text(pixels, width, height, state.fonts, left, rect.y + dip(32.0), 15.0, p.text, editor.title());
    // Name field, drawn like the omnibox: container fill, text, caret.
    // The open editor's field is the keyboard focus (both hosts route
    // keys to it), so its outline is the focus ring, not the hairline
    // an unfocused field would get.
    let field = bookmark_editor_field(state);
    let field = Rect {
        y: field.y + dy,
        ..field
    };
    fill_round(pixels, width, height, field.x, field.y, field.w, field.h, dip(8.0), p.omnibox);
    stroke_round(
        pixels,
        width,
        height,
        field.x,
        field.y,
        field.w,
        field.h,
        dip(8.0),
        dip(2.0),
        p.primary,
    );
    let cy = field.y + field.h / 2.0;
    let text_left = field.x + dip(10.0);
    let text_right = field.right() - dip(10.0);
    // The name scrolls to keep its caret visible, like the omnibox:
    // a long page title used to push the caret past the field's edge.
    let caret_text: String = editor.name.chars().take(editor.cursor).collect();
    let caret_w = text_width(state.fonts, &caret_text, MENU_FONT);
    let scroll = caret_scroll(caret_w + dip(2.0), text_right - text_left);
    draw_text_fade(pixels, width, height, state.fonts, text_left - scroll, text_baseline(cy, MENU_FONT), MENU_FONT, p.text, &editor.name, text_left, text_right, dip(8.0));
    let caret = text_left - scroll + caret_w;
    if caret >= text_left && caret < text_right {
        fill_rect(pixels, width, height, caret.round(), (cy - dip(9.0)).round(), dip(1.0).max(1.0), dip(18.0), p.text);
    }
    // Folder row: the folder is a label in this build, not a picker.
    let folder_y = field.bottom() + dip(26.0);
    icons::blit(pixels, width, height, left, (folder_y - dip(8.0)).round(), dip(16.0), Kind::Folder, p.text_secondary);
    draw_text(pixels, width, height, state.fonts, left + dip(24.0), text_baseline(folder_y, MENU_FONT), MENU_FONT, p.text_secondary, "Folder");
    let folder_left = left + dip(76.0);
    draw_text_fade(pixels, width, height, state.fonts, folder_left, text_baseline(folder_y, MENU_FONT), MENU_FONT, p.text, &editor.folder, folder_left, rect.right() - dip(16.0), dip(8.0));
    let (remove, done) = bookmark_editor_buttons(state);
    let remove = Rect {
        y: remove.y + dy,
        ..remove
    };
    let done = Rect {
        y: done.y + dy,
        ..done
    };
    let on_primary = if state.dark { rgb(0x06, 0x2E, 0x6F) } else { rgb(0xFF, 0xFF, 0xFF) };
    for (cell, label, filled) in [(remove, "Remove", false), (done, "Done", true)] {
        if filled {
            fill_round(pixels, width, height, cell.x, cell.y, cell.w, cell.h, cell.h / 2.0, p.primary);
        } else {
            stroke_round(pixels, width, height, cell.x, cell.y, cell.w, cell.h, cell.h / 2.0, dip(1.0), p.divider);
            if cell.contains(state.pointer.0, state.pointer.1) {
                let (ink, alpha) = if state.pressed { p.ink_pressed } else { p.ink };
                fill_round_alpha(pixels, width, height, cell.x, cell.y, cell.w, cell.h, cell.h / 2.0, ink, alpha);
            }
        }
        let tw = text_width(state.fonts, label, UI_FONT);
        let color = if filled { on_primary } else { p.primary };
        draw_text(pixels, width, height, state.fonts, cell.x + (cell.w - tw) / 2.0, text_baseline(cell.y + cell.h / 2.0, UI_FONT), UI_FONT, color, label);
    }
}

// Zoom bubble: the transient card Chromium shows on a zoom change,
// anchored under the omnibox's right end.

fn zoom_bubble_rect(state: &State<'_>) -> Rect {
    let tools = state_tools(state);
    let w = dip(248.0);
    let x = (tools.address.right() - w).min(state.width - w - dip(8.0)).max(dip(8.0));
    Rect { x, y: tools.address.bottom() + dip(6.0), w, h: dip(48.0) }
}

/// The bubble's minus, plus, and reset cells, in hit order.
fn zoom_bubble_cells(state: &State<'_>) -> [Rect; 3] {
    let rect = zoom_bubble_rect(state);
    let y = rect.y + dip(10.0);
    let minus = Rect { x: rect.x + dip(12.0), y, w: dip(28.0), h: dip(28.0) };
    let plus = Rect { x: minus.right() + dip(52.0), y, w: dip(28.0), h: dip(28.0) };
    let reset = Rect { x: rect.right() - dip(12.0) - dip(52.0), y, w: dip(52.0), h: dip(28.0) };
    [minus, plus, reset]
}

fn paint_zoom_bubble(pixels: &mut [u32], width: u32, height: u32, state: &State<'_>) {
    let Some(factor) = state.zoom_bubble else { return };
    let p = pal();
    let rect = zoom_bubble_rect(state);
    elevated(pixels, width, height, rect, dip(BUBBLE_RADIUS), p.popup);
    let cells = zoom_bubble_cells(state);
    let cy = rect.y + rect.h / 2.0;
    for (cell, glyph) in [(cells[0], "\u{2212}"), (cells[1], "+")] {
        let b = Rect { x: cell.x + dip(2.0), y: cell.y + dip(1.0), w: cell.w - dip(4.0), h: cell.h - dip(2.0) };
        stroke_round(pixels, width, height, b.x, b.y, b.w, b.h, dip(6.0), dip(1.0), p.divider);
        if cell.contains(state.pointer.0, state.pointer.1) {
            let (ink, alpha) = if state.pressed { p.ink_pressed } else { p.ink };
            fill_round_alpha(pixels, width, height, b.x, b.y, b.w, b.h, dip(6.0), ink, alpha);
        }
        let tw = text_width(state.fonts, glyph, UI_FONT);
        draw_text(pixels, width, height, state.fonts, cell.x + (cell.w - tw) / 2.0, text_baseline(cy, UI_FONT), UI_FONT, p.text, glyph);
    }
    let percent = zoom_percent(factor);
    let pw = text_width(state.fonts, &percent, UI_FONT);
    let mid = (cells[0].right() + cells[1].x) / 2.0;
    draw_text(pixels, width, height, state.fonts, mid - pw / 2.0, text_baseline(cy, UI_FONT), UI_FONT, p.text, &percent);
    let reset = cells[2];
    if reset.contains(state.pointer.0, state.pointer.1) {
        let (ink, alpha) = if state.pressed { p.ink_pressed } else { p.ink };
        fill_round_alpha(pixels, width, height, reset.x, reset.y, reset.w, reset.h, dip(6.0), ink, alpha);
    }
    let tw = text_width(state.fonts, "Reset", UI_FONT);
    draw_text(pixels, width, height, state.fonts, reset.x + (reset.w - tw) / 2.0, text_baseline(cy, UI_FONT), UI_FONT, p.primary, "Reset");
}

// Delete-browsing-data dialog: a centered modal card. The range rows
// and type rows stack from the top; the buttons sit at the bottom.
// Every sub-rect derives from `clear_data_rect` alone, so paint and
// hit-testing share the layout.

const CLEAR_W: f32 = 360.0;
const CLEAR_TITLE_H: f32 = 52.0;
const CLEAR_CAPTION_H: f32 = 20.0;
const CLEAR_RANGE_H: f32 = 30.0;
const CLEAR_TYPE_H: f32 = 40.0;
const CLEAR_BUTTONS_H: f32 = 56.0;

fn clear_data_rect(state: &State<'_>) -> Rect {
    let w = dip(CLEAR_W);
    let h = dip(CLEAR_TITLE_H)
        + dip(CLEAR_CAPTION_H)
        + CLEAR_RANGES.len() as f32 * dip(CLEAR_RANGE_H)
        + dip(10.0)
        + CLEAR_TYPES.len() as f32 * dip(CLEAR_TYPE_H)
        + dip(CLEAR_BUTTONS_H);
    let x = ((state.width - w) / 2.0).max(dip(8.0));
    // Centered, but never hanging off the bottom edge: in a window
    // shorter than ~500 DIP the centered card's buttons used to paint
    // past the window (and be unclickable). The card rises over the
    // toolbar instead — it is a modal, and Chromium centers its
    // dialogs over the whole window the same way.
    let y = ((state.height - h) / 2.0)
        .max(content_chrome(state) + dip(8.0))
        .min((state.height - h - dip(8.0)).max(dip(8.0)));
    Rect { x, y, w, h }
}

fn clear_range_rect(rect: Rect, index: usize) -> Rect {
    Rect {
        x: rect.x + dip(8.0),
        y: rect.y + dip(CLEAR_TITLE_H) + dip(CLEAR_CAPTION_H) + index as f32 * dip(CLEAR_RANGE_H),
        w: rect.w - dip(16.0),
        h: dip(CLEAR_RANGE_H),
    }
}

fn clear_type_top(rect: Rect) -> f32 {
    rect.y + dip(CLEAR_TITLE_H) + dip(CLEAR_CAPTION_H) + CLEAR_RANGES.len() as f32 * dip(CLEAR_RANGE_H) + dip(10.0)
}

fn clear_type_rect(rect: Rect, index: usize) -> Rect {
    Rect {
        x: rect.x + dip(8.0),
        y: clear_type_top(rect) + index as f32 * dip(CLEAR_TYPE_H),
        w: rect.w - dip(16.0),
        h: dip(CLEAR_TYPE_H),
    }
}

fn clear_button_rects(rect: Rect) -> (Rect, Rect) {
    let y = rect.bottom() - dip(CLEAR_BUTTONS_H) + dip(12.0);
    let confirm = Rect { x: rect.right() - dip(16.0) - dip(104.0), y, w: dip(104.0), h: dip(32.0) };
    let cancel = Rect { x: confirm.x - dip(8.0) - dip(80.0), y, w: dip(80.0), h: dip(32.0) };
    (cancel, confirm)
}

fn paint_clear_data(pixels: &mut [u32], width: u32, height: u32, state: &State<'_>) {
    let Some(clear) = state.clear_data else { return };
    let p = pal();
    let rect = clear_data_rect(state);
    elevated(pixels, width, height, rect, dip(BUBBLE_RADIUS), p.popup);
    let left = rect.x + dip(20.0);
    draw_text(pixels, width, height, state.fonts, left, rect.y + dip(34.0), 15.0, p.text, "Delete browsing data");
    let caption_y = rect.y + dip(CLEAR_TITLE_H) + dip(14.0);
    draw_text(pixels, width, height, state.fonts, left, caption_y, UI_FONT, p.text_secondary, "Time range");
    for (index, (label, _)) in CLEAR_RANGES.iter().enumerate() {
        let row = clear_range_rect(rect, index);
        if row.contains(state.pointer.0, state.pointer.1) {
            fill_rect_alpha(pixels, width, height, row.x, row.y, row.w, row.h, p.ink.0, p.ink.1);
        }
        let (cx, cy) = (row.x + dip(14.0), row.y + row.h / 2.0);
        stroke_circle(pixels, width, height, cx, cy, dip(7.0), dip(1.5), p.text_secondary);
        if clear.range == index {
            fill_circle(pixels, width, height, cx, cy, dip(3.5), p.primary);
            stroke_circle(pixels, width, height, cx, cy, dip(7.0), dip(1.5), p.primary);
        }
        draw_text(pixels, width, height, state.fonts, row.x + dip(32.0), text_baseline(cy, MENU_FONT), MENU_FONT, p.text, label);
    }
    let type_top = clear_type_top(rect);
    fill_rect(pixels, width, height, rect.x + dip(20.0), type_top - dip(6.0), rect.w - dip(40.0), dip(1.0).max(1.0), p.divider);
    for (index, (label, _, sub)) in CLEAR_TYPES.iter().enumerate() {
        let row = clear_type_rect(rect, index);
        if row.contains(state.pointer.0, state.pointer.1) {
            fill_rect_alpha(pixels, width, height, row.x, row.y, row.w, row.h, p.ink.0, p.ink.1);
        }
        let box_rect = Rect { x: row.x + dip(5.0), y: row.y + dip(4.0), w: dip(18.0), h: dip(18.0) };
        if clear.selected(index) {
            fill_round(pixels, width, height, box_rect.x, box_rect.y, box_rect.w, box_rect.h, dip(4.0), p.primary);
            let (bx, by) = (box_rect.x, box_rect.y);
            let mut check = PathBuilder::new();
            check.move_to(bx + dip(4.0), by + dip(9.0));
            check.line_to(bx + dip(8.0), by + dip(13.0));
            check.line_to(bx + dip(14.0), by + dip(5.0));
            stroke_path(pixels, width, height, check, dip(2.0), if state.dark { rgb(0x06, 0x2E, 0x6F) } else { rgb(0xFF, 0xFF, 0xFF) });
        } else {
            stroke_round(pixels, width, height, box_rect.x, box_rect.y, box_rect.w, box_rect.h, dip(4.0), dip(1.5), p.text_secondary);
        }
        draw_text(pixels, width, height, state.fonts, row.x + dip(32.0), row.y + dip(17.0), MENU_FONT, p.text, label);
        draw_text(pixels, width, height, state.fonts, row.x + dip(32.0), row.y + dip(33.0), UI_FONT, p.text_secondary, sub);
    }
    let (cancel, confirm) = clear_button_rects(rect);
    let on_primary = if state.dark { rgb(0x06, 0x2E, 0x6F) } else { rgb(0xFF, 0xFF, 0xFF) };
    stroke_round(pixels, width, height, cancel.x, cancel.y, cancel.w, cancel.h, cancel.h / 2.0, dip(1.0), p.divider);
    if cancel.contains(state.pointer.0, state.pointer.1) {
        let (ink, alpha) = if state.pressed { p.ink_pressed } else { p.ink };
        fill_round_alpha(pixels, width, height, cancel.x, cancel.y, cancel.w, cancel.h, cancel.h / 2.0, ink, alpha);
    }
    let tw = text_width(state.fonts, "Cancel", UI_FONT);
    draw_text(pixels, width, height, state.fonts, cancel.x + (cancel.w - tw) / 2.0, text_baseline(cancel.y + cancel.h / 2.0, UI_FONT), UI_FONT, p.primary, "Cancel");
    if clear.any_selected() {
        fill_round(pixels, width, height, confirm.x, confirm.y, confirm.w, confirm.h, confirm.h / 2.0, p.primary);
        let tw = text_width(state.fonts, "Clear data", UI_FONT);
        draw_text(pixels, width, height, state.fonts, confirm.x + (confirm.w - tw) / 2.0, text_baseline(confirm.y + confirm.h / 2.0, UI_FONT), UI_FONT, on_primary, "Clear data");
    } else {
        fill_round(pixels, width, height, confirm.x, confirm.y, confirm.w, confirm.h, confirm.h / 2.0, p.tonal);
        let tw = text_width(state.fonts, "Clear data", UI_FONT);
        draw_text(pixels, width, height, state.fonts, confirm.x + (confirm.w - tw) / 2.0, text_baseline(confirm.y + confirm.h / 2.0, UI_FONT), UI_FONT, p.text_secondary, "Clear data");
    }
}

fn paint_menu(pixels: &mut [u32], width: u32, height: u32, state: &State<'_>, popup: Popup) {
    let p = pal();
    // Painted at the resting rect plus the entrance slide; menu_hit
    // keeps using menu_rect itself, so rows are live at their final
    // place from the first frame.
    let rect = menu_rect(state, popup);
    let rect = Rect {
        y: rect.y + popup_dy(state),
        ..rect
    };
    elevated(pixels, width, height, rect, dip(MENU_RADIUS), p.popup);
    let mut y = rect.y + dip(8.0);
    for (index, label) in state.menu_labels.iter().enumerate() {
        let row_h = if label.is_empty() { dip(MENU_SEP) } else { dip(MENU_ROW) };
        let row = Rect { x: rect.x, y, w: rect.w, h: row_h };
        if label.is_empty() {
            fill_rect(pixels, width, height, rect.x, y + (row_h / 2.0).floor(), rect.w, dip(1.0).max(1.0), p.divider);
        } else {
            let hot = row.contains(state.pointer.0, state.pointer.1) || state.submenu_at == Some(index);
            if hot {
                fill_rect_alpha(pixels, width, height, row.x, row.y, row.w, row.h, p.ink.0, p.ink.1);
            }
            let (title, shortcut) = label.split_once('\t').unwrap_or((label.as_str(), ""));
            let submenu = title.ends_with('\u{203a}');
            let title = title.trim_end_matches('\u{203a}').trim_end();
            let cy = row.y + row.h / 2.0;
            let icon = dip(TOOLBAR_ICON);
            if let Some(kind) = menu_icon(title) {
                icons::blit(pixels, width, height, row.x + dip(16.0), (cy - icon / 2.0).round(), icon, kind, p.text_secondary);
            }
            // The label fades before it can run under the shortcut,
            // the submenu chevron or the Zoom controls — labels are
            // host-fed (bookmark and history titles), so they can be
            // arbitrarily long.
            let title_right = if title == "Zoom" {
                row.right() - dip(164.0) - dip(8.0)
            } else if submenu {
                row.right() - dip(36.0)
            } else if !shortcut.is_empty() {
                row.right() - dip(16.0) - text_width(state.fonts, shortcut, UI_FONT) - dip(8.0)
            } else {
                row.right() - dip(16.0)
            };
            draw_text_fade(pixels, width, height, state.fonts, row.x + dip(52.0), text_baseline(cy, MENU_FONT), MENU_FONT, p.text, title, row.x + dip(52.0), title_right, dip(12.0));
            if title == "Zoom" {
                paint_zoom_controls(pixels, width, height, state, row, shortcut);
            } else if submenu {
                chevron(pixels, width, height, Rect { x: row.right() - dip(36.0), y: row.y, w: dip(20.0), h: row.h }, Dir::Right, p.text_secondary);
            } else if !shortcut.is_empty() {
                let sw = text_width(state.fonts, shortcut, UI_FONT);
                draw_text(pixels, width, height, state.fonts, row.right() - dip(16.0) - sw, text_baseline(cy, UI_FONT), UI_FONT, p.text_secondary, shortcut);
            }
        }
        y += row_h;
    }
    if let Some(anchor) = state.submenu_at {
        if !state.submenu_labels.is_empty() {
            paint_submenu(pixels, width, height, state, rect, anchor);
        }
    }
}

fn paint_zoom_controls(pixels: &mut [u32], width: u32, height: u32, state: &State<'_>, row: Rect, percent: &str) {
    let p = pal();
    let buttons = ["\u{2212}", percent, "+", ""];
    let mut x = row.right() - dip(164.0);
    let cy = row.y + row.h / 2.0;
    for (index, label) in buttons.iter().enumerate() {
        let w = if index == 1 { dip(52.0) } else { dip(28.0) };
        let cell = Rect { x, y: row.y + dip(2.0), w, h: row.h - dip(4.0) };
        if index != 1 {
            let b = Rect { x: cell.x + dip(2.0), y: cell.y + dip(1.0), w: cell.w - dip(4.0), h: cell.h - dip(2.0) };
            stroke_round(pixels, width, height, b.x, b.y, b.w, b.h, dip(6.0), dip(1.0), p.divider);
            if cell.contains(state.pointer.0, state.pointer.1) {
                let (ink, alpha) = if state.pressed { p.ink_pressed } else { p.ink };
                fill_round_alpha(pixels, width, height, b.x, b.y, b.w, b.h, dip(6.0), ink, alpha);
            }
        }
        if index == 3 {
            // The fullscreen toggle is the Lucide expand glyph, not a
            // font symbol: U+26F6 is missing from many text fonts and
            // rendered as tofu or nothing.
            centered_icon(pixels, width, height, cell, Kind::Fullscreen, dip(16.0), p.text);
        } else {
            let tw = text_width(state.fonts, label, UI_FONT);
            draw_text(pixels, width, height, state.fonts, cell.x + (cell.w - tw) / 2.0, text_baseline(cy, UI_FONT), UI_FONT, p.text, label);
        }
        x += w;
    }
}

/// The download row's file-type glyph, chosen by the file name's
/// extension (case-insensitive); anything unrecognised gets the
/// generic file glyph, as in Chromium's downloads UI.
fn download_file_icon(name: &str) -> Kind {
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "bmp" | "ico" | "avif" => Kind::FileImage,
        "mp4" | "webm" | "mkv" | "mov" | "avi" => Kind::FileVideo,
        "mp3" | "wav" | "ogg" | "flac" | "m4a" | "opus" => Kind::FileAudio,
        "zip" | "tar" | "gz" | "bz2" | "xz" | "7z" | "rar" | "tgz" => Kind::FileArchive,
        "pdf" | "txt" | "md" | "log" | "doc" | "docx" | "odt" | "rtf" => Kind::FileText,
        _ => Kind::File,
    }
}

fn paint_submenu(pixels: &mut [u32], width: u32, height: u32, state: &State<'_>, parent: Rect, anchor: usize) {
    let p = pal();
    let sub = submenu_rect(state, parent, anchor);
    elevated(pixels, width, height, sub, dip(MENU_RADIUS), p.popup);
    let mut y = sub.y + dip(8.0);
    for label in &state.submenu_labels {
        let row_h = if label.is_empty() { dip(MENU_SEP) } else { dip(MENU_ROW) };
        let row = Rect { x: sub.x, y, w: sub.w, h: row_h };
        if label.is_empty() {
            fill_rect(pixels, width, height, sub.x, y + (row_h / 2.0).floor(), sub.w, dip(1.0).max(1.0), p.divider);
        } else {
            if row.contains(state.pointer.0, state.pointer.1) {
                fill_rect_alpha(pixels, width, height, row.x, row.y, row.w, row.h, p.ink.0, p.ink.1);
            }
            let (title, shortcut) = label.split_once('\t').unwrap_or((label.as_str(), ""));
            let cy = row.y + row.h / 2.0;
            // Submenu labels carry arbitrary page titles (History,
            // Bookmarks): fade the label before it runs under the
            // shortcut or past the card's edge.
            let title_right = if shortcut.is_empty() {
                row.right() - dip(16.0)
            } else {
                row.right() - dip(16.0) - text_width(state.fonts, shortcut, UI_FONT) - dip(8.0)
            };
            draw_text_fade(pixels, width, height, state.fonts, row.x + dip(16.0), text_baseline(cy, MENU_FONT), MENU_FONT, p.text, title, row.x + dip(16.0), title_right, dip(12.0));
            if !shortcut.is_empty() {
                let sw = text_width(state.fonts, shortcut, UI_FONT);
                draw_text(pixels, width, height, state.fonts, row.right() - dip(16.0) - sw, text_baseline(cy, UI_FONT), UI_FONT, p.text_secondary, shortcut);
            }
        }
        y += row_h;
    }
}

fn submenu_rect(state: &State<'_>, parent: Rect, anchor: usize) -> Rect {
    let w = dip(280.0);
    let h = menu_block_height(&state.submenu_labels);
    let mut y = parent.y + row_offset(&state.menu_labels, anchor);
    // A submenu summoned from a low parent row (Help sits near the
    // app menu's bottom) would run off the window's bottom edge;
    // shift it up to fit, as Chromium flips submenus vertically.
    let max_y = (state.height - h - dip(8.0)).max(dip(TAB_H));
    if y > max_y {
        y = max_y;
    }
    let x = if parent.x > w + dip(8.0) { parent.x - w + dip(4.0) } else { parent.right() - dip(4.0) };
    Rect { x, y, w, h }
}

fn menu_block_height(labels: &[String]) -> f32 {
    let mut h = dip(16.0);
    if labels.is_empty() {
        return h + dip(MENU_ROW);
    }
    for label in labels {
        h += if label.is_empty() { dip(MENU_SEP) } else { dip(MENU_ROW) };
    }
    h
}

fn menu_hit(state: &State<'_>, x: f32, y: f32) -> Option<Hit> {
    let rect = menu_rect(state, state.menu?);
    if let Some(anchor) = state.submenu_at {
        if !state.submenu_labels.is_empty() {
            let sub = submenu_rect(state, rect, anchor);
            if sub.contains(x, y) {
                return menu_index_at(&state.submenu_labels, y - sub.y).map(Hit::SubmenuItem).or(Some(Hit::Panel));
            }
        }
    }
    if !rect.contains(x, y) {
        return None;
    }
    let index = menu_index_at(&state.menu_labels, y - rect.y)?;
    let label = state.menu_labels.get(index).map(String::as_str).unwrap_or("");
    let (title, _) = label.split_once('\t').unwrap_or((label, ""));
    if title == "Zoom" {
        let mut cursor = rect.right() - dip(164.0);
        let widths = [dip(28.0), dip(52.0), dip(28.0), dip(28.0)];
        // The percentage cell is a painted label, not a button (the
        // painter gives it no border): it must stay inert here too,
        // not fall into the Zoom(0) reset the bubble's Reset cell uses.
        let kinds = [Some(-1), None, Some(1), Some(2)];
        for (width, kind) in widths.into_iter().zip(kinds) {
            if x >= cursor && x < cursor + width {
                return Some(match kind {
                    Some(kind) => Hit::Zoom(kind),
                    None => Hit::Panel,
                });
            }
            cursor += width;
        }
        return Some(Hit::Panel);
    }
    Some(Hit::MenuItem(index))
}

fn row_offset(labels: &[String], index: usize) -> f32 {
    let mut y = 0.0;
    for label in labels.iter().take(index) {
        y += if label.is_empty() { dip(MENU_SEP) } else { dip(MENU_ROW) };
    }
    y
}

fn menu_index_at(labels: &[String], dy: f32) -> Option<usize> {
    let mut y = dip(8.0);
    for (index, label) in labels.iter().enumerate() {
        let row_h = if label.is_empty() { dip(MENU_SEP) } else { dip(MENU_ROW) };
        if dy >= y && dy < y + row_h && !label.is_empty() {
            return Some(index);
        }
        y += row_h;
    }
    None
}

fn menu_icon(label: &str) -> Option<Kind> {
    Some(match label {
        "New tab" => Kind::NewTabPage,
        "New window" => Kind::NewWindow,
        "New private window" => Kind::PrivateWindow,
        "Passwords and autofill" => Kind::Key,
        "Tab groups" => Kind::TabGroups,
        "Delete browsing data" => Kind::Trash,
        "Print" => Kind::Print,
        "Translate" => Kind::Translate,
        "Save and share" => Kind::Share,
        "Help" => Kind::Help,
        "History" => Kind::History,
        "Downloads" => Kind::Download,
        "Settings" => Kind::Settings,
        "Bookmarks" | "Bookmarks and lists" | "Bookmark this page" | "Bookmark this tab" => Kind::Star,
        "Extensions" => Kind::Extensions,
        "Find" | "Find\u{2026}" | "Find and edit" => Kind::Search,
        "Back" => Kind::Back,
        "Forward" => Kind::Forward,
        "Reload" => Kind::Reload,
        _ => return None,
    })
}

fn menu_rect(state: &State<'_>, popup: Popup) -> Rect {
    let w = dip(336.0);
    let h = menu_block_height(&state.menu_labels);
    match popup {
        Popup::App => {
            let tools = state_tools(state);
            let mut y = tools.menu.bottom() + dip(2.0);
            // The full app menu is ~690 DIP tall: in a shorter window
            // its bottom rows (Settings, Exit) would paint off-screen
            // and be unreachable. Shift the card up so it fits, the
            // way the context menu below clamps its origin. (Chromium
            // caps the height and scrolls instead; scrolling needs a
            // host-owned offset the frame does not have.)
            if y + h > state.height - dip(8.0) {
                y = (state.height - dip(8.0) - h).max(dip(8.0));
            }
            Rect { x: (tools.menu.right() - w).max(dip(8.0)), y, w, h }
        }
        Popup::Context => Rect {
            x: state.pointer.0.min(state.width - w - dip(8.0)).max(dip(8.0)),
            y: state.pointer.1.min(state.height - h - dip(8.0)).max(dip(TAB_H)),
            w,
            h,
        },
    }
}

fn paint_status(pixels: &mut [u32], width: u32, height: u32, state: &State<'_>) {
    let p = pal();
    let text = if !state.link_status.is_empty() {
        state.link_status.as_str()
    } else if state.loading {
        "Waiting for response\u{2026}"
    } else {
        return;
    };
    // StatusBubbleViews: bottom-left, only the top-right corner rounded.
    let text_w = text_width(state.fonts, text, UI_FONT).min(state.width / 3.0);
    let h = dip(26.0);
    let bubble = Rect { x: 0.0, y: state.height - h, w: (text_w + dip(16.0)).round(), h };
    shadow(pixels, width, height, bubble, dip(4.0));
    if let Some(path) = rrect4(bubble.x, bubble.y, bubble.w, bubble.h, 0.0, dip(4.0), 0.0, 0.0) {
        fill_path(pixels, width, height, &path, p.popup, 255);
    }
    let cy = bubble.y + bubble.h / 2.0;
    draw_text_fade(pixels, width, height, state.fonts, bubble.x + dip(8.0), text_baseline(cy, UI_FONT), UI_FONT, p.text_secondary, text, bubble.x + dip(8.0), bubble.right() - dip(4.0), dip(14.0));
}

fn tip(pixels: &mut [u32], width: u32, height: u32, state: &State<'_>, anchor: Rect, label: &str) {
    if state.pressed || !anchor.contains(state.pointer.0, state.pointer.1) {
        return;
    }
    let p = pal();
    let text_w = text_width(state.fonts, label, UI_FONT);
    let bubble_w = (text_w + dip(16.0)).round();
    let bubble_h = dip(24.0);
    let x = (anchor.x + anchor.w / 2.0 - bubble_w / 2.0).clamp(dip(4.0), (state.width - bubble_w - dip(4.0)).max(dip(4.0))).round();
    let y = anchor.bottom() + dip(8.0);
    fill_round(pixels, width, height, x, y, bubble_w, bubble_h, dip(4.0), p.tooltip);
    draw_text(pixels, width, height, state.fonts, x + dip(8.0), text_baseline(y + bubble_h / 2.0, UI_FONT), UI_FONT, p.tooltip_text, label);
}

fn omnibox_text(url: &str) -> &str {
    match url {
        "" | "about:blank" | "about:newtab" | "about:mithu" | "about:home" => "",
        other => other,
    }
}

// Overlays: tab group editor and permission prompt.

fn group_card(state: &State<'_>) -> Rect {
    let below_prompt = if state.permission_prompt.is_empty() { 0.0 } else { dip(56.0) };
    Rect { x: dip(16.0), y: content_chrome(state) + dip(8.0) + below_prompt, w: dip(296.0), h: dip(140.0) }
}

fn group_button(card: Rect, index: u8) -> Rect {
    let w = dip(84.0);
    Rect { x: card.x + dip(12.0) + index as f32 * (w + dip(6.0)), y: card.y + card.h - dip(44.0), w, h: dip(32.0) }
}

fn group_dots(card: Rect) -> Vec<Rect> {
    (0..8)
        .map(|index| Rect { x: card.x + dip(16.0) + index as f32 * dip(33.0), y: card.y + dip(44.0), w: dip(24.0), h: dip(24.0) })
        .collect()
}

fn paint_group_editor(pixels: &mut [u32], width: u32, height: u32, state: &State<'_>) {
    let p = pal();
    let card = group_card(state);
    let card = Rect {
        y: card.y + popup_dy(state),
        ..card
    };
    elevated(pixels, width, height, card, dip(BUBBLE_RADIUS), p.popup);
    draw_text(pixels, width, height, state.fonts, card.x + dip(16.0), card.y + dip(28.0), 14.0, p.text, "Tab group");
    for (index, dot) in group_dots(card).iter().enumerate() {
        let (cx, cy) = dot.center();
        fill_circle(pixels, width, height, cx, cy, dip(9.0), GROUP_COLOR[index]);
        if dot.contains(state.pointer.0, state.pointer.1) {
            stroke_circle(pixels, width, height, cx, cy, dip(12.0), dip(2.0), GROUP_COLOR[index]);
        }
    }
    for (index, label) in ["Collapse", "Ungroup", "Close group"].iter().enumerate() {
        let b = group_button(card, index as u8);
        stroke_round(pixels, width, height, b.x, b.y, b.w, b.h, b.h / 2.0, dip(1.0), p.divider);
        if b.contains(state.pointer.0, state.pointer.1) {
            let (ink, alpha) = if state.pressed { p.ink_pressed } else { p.ink };
            fill_round_alpha(pixels, width, height, b.x, b.y, b.w, b.h, b.h / 2.0, ink, alpha);
        }
        let tw = text_width(state.fonts, label, UI_FONT);
        draw_text(pixels, width, height, state.fonts, b.x + (b.w - tw) / 2.0, text_baseline(b.y + b.h / 2.0, UI_FONT), UI_FONT, p.primary, label);
    }
}

fn permission_bar(state: &State<'_>) -> Rect {
    let tools = state_tools(state);
    // Wide enough for the prompt, Block and Allow, like Chrome's permission bubble.
    let text = text_width(state.fonts, state.permission_prompt, MENU_FONT);
    let wanted = (dip(16.0) + text + dip(8.0) + dip(72.0) * 2.0 + dip(20.0) + dip(12.0)).ceil();
    let w = wanted.max(dip(420.0)).min(state.width - tools.address.x - dip(8.0)).max(dip(240.0));
    Rect { x: tools.address.x, y: content_chrome(state) + dip(4.0), w, h: dip(48.0) }
}

fn permission_button(bar: Rect, allow: bool) -> Rect {
    let w = dip(72.0);
    Rect {
        x: if allow { bar.right() - dip(12.0) - w } else { bar.right() - dip(20.0) - w * 2.0 },
        y: bar.y + dip(8.0),
        w,
        h: dip(32.0),
    }
}

fn paint_permission(pixels: &mut [u32], width: u32, height: u32, state: &State<'_>) {
    let p = pal();
    let bar = permission_bar(state);
    let bar = Rect {
        y: bar.y + popup_dy(state),
        ..bar
    };
    elevated(pixels, width, height, bar, dip(BUBBLE_RADIUS), p.popup);
    let cy = bar.y + bar.h / 2.0;
    let right = permission_button(bar, false).x - dip(8.0);
    draw_text_fade(pixels, width, height, state.fonts, bar.x + dip(16.0), text_baseline(cy, MENU_FONT), MENU_FONT, p.text, state.permission_prompt, bar.x + dip(16.0), right, dip(16.0));
    let on_primary = if state.dark { rgb(0x06, 0x2E, 0x6F) } else { rgb(0xFF, 0xFF, 0xFF) };
    for (allow, label) in [(false, "Block"), (true, "Allow")] {
        let b = permission_button(bar, allow);
        if allow {
            fill_round(pixels, width, height, b.x, b.y, b.w, b.h, b.h / 2.0, p.primary);
        } else {
            stroke_round(pixels, width, height, b.x, b.y, b.w, b.h, b.h / 2.0, dip(1.0), p.divider);
        }
        if b.contains(state.pointer.0, state.pointer.1) {
            let (ink, alpha) = if state.pressed { p.ink_pressed } else { p.ink };
            fill_round_alpha(pixels, width, height, b.x, b.y, b.w, b.h, b.h / 2.0, ink, alpha);
        }
        let tw = text_width(state.fonts, label, MENU_FONT);
        let color = if allow { on_primary } else { p.primary };
        draw_text(pixels, width, height, state.fonts, b.x + (b.w - tw) / 2.0, text_baseline(b.y + b.h / 2.0, MENU_FONT), MENU_FONT, color, label);
    }
}

// Raster primitives.

/// Composite an anti-aliased path into the 0RGB buffer.
pub(crate) fn fill_path(pixels: &mut [u32], width: u32, height: u32, path: &Path, color: u32, alpha: u8) {
    if alpha == 0 {
        return;
    }
    let b = path.bounds();
    let x0 = b.left().floor().max(0.0) as i32;
    let y0 = b.top().floor().max(0.0) as i32;
    let x1 = (b.right().ceil() as i32).min(width as i32);
    let y1 = (b.bottom().ceil() as i32).min(height as i32);
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let (mw, mh) = ((x1 - x0) as u32, (y1 - y0) as u32);
    let Some(mut mask) = Mask::new(mw, mh) else { return };
    mask.fill_path(path, FillRule::Winding, true, Transform::from_translate(-x0 as f32, -y0 as f32));
    let data = mask.data();
    for row in 0..mh {
        for col in 0..mw {
            let coverage = data[(row * mw + col) as usize] as u32;
            if coverage == 0 {
                continue;
            }
            let a = coverage * alpha as u32 / 255;
            let (x, y) = (x0 + col as i32, y0 + row as i32);
            if a >= 255 {
                put(pixels, width, height, x, y, color);
            } else {
                blend(pixels, width, height, x, y, color, a as u8);
            }
        }
    }
}

pub(crate) fn rrect4(x: f32, y: f32, w: f32, h: f32, tl: f32, tr: f32, br: f32, bl: f32) -> Option<Path> {
    const K: f32 = 0.552_284_8;
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let lim = (w / 2.0).min(h / 2.0);
    let (tl, tr, br, bl) = (tl.clamp(0.0, lim), tr.clamp(0.0, lim), br.clamp(0.0, lim), bl.clamp(0.0, lim));
    let (r, b) = (x + w, y + h);
    let mut p = PathBuilder::new();
    p.move_to(x + tl, y);
    p.line_to(r - tr, y);
    if tr > 0.0 {
        p.cubic_to(r - tr + K * tr, y, r, y + tr - K * tr, r, y + tr);
    }
    p.line_to(r, b - br);
    if br > 0.0 {
        p.cubic_to(r, b - br + K * br, r - br + K * br, b, r - br, b);
    }
    p.line_to(x + bl, b);
    if bl > 0.0 {
        p.cubic_to(x + bl - K * bl, b, x, b - bl + K * bl, x, b - bl);
    }
    p.line_to(x, y + tl);
    if tl > 0.0 {
        p.cubic_to(x, y + tl - K * tl, x + tl - K * tl, y, x + tl, y);
    }
    p.close();
    p.finish()
}

pub(crate) fn fill_round(pixels: &mut [u32], width: u32, height: u32, x: f32, y: f32, w: f32, h: f32, radius: f32, color: u32) {
    fill_round_alpha(pixels, width, height, x, y, w, h, radius, color, 255);
}

fn fill_round_alpha(pixels: &mut [u32], width: u32, height: u32, x: f32, y: f32, w: f32, h: f32, radius: f32, color: u32, alpha: u8) {
    if let Some(path) = rrect4(x, y, w, h, radius, radius, radius, radius) {
        fill_path(pixels, width, height, &path, color, alpha);
    }
}

/// An inside stroke of `thickness` along a rounded rect.
fn stroke_round(pixels: &mut [u32], width: u32, height: u32, x: f32, y: f32, w: f32, h: f32, radius: f32, thickness: f32, color: u32) {
    let t = thickness.max(1.0);
    let Some(outer) = rrect4(x, y, w, h, radius, radius, radius, radius) else { return };
    let r2 = (radius - t).max(0.0);
    let mut b = PathBuilder::new();
    b.push_path(&outer);
    if let Some(inner) = rrect4(x + t, y + t, w - 2.0 * t, h - 2.0 * t, r2, r2, r2, r2) {
        if let Some(reversed) = reverse_path(&inner) {
            b.push_path(&reversed);
        }
    }
    if let Some(ring) = b.finish() {
        fill_path(pixels, width, height, &ring, color, 255);
    }
}

/// tiny-skia has no Path::reverse; rebuild the contour backwards so the ring
/// fills with the winding rule.
fn reverse_path(path: &Path) -> Option<Path> {
    use sk::PathSegment;
    let mut segments: Vec<(sk::Point, PathSegment)> = Vec::new();
    let mut start = sk::Point::zero();
    let mut current = sk::Point::zero();
    for segment in path.segments() {
        match segment {
            PathSegment::MoveTo(p) => {
                start = p;
                current = p;
            }
            PathSegment::Close => {
                if current != start {
                    segments.push((current, PathSegment::LineTo(start)));
                    current = start;
                }
            }
            PathSegment::LineTo(p) | PathSegment::QuadTo(_, p) | PathSegment::CubicTo(_, _, p) => {
                segments.push((current, segment));
                current = p;
            }
        }
    }
    let first = segments.last().map(|(_, seg)| match seg {
        PathSegment::LineTo(p) | PathSegment::QuadTo(_, p) | PathSegment::CubicTo(_, _, p) | PathSegment::MoveTo(p) => *p,
        PathSegment::Close => start,
    })?;
    let mut b = PathBuilder::new();
    b.move_to(first.x, first.y);
    for (from, segment) in segments.into_iter().rev() {
        match segment {
            PathSegment::LineTo(_) => b.line_to(from.x, from.y),
            PathSegment::QuadTo(c, _) => b.quad_to(c.x, c.y, from.x, from.y),
            PathSegment::CubicTo(c1, c2, _) => b.cubic_to(c2.x, c2.y, c1.x, c1.y, from.x, from.y),
            _ => {}
        }
    }
    b.close();
    b.finish()
}

fn fill_circle(pixels: &mut [u32], width: u32, height: u32, cx: f32, cy: f32, radius: f32, color: u32) {
    fill_circle_alpha(pixels, width, height, cx, cy, radius, color, 255);
}

fn fill_circle_alpha(pixels: &mut [u32], width: u32, height: u32, cx: f32, cy: f32, radius: f32, color: u32, alpha: u8) {
    if let Some(path) = PathBuilder::from_circle(cx, cy, radius.max(0.5)) {
        fill_path(pixels, width, height, &path, color, alpha);
    }
}

fn stroke_circle(pixels: &mut [u32], width: u32, height: u32, cx: f32, cy: f32, radius: f32, thickness: f32, color: u32) {
    if let Some(path) = PathBuilder::from_circle(cx, cy, radius) {
        let stroke = sk::Stroke { width: thickness, ..sk::Stroke::default() };
        if let Some(outline) = path.stroke(&stroke, 1.0) {
            fill_path(pixels, width, height, &outline, color, 255);
        }
    }
}

/// A popup surface with Chromium's bubble shadow under it. Every
/// floating surface (menus, bubbles, panels, dialogs) goes through
/// here so they all cast the same shadow.
fn elevated(pixels: &mut [u32], width: u32, height: u32, rect: Rect, radius: f32, color: u32) {
    shadow(pixels, width, height, rect, radius);
    fill_round(pixels, width, height, rect.x, rect.y, rect.w, rect.h, radius, color);
}

/// The shadow Chromium's BubbleBorder draws for bubbles and menus
/// (STANDARD_SHADOW): two black layers, both offset (0, 2 DIP) — a
/// key layer blurred 4 DIP at alpha 0x33 and an ambient layer blurred
/// 6 DIP at alpha 0x1A. The colours are plain black at those alphas in
/// light and dark themes alike, so there is no dark-mode boost.
fn shadow(pixels: &mut [u32], width: u32, height: u32, rect: Rect, radius: f32) {
    // Widest, weakest layer first so the tighter key layer lands on top.
    shadow_layer(pixels, width, height, rect, radius, 6.0, 0x1A);
    shadow_layer(pixels, width, height, rect, radius, 4.0, 0x33);
}

/// One blurred black layer of the popup shadow. `blur` is the falloff
/// distance outside the shape in DIP (gfx::ShadowValue counts blur on
/// both sides of the edge, so Chromium's doubled blur values halve to
/// these outside distances) and `alpha` is the layer's nominal
/// opacity. Blurring a solid shape halves its coverage right at the
/// edge, so the visible peak outside is `alpha` / 2, fading to zero
/// `blur` DIP out. With no real blur available, the layer is
/// approximated by concentric rounded rects whose per-step alpha
/// composites to that peak at the edge.
fn shadow_layer(pixels: &mut [u32], width: u32, height: u32, rect: Rect, radius: f32, blur: f32, alpha: u8) {
    let y_off = dip(2.0);
    let steps = dip(blur).round().max(1.0) as i32;
    let peak = alpha as f32 / 255.0 / 2.0;
    let step_alpha = ((1.0 - (1.0 - peak).powf(1.0 / steps as f32)) * 255.0).round().clamp(1.0, 255.0) as u8;
    for i in (1..=steps).rev() {
        let spread = i as f32;
        fill_round_alpha(
            pixels,
            width,
            height,
            rect.x - spread,
            rect.y - spread + y_off,
            rect.w + 2.0 * spread,
            rect.h + 2.0 * spread,
            radius + spread,
            0,
            step_alpha,
        );
    }
}

fn blit_favicon(pixels: &mut [u32], width: u32, height: u32, x: f32, y: f32, dest: f32, fw: u32, fh: u32, bytes: &[u8]) {
    if fw == 0 || fh == 0 || bytes.len() < (fw * fh * 4) as usize {
        return;
    }
    let dest = dest.round().max(1.0) as u32;
    let left = x.round() as i32;
    let top = y.round() as i32;
    for row in 0..dest {
        for col in 0..dest {
            // Box-filter the source area that maps onto this destination pixel.
            let sx0 = col * fw / dest;
            let sx1 = ((col + 1) * fw / dest).max(sx0 + 1).min(fw);
            let sy0 = row * fh / dest;
            let sy1 = ((row + 1) * fh / dest).max(sy0 + 1).min(fh);
            let (mut r, mut g, mut b, mut a, mut n) = (0u32, 0u32, 0u32, 0u32, 0u32);
            for sy in sy0..sy1 {
                for sx in sx0..sx1 {
                    let i = ((sy * fw + sx) * 4) as usize;
                    let alpha = bytes[i + 3] as u32;
                    r += bytes[i] as u32 * alpha;
                    g += bytes[i + 1] as u32 * alpha;
                    b += bytes[i + 2] as u32 * alpha;
                    a += alpha;
                    n += 1;
                }
            }
            if a == 0 || n == 0 {
                continue;
            }
            let color = ((r / a) << 16) | ((g / a) << 8) | (b / a);
            blend(pixels, width, height, left + col as i32, top + row as i32, color, (a / n) as u8);
        }
    }
}

pub(crate) fn draw_text(pixels: &mut [u32], width: u32, height: u32, fonts: &FontBook, x: f32, baseline: f32, size: f32, color: u32, text: &str) {
    draw_text_fade(pixels, width, height, fonts, x, baseline, size, color, text, f32::MIN, f32::MAX, 0.0);
}

/// Bold-aware text for the v0.5 chrome painter.
pub(crate) fn draw_text_weight(pixels: &mut [u32], width: u32, height: u32, fonts: &FontBook, x: f32, baseline: f32, size: f32, color: u32, text: &str, bold: bool, clip_right: f32) {
    let size = snap(size, paint_scale()).max(1.0);
    let glyphs = fonts.shape(text, size, bold, false, "");
    let lut = text_lut(color);
    let baseline = baseline.round();
    let mut pen = x.round();
    for glyph in glyphs {
        if pen >= clip_right { break; }
        blit_glyph(pixels, width, height, pen, baseline, &glyph, color, f32::MIN, clip_right, 0.0, lut);
        pen += glyph.advance;
    }
}

pub(crate) fn text_width_weight(fonts: &FontBook, text: &str, size: f32, bold: bool) -> f32 {
    let size = snap(size, paint_scale()).max(1.0);
    fonts.shape(text, size, bold, false, "").iter().map(|g| g.advance).sum()
}

fn draw_text_fade(
    pixels: &mut [u32],
    width: u32,
    height: u32,
    fonts: &FontBook,
    x: f32,
    baseline: f32,
    size: f32,
    color: u32,
    text: &str,
    clip_left: f32,
    clip_right: f32,
    fade: f32,
) {
    let size = snap(size, paint_scale()).max(1.0);
    let glyphs = fonts.shape(text, size, false, false, "");
    let total: f32 = glyphs.iter().map(|glyph| glyph.advance).sum();
    // Fade only when the text overflows, like gfx::RenderText's ELIDE_FADE.
    let fade = if x.round() + total > clip_right + 1.0 { fade } else { 0.0 };
    let lut = text_lut(color);
    let baseline = baseline.round();
    let mut pen = x.round();
    for glyph in glyphs {
        if pen >= clip_right {
            break;
        }
        blit_glyph(pixels, width, height, pen, baseline, &glyph, color, clip_left, clip_right, fade, lut);
        pen += glyph.advance;
    }
}

/// Coverage curve that gives grayscale glyphs the stem weight Skia's text
/// gamma and contrast give them; dark-on-light text gets the stronger boost.
fn text_lut(color: u32) -> &'static [u8; 256] {
    use std::sync::OnceLock;
    static DARK_TEXT: OnceLock<[u8; 256]> = OnceLock::new();
    static LIGHT_TEXT: OnceLock<[u8; 256]> = OnceLock::new();
    let luma = (((color >> 16) & 255) * 299 + ((color >> 8) & 255) * 587 + (color & 255) * 114) / 1000;
    let build = |gamma: f32| {
        let mut table = [0u8; 256];
        for (index, slot) in table.iter_mut().enumerate() {
            let c = index as f32 / 255.0;
            *slot = (c.powf(1.0 / gamma) * 255.0).round().clamp(0.0, 255.0) as u8;
        }
        table
    };
    if luma < 128 { DARK_TEXT.get_or_init(|| build(1.45)) } else { LIGHT_TEXT.get_or_init(|| build(1.2)) }
}

pub(crate) fn text_width(fonts: &FontBook, text: &str, size: f32) -> f32 {
    let size = snap(size, paint_scale()).max(1.0);
    fonts.shape(text, size, false, false, "").iter().map(|glyph| glyph.advance).sum()
}

/// Horizontal scroll offset (device px) for a single-line text field:
/// how far the text must shift left so a caret at `caret` (px from the
/// text's origin) stays inside a viewport `view` px wide. Zero while
/// the caret fits — the common case paints exactly as an unscrolled
/// field — and just enough to keep the caret at the right edge
/// otherwise. Chromium's text fields scroll the same way; without it
/// the caret of a long input is painted past the field's edge (and
/// dropped), so the user types blind at the end of a long URL.
fn caret_scroll(caret: f32, view: f32) -> f32 {
    (caret - view).max(0.0)
}

fn blit_glyph(
    pixels: &mut [u32],
    width: u32,
    height: u32,
    pen: f32,
    baseline: f32,
    glyph: &Glyph,
    color: u32,
    clip_left: f32,
    clip_right: f32,
    fade: f32,
    lut: &[u8; 256],
) {
    let left = (pen + glyph.x_offset).round() as i32 + glyph.xmin;
    let top = glyph_top(baseline, glyph);
    for row in 0..glyph.height {
        for col in 0..glyph.width {
            let px = left + col as i32;
            let py = top + row as i32;
            let fx = px as f32;
            if fx < clip_left || fx >= clip_right {
                continue;
            }
            let raw = glyph.coverage[row * glyph.width + col];
            if raw == 0 {
                continue;
            }
            let mut coverage = lut[raw as usize] as u32;
            if fade > 0.0 && fx > clip_right - fade {
                coverage = (coverage as f32 * ((clip_right - fx) / fade).clamp(0.0, 1.0)) as u32;
            }
            if coverage > 0 {
                blend(pixels, width, height, px, py, color, coverage.min(255) as u8);
            }
        }
    }
}

pub(crate) fn fill_rect(pixels: &mut [u32], width: u32, height: u32, x: f32, y: f32, w: f32, h: f32, color: u32) {
    let x0 = x.round().max(0.0) as u32;
    let y0 = y.round().max(0.0) as u32;
    let x1 = (x + w).round().clamp(0.0, width as f32) as u32;
    let y1 = (y + h).round().clamp(0.0, height as f32) as u32;
    for row in y0..y1 {
        for col in x0..x1 {
            pixels[(row * width + col) as usize] = color;
        }
    }
}

fn fill_rect_alpha(pixels: &mut [u32], width: u32, height: u32, x: f32, y: f32, w: f32, h: f32, color: u32, alpha: u8) {
    let x0 = x.round().max(0.0) as i32;
    let y0 = y.round().max(0.0) as i32;
    let x1 = (x + w).round().clamp(0.0, width as f32) as i32;
    let y1 = (y + h).round().clamp(0.0, height as f32) as i32;
    for row in y0..y1 {
        for col in x0..x1 {
            blend(pixels, width, height, col, row, color, alpha);
        }
    }
}

/// `fg` over `bg` at `alpha`.
fn mix(fg: u32, bg: u32, alpha: u8) -> u32 {
    let a = alpha as u32;
    let inv = 255 - a;
    let ch = |shift: u32| ((((fg >> shift) & 255) * a + ((bg >> shift) & 255) * inv + 127) / 255) << shift;
    ch(16) | ch(8) | ch(0)
}

pub(crate) fn put(pixels: &mut [u32], width: u32, height: u32, x: i32, y: i32, color: u32) {
    if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
        return;
    }
    pixels[(y as u32 * width + x as u32) as usize] = color;
}

pub(crate) fn blend(pixels: &mut [u32], width: u32, height: u32, x: i32, y: i32, color: u32, alpha: u8) {
    if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
        return;
    }
    let dest = &mut pixels[(y as u32 * width + x as u32) as usize];
    *dest = mix(color, *dest, alpha);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain_tabs(count: usize) -> Vec<TabPaint> {
        (0..count)
            .map(|_| TabPaint { title: "Tab".into(), url: String::new(), favicon: None, group: 0, group_name: String::new(), collapsed: false, pinned: false })
            .collect()
    }

    fn test_state(fonts: &FontBook, width: f32, height: f32, dark: bool) -> State<'_> {
        State {
            tabs: plain_tabs(3),
            omnibox: "https://example.com/".into(),
            can_back: true,
            dark,
            ..shallow(&State {
                width,
                height,
                tabs: Vec::new(),
                active: 0,
                omnibox: String::new(),
                omnibox_focused: false,
                cursor: 0,
                secure: Secure::Https,
                bookmarked: false,
                bookmarks: Vec::new(),
                bookmarks_open: false,
                can_back: false,
                can_forward: false,
                loading: false,
                progress: 0.0,
                link_status: String::new(),
                pointer: (-1.0, -1.0),
                pressed: false,
                menu: None,
                menu_labels: Vec::new(),
                submenu_at: None,
                submenu_labels: Vec::new(),
                tab_search: false,
                tab_search_query: String::new(),
                tab_search_sel: None,
                tab_scroll: 0.0,
                maximized: false,
                extensions: false,
                profile: false,
                downloads: Vec::new(),
                downloads_open: false,
                bookmark_editor: None,
                zoom_bubble: None,
                clear_data: None,
                popup_progress: 1.0,
                page_info: false,
                tab_drag: None,
                suggestions: Vec::new(),
                suggestion: None,
                completion: String::new(),
                find_open: false,
                find_focused: false,
                find_query: String::new(),
                find_count: (0, 0),
                fonts,
                scale: 1.0,
                dark,
                show_home: true,
                group_editor: false,
                permission_prompt: "",
            })
        }
    }

    #[test]
    fn home_sits_between_reload_and_the_omnibox() {
        let tools = toolbar(1280.0, 1.0, true, false);
        assert!(tools.home.x > tools.reload.x);
        assert!(tools.address.x > tools.home.x);
        assert!(tools.star.x > tools.address.x);
        assert!(tools.star.right() <= tools.address.right() + 1.0);
        assert!(tools.extensions.x >= tools.address.right() - 1.0);
        assert!(tools.menu.right() <= 1280.0);
    }

    #[test]
    fn toolbar_matches_chromium_metrics() {
        let tools = toolbar(1280.0, 1.0, true, false);
        // TOOLBAR_INTERIOR_MARGIN 6, kToolbarButtonHeight 34, 2 DIP gaps.
        assert_eq!(tools.back.x, 6.0);
        assert_eq!(tools.back.w, 34.0);
        assert_eq!(tools.forward.x - tools.back.right(), 2.0);
        assert_eq!(tools.back.y, TAB_H + 6.0);
        // kLocationBarHeight 34 and kLocationBarMargin 9.
        assert_eq!(tools.address.h, 34.0);
        assert_eq!(tools.address.x - tools.home.right(), 9.0);
        assert_eq!(tools.extensions.x - tools.address.right(), 9.0);
        assert_eq!(1280.0 - tools.menu.right(), 6.0);
        assert_eq!(chrome_height(false, 1.0), TAB_H + 46.0);
        assert_eq!(chrome_height(true, 1.0), TAB_H + 46.0 + 34.0);
        // No bookmarks: the bar hides and takes no space, even when on.
        assert!(!bookmarks_bar_visible(true, false));
        assert!(!bookmarks_bar_visible(false, true));
        assert!(bookmarks_bar_visible(true, true));
    }

    #[test]
    fn tabs_use_the_standard_width_and_overlap() {
        let tabs = tab_layout(1600.0, &plain_tabs(2), 1.0, 0.0).tabs;
        assert_eq!(tabs[0].view.w, TAB_STANDARD_W);
        assert_eq!(tabs[1].view.x - tabs[0].view.x, TAB_STANDARD_W - TAB_OVERLAP);
        assert_eq!(TAB_OVERLAP, 18.0);
        // Favicon at extension + horizontal padding, title after the pre-title gap.
        assert_eq!(tabs[0].favicon.x - tabs[0].view.x, 20.0);
        assert_eq!(tabs[0].title_left - tabs[0].favicon.right(), 8.0);
        assert_eq!(tabs[0].view.right() - tabs[0].close.right(), 20.0);
    }

    #[test]
    fn tab_title_is_clipped_inside_the_tab_and_captions_stay_clear() {
        let geom = tab_layout(1280.0, &plain_tabs(1), 1.0, 0.0);
        let (tabs, search) = (geom.tabs, geom.search);
        let tab = &tabs[0];
        assert!(tab.title_right < tab.close.x);
        assert!(tab.close.right() <= tab.rect.right());
        assert!(tab.rect.w <= 240.0);
        assert!(search.right() < 1280.0 - CAPTION_W * 3.0);
        let geom = tab_layout(1280.0, &plain_tabs(30), 1.0, 0.0);
        let (many, plus) = (geom.tabs, geom.plus);
        assert!(many.last().unwrap().rect.right() <= plus.x + 1.0);
        assert!(plus.right() < 1280.0 - CAPTION_W * 3.0);
    }

    #[test]
    fn surfaces_use_the_gm3_tokens_in_both_themes() {
        let fonts = FontBook::bundled();
        let (w, h) = (900u32, 140u32);
        for dark in [false, true] {
            let palette = if dark { &DARK } else { &LIGHT };
            let mut pixels = vec![0u32; (w * h) as usize];
            let state = test_state(&fonts, w as f32, h as f32, dark);
            paint(&mut pixels, w, h, &state);
            let tabs = tab_layout(w as f32, &state.tabs, 1.0, 0.0).tabs;
            let x = (tabs[0].view.x + tabs[0].view.w / 2.0) as u32;
            assert_eq!(pixels[(38 * w + x) as usize], palette.toolbar, "active tab body");
            assert_eq!(pixels[(2 * w + 2) as usize], palette.frame, "frame");
            assert_eq!(pixels[(84 * w + 300) as usize], palette.toolbar, "toolbar");
        }
    }

    #[test]
    fn display_url_hides_the_scheme_and_splits_the_host() {
        assert_eq!(split_display_url("https://www.example.com/"), ("example.com", ""));
        assert_eq!(split_display_url("https://en.wikipedia.org/wiki/Main_Page"), ("en.wikipedia.org", "/wiki/Main_Page"));
        assert_eq!(split_display_url("mithu://settings"), ("mithu://settings", ""));
    }

    #[test]
    fn ring_stroke_leaves_the_middle_empty() {
        let (w, h) = (40u32, 40u32);
        let mut pixels = vec![0u32; (w * h) as usize];
        stroke_round(&mut pixels, w, h, 2.0, 2.0, 36.0, 36.0, 8.0, 2.0, 0xffffff);
        assert_eq!(pixels[(20 * w + 20) as usize], 0);
        assert_eq!(pixels[(20 * w + 2) as usize], 0xffffff);
    }

    #[test]
    fn fractional_scales_land_on_whole_pixels() {
        for scale in [1.0_f32, 1.25, 1.5, 2.0] {
            let height = chrome_height(true, scale);
            assert_eq!(height, height.round());
            let geom = tab_layout(1100.0 * scale, &plain_tabs(3), scale, 0.0);
            let (tabs, plus, search) = (geom.tabs, geom.plus, geom.search);
            for tab in &tabs {
                assert_eq!(tab.rect.x, tab.rect.x.round());
                assert_eq!(tab.rect.y, tab.rect.y.round());
                assert_eq!(tab.rect.w, tab.rect.w.round());
                assert_eq!(tab.close.x, tab.close.x.round());
            }
            assert_eq!(plus.x, plus.x.round());
            assert_eq!(search.y, search.y.round());
            let tools = toolbar(1100.0 * scale, scale, true, false);
            assert_eq!(tools.address.x, tools.address.x.round());
            assert_eq!(tools.address.h, tools.address.h.round());
            assert!(tools.home.x > tools.reload.x);
            assert!(tools.address.x >= tools.home.right() - 1.0);
            let hair = height - 1.0;
            assert_eq!(hair, hair.round());
            PAINT_SCALE.set(scale);
            let fonts = FontBook::bundled();
            let mut state = test_state(&fonts, 1100.0 * scale, 720.0 * scale, false);
            state.scale = scale;
            state.menu = Some(Popup::App);
            state.menu_labels = vec!["New tab".into(), "History".into(), "Downloads".into(), "Settings".into()];
            let menu = menu_rect(&state, Popup::App);
            assert_eq!(menu.w, (336.0 * scale).round());
            assert!(menu.right() <= state.width + 0.5);
            assert!(menu.x >= 0.0);
            let label = text_width(&fonts, "Downloads", 13.0);
            assert!(dip(52.0) + label < menu.w, "menu text fits at {scale}");
        }
    }

    #[test]
    fn find_count_text_formats_the_result() {
        assert_eq!(find_count_text(3, 12), "3/12");
        assert_eq!(find_count_text(1, 1), "1/1");
        assert_eq!(find_count_text(12, 12), "12/12");
        // Nothing searched yet, or no matches: the "0/0" state.
        assert_eq!(find_count_text(0, 0), "0/0");
    }

    #[test]
    fn find_count_setter_records_and_clears_results() {
        let fonts = FontBook::bundled();
        let mut state = test_state(&fonts, 1280.0, 720.0, false);
        assert_eq!(state.find_count, (0, 0));
        state.set_find_count(3, 12);
        assert_eq!(state.find_count, (3, 12));
        // A search with no matches reports the (0, 0) state, whatever the
        // caller passes as the current index.
        state.set_find_count(1, 0);
        assert_eq!(state.find_count, (0, 0));
    }

    #[test]
    fn find_bar_paints_the_reported_count() {
        let fonts = FontBook::bundled();
        let (w, h) = (1280u32, 720u32);
        let render = |count: (u32, u32)| {
            let mut state = test_state(&fonts, w as f32, h as f32, false);
            state.find_open = true;
            state.find_query = "rust".into();
            state.find_count = count;
            let mut pixels = vec![0u32; (w * h) as usize];
            paint(&mut pixels, w, h, &state);
            pixels
        };
        // "0/0" and "3/12" rasterize differently: the count comes from the
        // state, not from a hardcoded string.
        assert_ne!(render((0, 0)), render((3, 12)));
    }

    #[test]
    fn find_bar_buttons_are_hit_tested() {
        let fonts = FontBook::bundled();
        let mut state = test_state(&fonts, 1280.0, 720.0, false);
        state.find_open = true;
        state.find_query = "rust".into();
        let buttons = find_buttons(&state);
        let center = |rect: Rect| (rect.x + rect.w / 2.0, rect.y + rect.h / 2.0);
        let (x, y) = center(buttons[0]);
        assert_eq!(hit(&state, x, y), Hit::FindPrevious);
        let (x, y) = center(buttons[1]);
        assert_eq!(hit(&state, x, y), Hit::FindNext);
        let (x, y) = center(buttons[2]);
        assert_eq!(hit(&state, x, y), Hit::FindClose);
        // The text field swallows clicks instead of leaking them to the page.
        let rect = find_rect(&state);
        assert_eq!(hit(&state, rect.x + 24.0, rect.y + rect.h / 2.0), Hit::Panel);
        // Below the bar the page gets its clicks back.
        assert_eq!(hit(&state, rect.x + 24.0, rect.bottom() + 40.0), Hit::Content);
        // A closed find bar hit-tests nothing.
        state.find_open = false;
        let (x, y) = center(buttons[1]);
        assert_eq!(hit(&state, x, y), Hit::Content);
    }

    #[test]
    fn security_chip_hit_opens_page_info() {
        let fonts = FontBook::bundled();
        let mut state = test_state(&fonts, 1280.0, 720.0, false);
        let tools = state_tools(&state);
        let chip = security_chip(&state, &tools).expect("chip shown for an https page");
        let (cx, cy) = chip.center();
        assert_eq!(hit(&state, cx, cy), Hit::PageInfo);
        // The rest of the field still focuses the omnibox.
        assert_eq!(hit(&state, chip.right() + 120.0, cy), Hit::Omnibox);
        // While editing there is no chip: the same point just focuses.
        state.omnibox_focused = true;
        assert!(security_chip(&state, &tools).is_none());
        assert_eq!(hit(&state, cx, cy), Hit::Omnibox);
    }

    #[test]
    fn security_chip_widens_for_labelled_states() {
        let fonts = FontBook::bundled();
        let mut state = test_state(&fonts, 1280.0, 720.0, false);
        let tools = state_tools(&state);
        let https = security_chip(&state, &tools).expect("https chip");
        state.secure = Secure::Http;
        let http = security_chip(&state, &tools).expect("http chip");
        assert!(http.w > https.w, "the Not secure label widens the chip");
        let (cx, cy) = http.center();
        assert_eq!(hit(&state, cx, cy), Hit::PageInfo);
        state.secure = Secure::Internal;
        state.omnibox = "mithu://settings".into();
        assert!(security_chip(&state, &tools).is_some());
        // An empty field shows the search glyph instead of a chip.
        state.omnibox = String::new();
        assert!(security_chip(&state, &tools).is_none());
    }

    #[test]
    fn page_info_popup_swallows_clicks_and_anchors_under_the_omnibox() {
        let fonts = FontBook::bundled();
        let mut state = test_state(&fonts, 1280.0, 720.0, false);
        state.page_info = true;
        let rect = page_info_rect(&state);
        let tools = state_tools(&state);
        assert_eq!(rect.x, tools.address.x);
        assert!(rect.y > tools.address.bottom());
        let (cx, cy) = rect.center();
        assert_eq!(hit(&state, cx, cy), Hit::Panel);
        // The chip stays live so the host can toggle the popup closed.
        let chip = security_chip(&state, &tools).expect("chip");
        let (chip_x, chip_y) = chip.center();
        assert_eq!(hit(&state, chip_x, chip_y), Hit::PageInfo);
        // A click far away resolves normally; dismissing is the host's call.
        assert_eq!(hit(&state, 640.0, 600.0), Hit::Content);
    }

    #[test]
    fn page_info_popup_paints_the_popup_surface() {
        let fonts = FontBook::bundled();
        let (w, h) = (1280u32, 720u32);
        let mut state = test_state(&fonts, w as f32, h as f32, false);
        let rect = page_info_rect(&state);
        let (cx, cy) = rect.center();
        let sample = (cy as u32 * w + cx as u32) as usize;
        let mut pixels = vec![0u32; (w * h) as usize];
        paint(&mut pixels, w, h, &state);
        assert_eq!(pixels[sample], 0, "no popup, no paint");
        state.page_info = true;
        paint(&mut pixels, w, h, &state);
        assert_eq!(pixels[sample], LIGHT.popup);
    }

    #[test]
    fn middle_click_closes_the_tab_under_the_pointer() {
        let fonts = FontBook::bundled();
        let state = test_state(&fonts, 1600.0, 720.0, false);
        let geom = tab_layout(state.width, &state.tabs, state.scale, state.tab_scroll);
        let (tabs, plus) = (geom.tabs, geom.plus);
        let (cx, cy) = tabs[1].rect.center();
        assert_eq!(hit_with_button(&state, cx, cy, PointerButton::Middle), Hit::CloseTab(1));
        // The other buttons keep their meaning at the same point.
        assert_eq!(hit_with_button(&state, cx, cy, PointerButton::Primary), Hit::Tab(1));
        assert_eq!(hit_with_button(&state, cx, cy, PointerButton::Secondary), Hit::Tab(1));
        // The close button's own area closes for the middle button too.
        let (bx, by) = tabs[1].close.center();
        assert_eq!(hit_with_button(&state, bx, by, PointerButton::Middle), Hit::CloseTab(1));
        // Elsewhere the middle button activates nothing in the frame: not
        // the new-tab button, not the toolbar; the page keeps the point.
        let (px, py) = plus.center();
        assert_eq!(hit_with_button(&state, px, py, PointerButton::Middle), Hit::None);
        assert_eq!(hit_with_button(&state, 20.0, 60.0, PointerButton::Middle), Hit::None);
        assert_eq!(hit_with_button(&state, 800.0, 400.0, PointerButton::Middle), Hit::Content);
    }

    #[test]
    fn tab_drag_starts_only_past_the_threshold() {
        let tabs = tab_layout(1600.0, &plain_tabs(4), 1.0, 0.0).tabs;
        let view_x = tabs[1].view.x;
        let mut drag = TabDrag::new(1, view_x + 40.0, view_x, 1.0);
        assert!(!drag.active);
        assert!(!drag.move_to(view_x + 47.0), "7px is still a press");
        assert!(drag.move_to(view_x + 48.0), "8px starts the drag");
        assert!(drag.active);
        // Once active it stays active until the host ends the drag.
        assert!(drag.move_to(view_x + 41.0));
    }

    #[test]
    fn tab_drag_target_follows_the_pointer() {
        let fonts = FontBook::bundled();
        let mut state = test_state(&fonts, 1600.0, 720.0, false);
        state.tabs = plain_tabs(4);
        let tabs = tab_layout(state.width, &state.tabs, state.scale, state.tab_scroll).tabs;
        let view_x = tabs[1].view.x;
        let step = tabs[1].view.x - tabs[0].view.x;
        let mut drag = TabDrag::new(1, view_x + 40.0, view_x, 1.0);
        // Not moved: no reorder.
        assert_eq!(drag.target_index(&state), 1);
        assert_eq!(drag.finish(&state), None);
        // One slot right: past the next tab's closed-rank center.
        drag.move_to(view_x + 40.0 + step);
        assert_eq!(drag.target_index(&state), 2);
        assert_eq!(drag.finish(&state), Some((1, 2)));
        // All the way left, then all the way right.
        drag.move_to(tabs[0].view.x);
        assert_eq!(drag.target_index(&state), 0);
        assert_eq!(drag.finish(&state), Some((1, 0)));
        drag.move_to(1590.0);
        assert_eq!(drag.target_index(&state), 3);
        assert_eq!(drag.finish(&state), Some((1, 3)));
        // Back on its own slot: active, but no reorder.
        drag.move_to(view_x + 40.0);
        assert_eq!(drag.target_index(&state), 1);
        assert_eq!(drag.finish(&state), None);
    }

    #[test]
    fn tab_drag_reorder_applies_with_remove_and_insert() {
        let fonts = FontBook::bundled();
        let mut state = test_state(&fonts, 1600.0, 720.0, false);
        state.tabs = plain_tabs(4);
        let tabs = tab_layout(state.width, &state.tabs, state.scale, state.tab_scroll).tabs;
        let step = tabs[1].view.x - tabs[0].view.x;
        let mut drag = TabDrag::new(0, tabs[0].view.x + 40.0, tabs[0].view.x, 1.0);
        drag.move_to(tabs[0].view.x + 40.0 + 2.0 * step);
        let (from, to) = drag.finish(&state).expect("the drag reorders");
        let mut order = vec!["a", "b", "c", "d"];
        let tab = order.remove(from);
        order.insert(to, tab);
        assert_eq!(order, ["b", "c", "a", "d"]);
    }

    #[test]
    fn tab_drag_begin_uses_the_tab_view_origin() {
        let fonts = FontBook::bundled();
        let mut state = test_state(&fonts, 1600.0, 720.0, false);
        state.tabs = plain_tabs(4);
        let tabs = tab_layout(state.width, &state.tabs, state.scale, state.tab_scroll).tabs;
        let drag = TabDrag::begin(&state, 2, tabs[2].view.x + 30.0).expect("visible tab");
        assert_eq!(drag.tab, 2);
        assert_eq!(drag.view_x(), tabs[2].view.x);
        // A collapsed tab has no view to grab.
        state.tabs[1].collapsed = true;
        assert!(TabDrag::begin(&state, 1, 100.0).is_none());
    }

    fn sample_matches() -> Vec<Suggestion> {
        vec![
            Suggestion::bookmark(
                "GitHub - foisalislambd/mithu".into(),
                "https://github.com/foisalislambd/mithu".into(),
            ),
            Suggestion::history(
                "Git - Wikipedia".into(),
                "https://en.wikipedia.org/wiki/Git".into(),
            ),
            Suggestion::history(String::new(), "https://git-scm.com/docs".into()),
        ]
    }

    #[test]
    fn suggestion_rows_lead_with_a_search_row_for_a_query() {
        let rows = build_suggestions("git", sample_matches());
        assert_eq!(rows.len(), 4);
        // The search row leads: it states what Enter does with the input.
        assert_eq!(rows[0].kind, SuggestionKind::Search);
        assert_eq!(rows[0].primary(), "git");
        assert_eq!(
            rows[0].secondary(),
            Some(format!("Search {}", crate::search_engine_label()))
        );
        // The host's matches follow in the order they were produced.
        assert_eq!(rows[1].kind, SuggestionKind::Bookmark);
        assert_eq!(rows[2].kind, SuggestionKind::History);
        assert_eq!(rows[3].kind, SuggestionKind::History);
    }

    #[test]
    fn suggestion_rows_skip_the_search_row_for_url_like_input() {
        for typed in ["example.com", "https://git", "about:blank"] {
            let rows = build_suggestions(typed, sample_matches());
            assert_eq!(rows.len(), 3, "{typed}");
            assert!(
                rows.iter().all(|row| row.kind != SuggestionKind::Search),
                "{typed}"
            );
        }
        // Empty input gets no search row either.
        assert_eq!(build_suggestions("", sample_matches()).len(), 3);
        assert_eq!(build_suggestions("  ", sample_matches()).len(), 3);
    }

    #[test]
    fn suggestion_rows_are_capped_at_the_menu_cap() {
        let many: Vec<Suggestion> = (0..8)
            .map(|i| Suggestion::history(String::new(), format!("https://site{i}.example.com/")))
            .collect();
        let rows = build_suggestions("git", many);
        assert_eq!(rows.len(), MAX_SUGGESTIONS);
        assert_eq!(rows[0].kind, SuggestionKind::Search);
        assert_eq!(rows[1].url, "https://site0.example.com/");
        assert_eq!(rows[5].url, "https://site4.example.com/");
    }

    #[test]
    fn suggestion_lines_come_from_the_title_then_the_url() {
        let titled = Suggestion::history(
            "Git - Wikipedia".into(),
            "https://en.wikipedia.org/wiki/Git".into(),
        );
        assert_eq!(titled.primary(), "Git - Wikipedia");
        assert_eq!(
            titled.secondary().as_deref(),
            Some("https://en.wikipedia.org/wiki/Git")
        );
        // A host that never learned the title leaves it empty: the row is
        // a single line showing the URL, never an invented title.
        let bare = Suggestion::history(String::new(), "https://git-scm.com/docs".into());
        assert_eq!(bare.primary(), "https://git-scm.com/docs");
        assert_eq!(bare.secondary(), None);
        let mark = Suggestion::bookmark("Docs".into(), "https://example.com/docs".into());
        assert_eq!(mark.primary(), "Docs");
        assert_eq!(
            mark.secondary().as_deref(),
            Some("https://example.com/docs")
        );
    }

    #[test]
    fn completion_suffix_extends_the_first_matching_row() {
        let rows = build_suggestions("git", sample_matches());
        // The bookmark's host extends the input (the search row is skipped).
        assert_eq!(
            completion_suffix("git", &rows).as_deref(),
            Some("hub.com/foisalislambd/mithu")
        );
        assert_eq!(
            completion_suffix("gith", &rows).as_deref(),
            Some("ub.com/foisalislambd/mithu")
        );
        // Case does not matter, and a scheme-ful input completes against
        // the full URL instead.
        assert_eq!(
            completion_suffix("GIT", &rows).as_deref(),
            Some("hub.com/foisalislambd/mithu")
        );
        assert_eq!(
            completion_suffix("https://git", &rows).as_deref(),
            Some("hub.com/foisalislambd/mithu")
        );
        // Rejections: no row extends the input, the input is a query with
        // a space, the input is empty, or the input already is the whole
        // host (nothing left to complete).
        assert_eq!(completion_suffix("xyz", &rows), None);
        assert_eq!(completion_suffix("git hub", &rows), None);
        assert_eq!(completion_suffix("", &rows), None);
        let exact = vec![Suggestion::history(
            String::new(),
            "https://github.com/".into(),
        )];
        assert_eq!(completion_suffix("github.com/", &exact), None);
        assert_eq!(
            completion_suffix("github.com", &exact).as_deref(),
            Some("/")
        );
        // Search rows never complete.
        let only_search = vec![Suggestion::search("git")];
        assert_eq!(completion_suffix("git", &only_search), None);
    }

    #[test]
    fn selection_cycles_through_the_typed_input() {
        // Down: typed -> row 0 -> row 1 -> row 2 -> typed (wraps).
        let mut selection = None;
        for want in [Some(0), Some(1), Some(2), None, Some(0)] {
            selection = cycle_selection(selection, 3, 1);
            assert_eq!(selection, want);
        }
        // Up runs the same cycle backwards.
        assert_eq!(cycle_selection(None, 3, -1), Some(2));
        assert_eq!(cycle_selection(Some(0), 3, -1), None);
        assert_eq!(cycle_selection(Some(2), 3, -1), Some(1));
        // No rows, no selection, whatever the key.
        assert_eq!(cycle_selection(None, 0, 1), None);
        assert_eq!(cycle_selection(Some(0), 0, -1), None);
    }

    #[test]
    fn submit_text_never_hijacks_enter_to_the_first_row() {
        let rows = build_suggestions("git", sample_matches());
        // No explicit selection: Enter submits the typed input itself,
        // even though rows exist — this is the audit's headline fix.
        assert_eq!(submit_text("git", &rows, None, None), "git");
        // An accepted inline completion is part of the typed input.
        assert_eq!(
            submit_text("git", &rows, None, Some("hub.com")),
            "github.com"
        );
        // An explicit selection submits its row: the bookmark's URL, and
        // the search row submits the query (which the parser searches).
        assert_eq!(
            submit_text("git", &rows, Some(1), None),
            "https://github.com/foisalislambd/mithu"
        );
        assert_eq!(submit_text("git", &rows, Some(0), None), "git");
        // A stale selection falls back to the typed input.
        assert_eq!(submit_text("git", &rows, Some(9), None), "git");
    }

    #[test]
    fn suggestion_hit_testing_matches_the_painted_rows() {
        let fonts = FontBook::bundled();
        let mut state = test_state(&fonts, 1280.0, 720.0, false);
        state.omnibox_focused = true;
        state.omnibox = "git".into();
        state.cursor = 3;
        state.suggestions = build_suggestions("git", sample_matches());
        begin_paint(&state);
        let tools = state_tools(&state);
        // Two-line rows (search, bookmark, titled history) are taller
        // than the single-line row (title-less history).
        let heights: Vec<f32> = (0..4)
            .map(|i| suggestion_row_rect(&state, tools.address, i).h)
            .collect();
        assert_eq!(heights, vec![dip(48.0), dip(48.0), dip(48.0), dip(32.0)]);
        let total = suggestion_rows_rect(&state, tools.address);
        assert_eq!(total.h, dip(48.0 * 3.0 + 32.0));
        // Every row's centre hit-tests to that row, and the seam between
        // two rows splits them exactly.
        for index in 0..4 {
            let row = suggestion_row_rect(&state, tools.address, index);
            let (cx, cy) = row.center();
            assert_eq!(hit(&state, cx, cy), Hit::Suggestion(index), "row {index}");
        }
        let first = suggestion_row_rect(&state, tools.address, 0);
        let second = suggestion_row_rect(&state, tools.address, 1);
        assert_eq!(
            hit(&state, first.x + 40.0, first.bottom() - 1.0),
            Hit::Suggestion(0)
        );
        assert_eq!(
            hit(&state, second.x + 40.0, second.y + 1.0),
            Hit::Suggestion(1)
        );
        // Below the last row the dropdown is over: the page takes over.
        assert_eq!(
            hit(&state, total.x + 40.0, total.bottom() + 30.0),
            Hit::Content
        );
    }

    #[test]
    fn suggestion_card_covers_the_bookmarks_bar_it_hangs_over() {
        let fonts = FontBook::bundled();
        let (w, h) = (1280u32, 720u32);
        let render = |bookmarks_open: bool| {
            let mut state = test_state(&fonts, w as f32, h as f32, false);
            state.omnibox_focused = true;
            state.omnibox = "git".into();
            state.cursor = 3;
            state.suggestions = build_suggestions("git", sample_matches());
            state.bookmarks = vec![("Wikipedia".into(), "https://wikipedia.org".into())];
            state.bookmarks_open = bookmarks_open;
            let mut pixels = vec![0u32; (w * h) as usize];
            paint(&mut pixels, w, h, &state);
            pixels
        };
        let open = render(true);
        let closed = render(false);
        // Inside the dropdown the two renders agree pixel for pixel: the
        // card fully covers the bar chips behind it.
        let tools = toolbar(1280.0, 1.0, true, false);
        let mut state = test_state(&fonts, 1280.0, 720.0, false);
        state.suggestions = build_suggestions("git", sample_matches());
        begin_paint(&state);
        let rows = suggestion_rows_rect(&state, tools.address);
        for y in rows.y as u32..rows.bottom() as u32 {
            for x in rows.x as u32..rows.right() as u32 {
                assert_eq!(
                    open[(y * w + x) as usize],
                    closed[(y * w + x) as usize],
                    "pixel {x},{y}"
                );
            }
        }
    }

    #[test]
    fn completion_paints_only_at_the_end_of_the_typed_text() {
        let fonts = FontBook::bundled();
        let (w, h) = (1280u32, 720u32);
        let render = |completion: &str, cursor: usize, selection: Option<usize>| {
            let mut state = test_state(&fonts, w as f32, h as f32, false);
            state.omnibox_focused = true;
            state.omnibox = "git".into();
            state.cursor = cursor;
            state.completion = completion.into();
            state.suggestion = selection;
            let mut pixels = vec![0u32; (w * h) as usize];
            paint(&mut pixels, w, h, &state);
            pixels
        };
        let plain = render("", 3, None);
        // A completion at the end of the input paints the selected suffix.
        assert_ne!(render("hub.com", 3, None), plain);
        // Mid-text, or while a row is explicitly selected, it does not
        // (each compared against the same caret/selection without one).
        assert_eq!(render("hub.com", 1, None), render("", 1, None));
        assert_eq!(render("hub.com", 3, Some(0)), render("", 3, Some(0)));
    }
    #[test]
    fn strip_layout_shifts_neighbours_while_dragging() {
        let fonts = FontBook::bundled();
        let mut state = test_state(&fonts, 1600.0, 720.0, false);
        state.tabs = plain_tabs(4);
        let base = tab_layout(state.width, &state.tabs, state.scale, state.tab_scroll).tabs;
        let step = base[1].view.x - base[0].view.x;
        let mut drag = TabDrag::new(1, base[1].view.x + 40.0, base[1].view.x, 1.0);
        drag.move_to(base[1].view.x + 40.0 + step);
        state.tab_drag = Some(drag);
        let tabs = strip_layout(&state).tabs;
        // The dragged tab follows the pointer one slot right...
        assert_eq!(tabs[1].view.x, base[2].view.x);
        // ...the tab it passed closes into the vacated slot...
        assert_eq!(tabs[2].view.x, base[1].view.x);
        // ...and the rest stay put.
        assert_eq!(tabs[0].view.x, base[0].view.x);
        assert_eq!(tabs[3].view.x, base[3].view.x);
        // A sub-threshold press changes nothing.
        let mut press = TabDrag::new(1, base[1].view.x + 40.0, base[1].view.x, 1.0);
        press.move_to(base[1].view.x + 42.0);
        state.tab_drag = Some(press);
        let tabs = strip_layout(&state).tabs;
        assert_eq!(tabs[1].view.x, base[1].view.x);
        assert_eq!(tabs[2].view.x, base[2].view.x);
    }

    fn sample_downloads() -> Vec<DownloadRow> {
        // Record order: oldest first.
        vec![
            DownloadRow { name: "photo.png".into(), url: "https://a.test/photo.png".into(), state: "done".into(), received: 842_000, total: Some(842_000) },
            DownloadRow { name: "notes.pdf".into(), url: "https://a.test/notes.pdf".into(), state: "progressing".into(), received: 120_000, total: None },
            DownloadRow { name: "big.zip".into(), url: "https://a.test/big.zip".into(), state: "progressing".into(), received: 500, total: Some(2_000) },
            DownloadRow { name: "old.iso".into(), url: "https://a.test/old.iso".into(), state: "error".into(), received: 10, total: None },
        ]
    }

    #[test]
    fn download_row_progress_and_status_text() {
        let rows = sample_downloads();
        // Known total: fraction and "x of y" text.
        assert_eq!(rows[2].progress(), Some(0.25));
        assert_eq!(rows[2].status_text(), "500 B of 2.0 KB");
        // Unknown total: indeterminate, bytes so far only.
        assert_eq!(rows[1].progress(), None);
        assert_eq!(rows[1].status_text(), "117 KB downloaded");
        // Done shows the size; error and canceled show the state word.
        assert_eq!(rows[0].status_text(), "822 KB");
        assert_eq!(rows[3].status_text(), "Download failed");
        let canceled = DownloadRow { state: "canceled".into(), ..rows[3].clone() };
        assert_eq!(canceled.status_text(), "Canceled");
        // A row built from a stored record takes its name from the path,
        // falling back to the URL leaf while no file exists yet.
        let stored = crate::pages::Download {
            state: "done".into(),
            url: "https://a.test/dir/report.pdf".into(),
            path: "/tmp/report.pdf".into(),
            received: 10,
            total: Some(10),
        };
        assert_eq!(DownloadRow::from(&stored).name, "report.pdf");
        let pending = crate::pages::Download { path: String::new(), ..stored };
        assert_eq!(DownloadRow::from(&pending).name, "report.pdf");
        // Action sets follow the state alone.
        assert_eq!(download_actions(&rows[2]), [DownloadAction::Cancel].as_slice());
        assert_eq!(download_actions(&rows[0]), [DownloadAction::Open, DownloadAction::Remove].as_slice());
        assert_eq!(download_actions(&rows[3]), [DownloadAction::Retry, DownloadAction::Remove].as_slice());
    }

    #[test]
    fn downloads_bubble_hit_parity() {
        let fonts = FontBook::bundled();
        let mut state = test_state(&fonts, 1280.0, 800.0, false);
        state.tabs = plain_tabs(1);
        state.downloads = sample_downloads();
        // Without downloads the toolbar has no downloads slot.
        let empty = test_state(&fonts, 1280.0, 800.0, false);
        assert_eq!(state_tools(&empty).downloads.w, 0.0);
        let tools = state_tools(&state);
        assert!(tools.downloads.w > 0.0);
        // The slot pushes extensions left and shrinks the omnibox by
        // exactly one button plus gap; the classic layout is untouched.
        let classic = toolbar(1280.0, 1.0, true, false);
        assert_eq!(tools.extensions.x, classic.extensions.x);
        assert_eq!(classic.address.w - tools.address.w, BTN + TOOLBAR_GAP);
        assert_eq!(hit(&state, tools.downloads.x + 2.0, tools.downloads.y + 2.0), Hit::Downloads);
        // Display order is newest first; hits carry absolute indices.
        assert_eq!(download_display(&state), vec![3, 2, 1, 0]);
        state.downloads_open = true;
        let rect = downloads_rect(&state);
        let row0 = download_row_rect(&state, 0);
        assert_eq!(row0.y, rect.y + dip(DOWNLOADS_HEADER_H));
        // First row is the errored download (index 3): Retry, then Remove.
        let cells = download_action_rects(&state, 0, &state.downloads[3]);
        assert_eq!(cells.len(), 2);
        assert_eq!(hit(&state, cells[0].1.x + 2.0, cells[0].1.y + 2.0), Hit::DownloadRetry(3));
        assert_eq!(hit(&state, cells[1].1.x + 2.0, cells[1].1.y + 2.0), Hit::DownloadRemove(3));
        // Second row (index 2, progressing): Cancel only.
        let cells = download_action_rects(&state, 1, &state.downloads[2]);
        assert_eq!(hit(&state, cells[0].1.x + 2.0, cells[0].1.y + 2.0), Hit::DownloadCancel(2));
        // Row body and footer.
        assert_eq!(hit(&state, row0.x + 30.0, row0.y + 10.0), Hit::Panel);
        let footer = downloads_footer_rect(&state);
        assert_eq!(hit(&state, footer.x + 30.0, footer.y + 10.0), Hit::DownloadsAll);
        // Outside the bubble the press falls through to the page.
        assert_eq!(hit(&state, 40.0, 500.0), Hit::Content);
    }

    #[test]
    fn bookmark_editor_model_and_hits() {
        // Prefill: the page title, caret at the end; an empty folder
        // label falls back to the bar, as the store models it.
        let mut editor = BookmarkEditor::new("https://a.test", "A Page", "", true);
        assert_eq!(editor.name, "A Page");
        assert_eq!(editor.cursor, 6);
        assert_eq!(editor.folder, "Bookmarks bar");
        assert_eq!(editor.title(), "Bookmark added");
        editor.backspace();
        assert_eq!(editor.name, "A Pag");
        editor.insert('e');
        editor.insert('!');
        assert_eq!(editor.name, "A Page!");
        editor.move_cursor(-100);
        assert_eq!(editor.cursor, 0);
        editor.backspace();
        assert_eq!(editor.name, "A Page!");
        // Done with a cleared field stores the URL as the label.
        let mut cleared = BookmarkEditor::new("https://a.test", "", "Bar", false);
        assert_eq!(cleared.title(), "Edit bookmark");
        assert_eq!(cleared.applied_title(), "https://a.test");
        cleared.name = "  Notes  ".into();
        assert_eq!(cleared.applied_title(), "Notes");

        let fonts = FontBook::bundled();
        let mut state = test_state(&fonts, 1280.0, 800.0, false);
        state.tabs = plain_tabs(1);
        state.bookmark_editor = Some(BookmarkEditor::new("https://a.test", "A Page", "Bar", true));
        let (remove, done) = bookmark_editor_buttons(&state);
        assert_eq!(hit(&state, remove.x + 2.0, remove.y + 2.0), Hit::BookmarkRemove);
        assert_eq!(hit(&state, done.x + 2.0, done.y + 2.0), Hit::BookmarkDone);
        let field = bookmark_editor_field(&state);
        assert_eq!(hit(&state, field.x + 4.0, field.y + 4.0), Hit::Panel);
        // The star stays live as the toggle while the editor is open.
        let tools = state_tools(&state);
        assert_eq!(hit(&state, tools.star.x + 2.0, tools.star.y + 2.0), Hit::Star);
    }

    #[test]
    fn zoom_bubble_hits_and_percent() {
        assert_eq!(zoom_percent(1.0), "100%");
        assert_eq!(zoom_percent(1.25), "125%");
        assert_eq!(zoom_percent(0.8), "80%");
        let fonts = FontBook::bundled();
        let mut state = test_state(&fonts, 1280.0, 800.0, false);
        state.tabs = plain_tabs(1);
        state.zoom_bubble = Some(1.5);
        let cells = zoom_bubble_cells(&state);
        assert_eq!(hit(&state, cells[0].x + 2.0, cells[0].y + 2.0), Hit::Zoom(-1));
        assert_eq!(hit(&state, cells[1].x + 2.0, cells[1].y + 2.0), Hit::Zoom(1));
        assert_eq!(hit(&state, cells[2].x + 2.0, cells[2].y + 2.0), Hit::Zoom(0));
        // The percent label between the steppers is inert card.
        let mid = (cells[0].right() + cells[1].x) / 2.0;
        assert_eq!(hit(&state, mid, cells[0].y + 2.0), Hit::Panel);
    }

    #[test]
    fn clear_data_model_and_dialog_hits() {
        let mut clear = ClearData::new();
        assert_eq!(clear.range, 0);
        assert!(clear.any_selected());
        assert_eq!(
            clear.spec(),
            "mithu://do?op=clear-data&range=hour&types=history,downloads,site&back=mithu://settings/privacy"
        );
        clear.range = 4;
        clear.toggle(1);
        assert!(!clear.selected(1));
        assert_eq!(
            clear.spec(),
            "mithu://do?op=clear-data&range=all&types=history,site&back=mithu://settings/privacy"
        );

        let fonts = FontBook::bundled();
        let mut state = test_state(&fonts, 1280.0, 800.0, false);
        state.tabs = plain_tabs(1);
        state.clear_data = Some(ClearData::new());
        let rect = clear_data_rect(&state);
        let range2 = clear_range_rect(rect, 2);
        assert_eq!(hit(&state, range2.x + 10.0, range2.y + 5.0), Hit::ClearRange(2));
        let type1 = clear_type_rect(rect, 1);
        assert_eq!(hit(&state, type1.x + 10.0, type1.y + 5.0), Hit::ClearToggle(1));
        let (cancel, confirm) = clear_button_rects(rect);
        assert_eq!(hit(&state, cancel.x + 2.0, cancel.y + 2.0), Hit::ClearCancel);
        assert_eq!(hit(&state, confirm.x + 2.0, confirm.y + 2.0), Hit::ClearConfirm);
        // With nothing selected the confirm cell is inert card.
        let mut none = ClearData::new();
        none.toggle(0);
        none.toggle(1);
        none.toggle(2);
        state.clear_data = Some(none);
        assert_eq!(hit(&state, confirm.x + 2.0, confirm.y + 2.0), Hit::Panel);
        // The dialog is modal: presses anywhere else are swallowed.
        assert_eq!(hit(&state, 4.0, 4.0), Hit::Panel);
        assert_eq!(hit(&state, 640.0, 790.0), Hit::Panel);
    }

    #[test]
    fn new_surfaces_paint_without_panicking() {
        let fonts = FontBook::bundled();
        let mut state = test_state(&fonts, 1280.0, 800.0, false);
        state.tabs = plain_tabs(1);
        let (w, h) = (1280u32, 800u32);
        let mut pixels = vec![0u32; (w * h) as usize];
        state.downloads = sample_downloads();
        state.downloads_open = true;
        paint(&mut pixels, w, h, &state);
        state.bookmark_editor = Some(BookmarkEditor::new("https://a.test", "A Page", "Bar", true));
        paint(&mut pixels, w, h, &state);
        state.zoom_bubble = Some(0.8);
        paint(&mut pixels, w, h, &state);
        state.clear_data = Some(ClearData::new());
        paint(&mut pixels, w, h, &state);
        // The modal dialog covers the frame: its card centre is painted.
        let rect = clear_data_rect(&state);
        let cx = (rect.x + rect.w / 2.0) as u32;
        let cy = (rect.y + 10.0) as u32;
        assert_ne!(pixels[(cy * w + cx) as usize], 0);
    }
    fn tab_paint(title: &str, url: &str, pinned: bool) -> TabPaint {
        TabPaint {
            title: title.into(),
            url: url.into(),
            favicon: None,
            group: 0,
            group_name: String::new(),
            collapsed: false,
            pinned,
        }
    }

    #[test]
    fn pinned_tabs_are_compact_and_lead_the_strip() {
        let tabs = vec![
            tab_paint("Alpha", "https://a.example", true),
            tab_paint("Beta", "https://b.example", true),
            tab_paint("Gamma", "https://c.example", false),
            tab_paint("Delta", "https://d.example", false),
        ];
        let geom = tab_layout(1280.0, &tabs, 1.0, 0.0);
        // Pinned tabs sit at the strip's left at the minimum width,
        // stepped like every other tab, before the unpinned region.
        assert_eq!(geom.tabs[0].view.x, snap(TABS_LEFT, 1.0));
        assert_eq!(geom.tabs[0].view.w, snap(TAB_MIN_W, 1.0));
        assert_eq!(geom.tabs[1].view.x - geom.tabs[0].view.x, snap(TAB_MIN_W - TAB_OVERLAP, 1.0));
        assert_eq!(geom.tabs[2].view.x - geom.tabs[1].view.x, snap(TAB_MIN_W - TAB_OVERLAP, 1.0));
        // No close button and no title on a pinned tab; the favicon is
        // centred in the body.
        assert_eq!(geom.tabs[0].close.w, 0.0);
        assert_eq!(geom.tabs[0].title_left, geom.tabs[0].title_right);
        let body_mid = geom.tabs[0].view.x + snap(TAB_EXTENSION, 1.0) + snap(TAB_MIN_W - 2.0 * TAB_EXTENSION, 1.0) / 2.0;
        assert!((geom.tabs[0].favicon.center().0 - body_mid).abs() <= 1.0);
        // Unpinned tabs keep the standard rendering.
        assert_eq!(geom.tabs[2].view.w, snap(TAB_STANDARD_W, 1.0));
        assert!(geom.tabs[2].close.w > 0.0);
        assert!(geom.max_scroll <= 0.0);
    }

    #[test]
    fn middle_click_ignores_pinned_tabs() {
        let fonts = FontBook::bundled();
        let mut state = test_state(&fonts, 1280.0, 800.0, false);
        state.tabs = vec![
            tab_paint("Alpha", "https://a.example", true),
            tab_paint("Beta", "https://b.example", false),
        ];
        let tabs = tab_layout(1280.0, &state.tabs, 1.0, 0.0).tabs;
        let (x0, y0) = tabs[0].rect.center();
        assert_eq!(hit_with_button(&state, x0, y0, PointerButton::Middle), Hit::None);
        let (x1, y1) = tabs[1].rect.center();
        assert_eq!(hit_with_button(&state, x1, y1, PointerButton::Middle), Hit::CloseTab(1));
        // A primary press on the pinned tab still activates it.
        assert_eq!(hit(&state, x0, y0), Hit::Tab(0));
    }

    #[test]
    fn tab_drag_stops_at_the_pinned_boundary() {
        let fonts = FontBook::bundled();
        let mut state = test_state(&fonts, 1280.0, 800.0, false);
        state.tabs = vec![
            tab_paint("P0", "", true),
            tab_paint("P1", "", true),
            tab_paint("U2", "", false),
            tab_paint("U3", "", false),
            tab_paint("U4", "", false),
        ];
        let tabs = tab_layout(1280.0, &state.tabs, 1.0, 0.0).tabs;
        // A pinned tab dragged far right can only swap within the
        // pinned region: it lands at index 1 at most.
        let (cx, _) = tabs[0].view.center();
        let mut drag = TabDrag::begin(&state, 0, cx).expect("pinned drag");
        assert!(drag.move_to(cx + 600.0));
        assert_eq!(drag.target_index(&state), 1);
        assert_eq!(drag.finish(&state), Some((0, 1)));
        // An unpinned tab dragged far left stops at the first
        // unpinned slot: its pinned state cannot change by dragging.
        let (cx, _) = tabs[4].view.center();
        let mut drag = TabDrag::begin(&state, 4, cx).expect("unpinned drag");
        assert!(drag.move_to(cx - 2000.0));
        assert_eq!(drag.target_index(&state), 2);
        let (cx, _) = tabs[2].view.center();
        let mut drag = TabDrag::begin(&state, 2, cx).expect("unpinned drag");
        assert!(drag.move_to(cx - 2000.0));
        assert_eq!(drag.target_index(&state), 2);
        assert_eq!(drag.finish(&state), None);
        // While a pinned tab is dragged, the unpinned tabs never move.
        let mut drag = TabDrag::begin(&state, 0, tabs[0].view.center().0).expect("pinned drag");
        assert!(drag.move_to(tabs[0].view.center().0 + 600.0));
        state.tab_drag = Some(drag);
        let shifted = strip_layout(&state).tabs;
        assert_eq!(shifted[2].view.x, tabs[2].view.x);
        assert_eq!(shifted[4].view.x, tabs[4].view.x);
    }

    #[test]
    fn overflow_scrolls_instead_of_shrinking_below_the_minimum() {
        let tabs = plain_tabs(60);
        let geom = tab_layout(1280.0, &tabs, 1.0, 0.0);
        assert!(geom.max_scroll > 0.0);
        // Visible tabs keep the minimum width; the first sits at the
        // viewport's left edge, right of the scroll button.
        assert_eq!(geom.tabs[0].view.x, snap(TABS_LEFT + SCROLL_ZONE, 1.0));
        assert!(geom.tabs.iter().filter(|g| g.view.w > 0.0).all(|g| g.view.w == snap(TAB_MIN_W, 1.0)));
        // Tabs past the viewport have no geometry at all.
        assert_eq!(geom.tabs[59].view.w, 0.0);
        // Scrolling is quantized to whole tab steps.
        assert_eq!(tab_layout(1280.0, &tabs, 1.0, 30.0).applied_scroll, TAB_MIN_W - TAB_OVERLAP);
        assert_eq!(tab_layout(1280.0, &tabs, 1.0, -50.0).applied_scroll, 0.0);
        // At the maximum offset the last tab is fully in view and the
        // offset clamps there.
        let end = tab_layout(1280.0, &tabs, 1.0, 1.0e6);
        assert_eq!(end.applied_scroll, end.max_scroll);
        assert!(end.tabs[59].view.w > 0.0);
        assert!(end.tabs[59].rect.right() <= end.plus.x + 1.0);
        // A strip that fits does not overflow (the classic layout).
        let fits = tab_layout(1280.0, &plain_tabs(30), 1.0, 0.0);
        assert_eq!(fits.max_scroll, 0.0);
        assert_eq!(fits.tabs[0].view.x, snap(TABS_LEFT, 1.0));
    }

    #[test]
    fn overflow_hit_testing_follows_the_scroll_offset() {
        let fonts = FontBook::bundled();
        let mut state = test_state(&fonts, 1280.0, 800.0, false);
        state.tabs = plain_tabs(60);
        state.tab_scroll = max_tab_scroll(&state);
        let geom = tab_layout(1280.0, &state.tabs, 1.0, state.tab_scroll);
        // The last tab, scrolled into view, hits as itself.
        let (cx, cy) = geom.tabs[59].rect.center();
        assert_eq!(hit(&state, cx, cy), Hit::Tab(59));
        // A tab scrolled out of view cannot be hit where it would
        // have been unscrolled.
        let start = tab_layout(1280.0, &state.tabs, 1.0, 0.0);
        let (ox, oy) = start.tabs[59].rect.center();
        assert_ne!(hit(&state, ox, oy), Hit::Tab(59));
        // The scroll buttons flank the region. At the maximum offset
        // the right button is at its end: it paints greyed and is
        // inert, so the press falls through instead of scrolling
        // nowhere (this assertion used to expect TabScroll(1) here,
        // which contradicted the painted disabled state).
        let (lx, ly) = geom.scroll_btns[0].center();
        assert_eq!(hit(&state, lx, ly), Hit::TabScroll(-1));
        let (rx, ry) = geom.scroll_btns[1].center();
        assert_ne!(hit(&state, rx, ry), Hit::TabScroll(1));
        // At zero offset the mirror holds: left inert, right live.
        state.tab_scroll = 0.0;
        let start_geom = tab_layout(1280.0, &state.tabs, 1.0, 0.0);
        let (lx, ly) = start_geom.scroll_btns[0].center();
        assert_ne!(hit(&state, lx, ly), Hit::TabScroll(-1));
        let (rx, ry) = start_geom.scroll_btns[1].center();
        assert_eq!(hit(&state, rx, ry), Hit::TabScroll(1));
    }

    #[test]
    fn tab_scroll_to_visible_brings_the_active_tab_into_view() {
        let fonts = FontBook::bundled();
        let mut state = test_state(&fonts, 1280.0, 800.0, false);
        state.tabs = plain_tabs(60);
        // Already visible: the offset is untouched.
        state.active = 10;
        assert_eq!(tab_scroll_to_visible(&state), 0.0);
        // The last tab needs the full scroll range.
        state.active = 59;
        let offset = tab_scroll_to_visible(&state);
        assert!(offset > 0.0);
        state.tab_scroll = offset;
        let geom = tab_layout(1280.0, &state.tabs, 1.0, state.tab_scroll);
        assert!(geom.tabs[59].view.w > 0.0);
        assert!(geom.tabs[59].rect.right() <= geom.plus.x + 1.0);
        // From the far end, activating the first tab scrolls back.
        state.active = 0;
        assert_eq!(tab_scroll_to_visible(&state), 0.0);
        // No overflow, no scroll.
        state.tabs = plain_tabs(3);
        state.tab_scroll = 0.0;
        assert_eq!(tab_scroll_to_visible(&state), 0.0);
    }

    #[test]
    fn tab_search_matches_filter_by_title_and_url() {
        let tabs = vec![
            tab_paint("GitHub - mithu", "https://github.com/foisalislambd/mithu", false),
            tab_paint("Rust Programming Language", "https://www.rust-lang.org/", false),
            tab_paint("Example News", "https://git.example.com/news", false),
        ];
        assert_eq!(tab_search_matches(&tabs, "git"), vec![0, 2]);
        assert_eq!(tab_search_matches(&tabs, "GIT"), vec![0, 2]);
        assert_eq!(tab_search_matches(&tabs, "rust"), vec![1]);
        assert_eq!(tab_search_matches(&tabs, ""), vec![0, 1, 2]);
        assert_eq!(tab_search_matches(&tabs, "  "), vec![0, 1, 2]);
        assert!(tab_search_matches(&tabs, "zzz").is_empty());
    }

    #[test]
    fn tab_search_hit_rows_follow_the_filter() {
        let fonts = FontBook::bundled();
        let mut state = test_state(&fonts, 1280.0, 800.0, false);
        state.tabs = vec![
            tab_paint("GitHub - mithu", "https://github.com/foisalislambd/mithu", false),
            tab_paint("Rust Programming Language", "https://www.rust-lang.org/", false),
            tab_paint("Example News", "https://git.example.com/news", false),
        ];
        state.tab_search = true;
        state.tab_search_query = "git".into();
        let search = tab_layout(1280.0, &state.tabs, 1.0, 0.0).search;
        let row0 = tab_search_row_rect(&state, search, 0);
        let (x, y) = row0.center();
        assert_eq!(hit(&state, x, y), Hit::Tab(0));
        let row1 = tab_search_row_rect(&state, search, 1);
        let (x, y) = row1.center();
        assert_eq!(hit(&state, x, y), Hit::Tab(2));
        // The filter field itself swallows the press.
        let input = tab_search_input_rect(&state, search);
        let (x, y) = input.center();
        assert_eq!(hit(&state, x, y), Hit::Panel);
        // No query: rows are the tab order again.
        state.tab_search_query = String::new();
        let (x, y) = row1.center();
        assert_eq!(hit(&state, x, y), Hit::Tab(1));
    }

    #[test]
    fn tab_search_panel_caps_at_the_window_bottom() {
        let fonts = FontBook::bundled();
        let mut state = test_state(&fonts, 1280.0, 400.0, false);
        state.tabs = plain_tabs(40);
        state.tab_search = true;
        let search = tab_layout(1280.0, &state.tabs, 1.0, 0.0).search;
        let panel = tab_search_rect(&state, search);
        // Forty rows would run ~900 DIP past the bottom of a 400-DIP
        // window; the panel stops at the window's edge instead.
        assert!(panel.y + panel.h <= 400.0 - dip(8.0) + 0.5, "panel bottom {}", panel.y + panel.h);
        let visible = tab_search_rows_that_fit(panel);
        assert!(visible > 0 && visible < 40);
        // The last visible row still hits its tab...
        let row = tab_search_row_rect(&state, search, visible - 1);
        let (x, y) = row.center();
        assert_eq!(hit(&state, x, y), Hit::Tab(visible - 1));
        // ...and the first clipped row is not clickable as a tab.
        let below = tab_search_row_rect(&state, search, visible);
        let (x, y) = below.center();
        assert_ne!(hit(&state, x, y), Hit::Tab(visible));
    }

    #[test]
    fn app_menu_shifts_up_to_fit_a_shorter_window() {
        let fonts = FontBook::bundled();
        let mut labels: Vec<String> = (0..19).map(|i| format!("Item {i}")).collect();
        labels.insert(3, String::new());
        labels.insert(9, String::new());
        let mut state = test_state(&fonts, 1280.0, 800.0, false);
        state.menu_labels = labels;
        let tall = menu_rect(&state, Popup::App);
        assert!(tall.y + tall.h <= 800.0);
        // In a 660-DIP window the unshifted card (~650 DIP tall)
        // would end past the bottom edge, taking Settings and Exit
        // off-screen; the rect shifts up so it fits exactly.
        state.height = 660.0;
        let short = menu_rect(&state, Popup::App);
        assert_eq!(short.h, tall.h);
        assert!(short.y < tall.y, "menu did not shift up");
        assert!(short.y + short.h <= 660.0 - dip(8.0) + 0.5, "menu bottom {}", short.y + short.h);
    }

    #[test]
    fn submenu_shifts_up_to_fit_the_window() {
        let fonts = FontBook::bundled();
        let mut state = test_state(&fonts, 1280.0, 800.0, false);
        state.menu_labels = vec!["New tab".into(), "Help".into()];
        state.submenu_labels = (0..12).map(|i| format!("Topic {i}")).collect();
        // A parent menu sitting low in the window: the unclamped
        // submenu would end ~340 DIP past the bottom edge.
        let parent = Rect { x: 900.0, y: 700.0, w: dip(360.0), h: dip(200.0) };
        let sub = submenu_rect(&state, parent, 1);
        assert!(sub.y + sub.h <= 800.0 - dip(8.0) + 0.5, "submenu bottom {}", sub.y + sub.h);
    }

    #[test]
    fn clear_data_dialog_fits_a_short_window() {
        let fonts = FontBook::bundled();
        let state = test_state(&fonts, 1280.0, 800.0, false);
        let tall = clear_data_rect(&state);
        assert!(tall.y + tall.h <= 800.0);
        // At 500 DIP the centered card used to end below the window,
        // its buttons unclickable; now it rises to fit.
        let state = test_state(&fonts, 1280.0, 500.0, false);
        let short = clear_data_rect(&state);
        assert!(short.y + short.h <= 500.0 - dip(8.0) + 0.5, "dialog bottom {}", short.y + short.h);
    }

    #[test]
    fn menu_zoom_percent_cell_is_inert() {
        let fonts = FontBook::bundled();
        let mut state = test_state(&fonts, 1280.0, 800.0, false);
        state.menu = Some(Popup::App);
        state.menu_labels = vec!["Zoom\t100%".into()];
        let rect = menu_rect(&state, Popup::App);
        let row_y = rect.y + dip(8.0) + dip(16.0);
        // The percentage is a painted label with no border: pressing
        // it must not reset the zoom (Hit::Zoom(0) is the bubble's
        // Reset), so it swallows the press as panel background.
        let percent_x = rect.right() - dip(164.0) + dip(28.0) + dip(26.0);
        assert_eq!(hit(&state, percent_x, row_y), Hit::Panel);
        // The bordered neighbours still work.
        let minus_x = rect.right() - dip(164.0) + dip(14.0);
        assert_eq!(hit(&state, minus_x, row_y), Hit::Zoom(-1));
        let plus_x = rect.right() - dip(164.0) + dip(80.0) + dip(14.0);
        assert_eq!(hit(&state, plus_x, row_y), Hit::Zoom(1));
    }

    #[test]
    fn caret_scroll_keeps_the_caret_in_view() {
        // Short text never scrolls.
        assert_eq!(caret_scroll(0.0, 100.0), 0.0);
        assert_eq!(caret_scroll(100.0, 100.0), 0.0);
        // Past the right edge the text shifts just enough to keep the
        // caret at the edge.
        assert_eq!(caret_scroll(250.0, 100.0), 150.0);
    }

    #[test]
    fn maximized_window_draws_the_restore_glyph() {
        let fonts = FontBook::bundled();
        let (w, h) = (500u32, 140u32);
        let render = |maximized: bool| {
            let mut state = test_state(&fonts, w as f32, h as f32, false);
            state.maximized = maximized;
            let mut pixels = vec![0u32; (w * h) as usize];
            paint(&mut pixels, w, h, &state);
            pixels
        };
        let maximize = render(false);
        let restore = render(true);
        // The middle caption button (x in [w-92, w-46], y in [0, 34])
        // is the only thing that changes.
        let region = |px: &[u32]| -> Vec<u32> {
            (0..34)
                .flat_map(|y| ((w - 92) as usize..(w - 46) as usize).map(move |x| px[y * w as usize + x]))
                .collect()
        };
        assert_ne!(region(&maximize), region(&restore));
        // The button still reports Maximize (the toggle action).
        let mut state = test_state(&fonts, w as f32, h as f32, false);
        state.maximized = true;
        assert_eq!(hit(&state, w as f32 - 69.0, 17.0), Hit::Maximize);
    }

    #[test]
    fn popup_progress_eases_out_and_rests_at_one() {
        let now = std::time::Instant::now();
        // No entrance in flight is the resting state.
        assert_eq!(popup_progress(None, now), 1.0);
        assert!(!popup_animating(None, now));
        // The first frame of an entrance is fully un-progressed, and
        // the entrance is still running.
        assert_eq!(popup_progress(Some(now), now), 0.0);
        assert!(popup_animating(Some(now), now));
        // Ease-out: halfway through the clock, more than half the
        // slide is done; the progress is monotonic in between.
        let mid = popup_progress(
            Some(now),
            now + std::time::Duration::from_millis(POPUP_SLIDE_MS / 2),
        );
        assert!(mid > 0.5 && mid < 1.0);
        let quarter = popup_progress(
            Some(now),
            now + std::time::Duration::from_millis(POPUP_SLIDE_MS / 4),
        );
        assert!(quarter < mid);
        // At and past the duration the entrance has completed, exactly.
        let done = now + std::time::Duration::from_millis(POPUP_SLIDE_MS);
        assert_eq!(popup_progress(Some(now), done), 1.0);
        assert!(!popup_animating(Some(now), done));
        assert_eq!(
            popup_progress(Some(now), now + std::time::Duration::from_secs(5)),
            1.0
        );
    }

    #[test]
    fn popup_slide_moves_paint_but_never_hit_testing() {
        let fonts = FontBook::bundled();
        let (w, h) = (1280u32, 800u32);
        let render = |progress: f32| {
            let mut state = test_state(&fonts, w as f32, h as f32, false);
            state.menu = Some(Popup::App);
            state.menu_labels = vec!["New tab\tCtrl+T".into(), "Settings".into()];
            state.popup_progress = progress;
            let mut pixels = vec![0u32; (w * h) as usize];
            paint(&mut pixels, w, h, &state);
            pixels
        };
        // Mid-entrance the menu paints somewhere else; at rest the
        // slide offset is exactly zero.
        assert_ne!(render(0.0), render(1.0));
        let mut resting = test_state(&fonts, w as f32, h as f32, false);
        resting.popup_progress = 1.0;
        assert_eq!(popup_dy(&resting), 0.0);
        // Hit testing is computed from resting geometry at every
        // progress value: the same points report the same hits.
        let mut state = test_state(&fonts, w as f32, h as f32, false);
        state.menu = Some(Popup::App);
        state.menu_labels = vec!["New tab\tCtrl+T".into(), "Settings".into()];
        state.popup_progress = 0.0;
        let hits_at_start: Vec<Hit> = (0..w as usize)
            .step_by(37)
            .flat_map(|x| (0..h as usize).step_by(31).map(move |y| (x, y)))
            .map(|(x, y)| hit(&state, x as f32, y as f32))
            .collect();
        state.popup_progress = 1.0;
        let hits_at_rest: Vec<Hit> = (0..w as usize)
            .step_by(37)
            .flat_map(|x| (0..h as usize).step_by(31).map(move |y| (x, y)))
            .map(|(x, y)| hit(&state, x as f32, y as f32))
            .collect();
        assert_eq!(hits_at_start, hits_at_rest);
        // A point on the first row at its resting place hits that row
        // even on the entrance's first frame.
        let rect = menu_rect(&state, Popup::App);
        assert_eq!(hit(&state, rect.x + 20.0, rect.y + 24.0), Hit::MenuItem(0));
    }

    #[test]
    fn find_caret_paints_only_with_keyboard_focus() {
        let fonts = FontBook::bundled();
        let (w, h) = (1280u32, 800u32);
        let render = |focused: bool| {
            let mut state = test_state(&fonts, w as f32, h as f32, false);
            state.find_open = true;
            state.find_focused = focused;
            state.find_query = "abc".into();
            let mut pixels = vec![0u32; (w * h) as usize];
            paint(&mut pixels, w, h, &state);
            pixels
        };
        let unfocused = render(false);
        let focused = render(true);
        assert_ne!(unfocused, focused);
        // The only difference is inside the find bar itself.
        let mut state = test_state(&fonts, w as f32, h as f32, false);
        state.find_open = true;
        let rect = find_rect(&state);
        for y in 0..h as usize {
            for x in 0..w as usize {
                if unfocused[y * w as usize + x] != focused[y * w as usize + x] {
                    assert!(
                        x as f32 >= rect.x - 2.0
                            && x as f32 <= rect.right() + 2.0
                            && y as f32 >= rect.y - 2.0
                            && y as f32 <= rect.bottom() + 2.0,
                        "caret paint leaked outside the find bar at ({x}, {y})"
                    );
                }
            }
        }
    }

    #[test]
    fn tab_search_input_wears_the_focus_ring() {
        let fonts = FontBook::bundled();
        let (w, h) = (1280u32, 800u32);
        let mut state = test_state(&fonts, w as f32, h as f32, false);
        state.tab_search = true;
        let mut pixels = vec![0u32; (w * h) as usize];
        paint(&mut pixels, w, h, &state);
        // The pill's top edge carries the primary focus ring.
        let anchor = tab_layout(state.width, &state.tabs, state.scale, state.tab_scroll).search;
        let input = tab_search_input_rect(&state, anchor);
        let cx = (input.x + input.w / 2.0) as usize;
        let top = input.y as usize;
        let ring = (0..3).any(|dy| pixels[(top + dy) * w as usize + cx] == LIGHT.primary);
        assert!(ring, "no primary ring on the tab-search input's top edge");
    }

    fn rel_luminance(c: u32) -> f64 {
        let f = |v: u32| {
            let v = v as f64 / 255.0;
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * f((c >> 16) & 0xFF) + 0.7152 * f((c >> 8) & 0xFF) + 0.0722 * f(c & 0xFF)
    }

    fn contrast(a: u32, b: u32) -> f64 {
        let (la, lb) = (rel_luminance(a), rel_luminance(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    #[test]
    fn palette_text_pairs_meet_wcag_aa() {
        // Every foreground/background pair the frame actually paints
        // text with, at UI sizes (12-15 DIP), must clear WCAG AA's
        // 4.5:1 for normal text. (Disabled-state text is exempt and
        // not listed.)
        for p in [&LIGHT, &DARK] {
            for (fg, bg, what) in [
                (p.text, p.toolbar, "text on toolbar"),
                (p.text, p.frame, "text on frame"),
                (p.text, p.omnibox, "text on omnibox"),
                (p.text, p.popup, "text on popup"),
                (p.text, p.tab_hover, "text on tab hover"),
                (p.text_secondary, p.toolbar, "secondary on toolbar"),
                (p.text_secondary, p.frame, "secondary on frame"),
                (p.text_secondary, p.omnibox, "secondary on omnibox"),
                (p.text_secondary, p.popup, "secondary on popup"),
                (p.text_secondary, p.tab_hover, "secondary on tab hover"),
                (p.primary, p.toolbar, "primary on toolbar"),
                (p.primary, p.popup, "primary on popup"),
                (p.tooltip_text, p.tooltip, "tooltip text"),
            ] {
                assert!(contrast(fg, bg) >= 4.5, "{what}: {:.2}:1", contrast(fg, bg));
            }
        }
        // Button text on the primary fill, both themes (the dark
        // on-primary is the literal the bubbles paint with).
        assert!(contrast(rgb(0xFF, 0xFF, 0xFF), LIGHT.primary) >= 4.5);
        assert!(contrast(rgb(0x06, 0x2E, 0x6F), DARK.primary) >= 4.5);
        // Group-name chips paint white text on the group colour.
        for color in GROUP_COLOR {
            assert!(
                contrast(rgb(0xFF, 0xFF, 0xFF), color) >= 4.5,
                "group chip {color:06X}"
            );
        }
    }
}

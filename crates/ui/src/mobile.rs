//! Mobile frame painted in the shape of the Chromium browser on Android
//! phones, sharing the desktop frame's painter architecture (one `State`,
//! one `paint`, one `hit`) and its GM3 tokens, without another browser's
//! name or mark.
//!
//! The layout follows Chrome for Android on a phone in portrait:
//!
//! - The only chrome band is the **top toolbar** (56 DIP). Chrome for
//!   Android's default is the top bar; there is no bottom toolbar and no
//!   tab strip on phones. The omnibox pill (48 DIP) takes the width left
//!   by two 48 DIP buttons: the tab-count button and the overflow (⋮)
//!   button. Back, forward, and reload live in the overflow menu and on
//!   the system Back button, as they do in the reference.
//! - Touch targets are 48 DIP (the Material minimum Chrome's Android
//!   buttons use); toolbar icons are 24 DIP.
//! - The overflow menu is a large card (corner radius 24 DIP)
//!   anchored at the toolbar's top-right, overlapping the bar: an
//!   icon action row of five circular buttons (back, forward,
//!   bookmark, download page, reload — the reference build's main
//!   menu icon row, in its order) over 52 DIP list rows in the
//!   reference's groups, with an inset divider between groups. The
//!   list scrolls inside the capped sheet under the fixed icon row.
//! - The toolbar is a scroll-aware browser control: the shell feeds
//!   content scroll into [`State::toolbar_hidden`] and the bar
//!   translates off the top as the page scrolls down, snapping back or
//!   away when the gesture settles — the reference's browser-controls
//!   behaviour, modelled as state the host drives.
//! - Tabs open in a full-screen **tab switcher**: the reference
//!   build's top bar (an accent new-tab button, a centred segmented
//!   toggle, an overflow button, and a "Search your tabs" pill)
//!   over a two-column grid of cards — a 40 DIP header strip
//!   (favicon, title, close) over a thumbnail area, the whole card
//!   rounded at 24 DIP, the selected card filled with the accent
//!   colour. Normal and private tabs live in two separate lists
//!   behind the segmented toggle, and the private list always
//!   paints dark, as the reference's incognito switcher does.
//! - The frame's glyphs are solid material-style silhouettes drawn
//!   by this module's own path painter ([`Glyph`]), not the desktop
//!   frame's outline set: the reference's icons are filled shapes,
//!   and thin outlines are the fastest way to not look like it.
//! - While the omnibox is focused it expands across the toolbar (the
//!   tab and menu buttons hide; a search glyph leads the pill and a
//!   clear button trails it while there is text) and the suggestion
//!   dropdown hangs full-width under the toolbar in 60 DIP rows.
//! - A 3 DIP progress line sits at the top of the page while loading.
//!
//! The internal new-tab document is the shared `mithu://newtab` page in
//! the web view, exactly as on desktop; this frame paints no page
//! content. The raster helpers below mirror `chrome`'s (they are private
//! there); both modules rasterize with tiny-skia into a `u32` buffer.

use mithu_text::{FontBook, Glyph as TextGlyph, glyph_top};
use resvg::tiny_skia::{self as sk, FillRule, Mask, Path, PathBuilder, Transform};

use crate::chrome::{Secure, Suggestion, SuggestionKind};

const fn rgb(r: u32, g: u32, b: u32) -> u32 {
    (r << 16) | (g << 8) | b
}

// Layout constants (DIP), following the Android reference.

/// Top toolbar height on phones.
pub const TOOLBAR_H: f32 = 56.0;
/// Minimum touch target: toolbar buttons, menu rows, card close hits.
pub const TOUCH: f32 = 48.0;
/// Omnibox pill height inside the toolbar.
const OMNIBOX_H: f32 = 48.0;
/// Toolbar icon size.
const ICON: f32 = 24.0;
/// Horizontal margin around the omnibox pill.
const BAR_MARGIN: f32 = 8.0;
/// Loading progress line height, at the top of the page.
const PROGRESS_H: f32 = 3.0;
/// Overflow menu row height and its top icon-row height. The list
/// row is `?attr/listItemHeight` (48) plus the item style's vertical
/// padding, which measures 52 DIP on the reference build; the icon
/// row zone is 72 DIP with the circular buttons centred in it.
const MENU_ROW: f32 = 52.0;
const MENU_ICON_ROW_H: f32 = 72.0;
/// The slot a group divider occupies in the overflow menu: the
/// reference's divider item is 5 DIP of padding, the 1 DIP rule, and
/// 5 DIP of padding (`overflow_menu_divider_line_padding`).
const MENU_DIVIDER_H: f32 = 11.0;
/// The menu card's corner radius (`popup_bg_corner_radius_24dp`).
const MENU_RADIUS: f32 = 24.0;
/// Diameter of the menu icon row's circular buttons, as measured on
/// the reference build (its icon-row buttons sit on filled circles).
const MENU_CIRCLE: f32 = 42.0;
/// The menu card's top edge: the reference's popup is anchored at
/// its toolbar button and overlaps the toolbar band.
const MENU_TOP: f32 = 6.0;
/// Omnibox suggestion row height. The reference uses one 60 DIP row
/// (`omnibox_suggestion_height`) for one- and two-line rows alike.
const SUGGESTION_ROW: f32 = 60.0;
/// Card corner radius for the suggestion dropdown.
const CARD_RADIUS: f32 = 16.0;
/// Tab-switcher geometry: page padding, column gap, card title bar.
/// The grid's card edge sits 16 DIP from the screen edge (the
/// reference's 8 DIP list padding plus the card's own 8 DIP margin,
/// `tab_grid_card_margin`) with a 16 DIP gap between cards.
const GRID_PAD: f32 = 16.0;
const GRID_GAP: f32 = 16.0;
const CARD_TITLE_H: f32 = 40.0;
/// Tab card corner radius (`tab_grid_card_bg_radius`).
const CARD_RADIUS_GRID: f32 = 24.0;
/// Thumbnail inset inside a switcher card, on the sides and bottom
/// (`tab_grid_card_thumbnail_margin`, ~4 DIP as measured).
const THUMB_INSET: f32 = 4.0;

const OMNIBOX_FONT: f32 = 16.0;
const MENU_FONT: f32 = 16.0;
const TITLE_FONT: f32 = 13.0;
const CARD_FONT: f32 = 14.0;
const SMALL_FONT: f32 = 12.0;

// The colour tokens are the Chromium-on-Android GM3 baseline values
// (its `color_palette.xml` semantic palette), not the desktop
// frame's: the phone surfaces follow the reference build's own
// palette, resolved per theme below. Where the reference build's
// screenshots were measured, the measured values won (the dark
// accent is its periwinkle, not the palette's primary-80).

struct Palette {
    frame: u32,
    toolbar: u32,
    omnibox: u32,
    text: u32,
    text_secondary: u32,
    disabled: u32,
    ink: (u32, u8),
    ink_pressed: (u32, u8),
    content_separator: u32,
    popup: u32,
    divider: u32,
    primary: u32,
    /// Ink on `primary` (the menu checkbox's check).
    on_primary: u32,
    tonal: u32,
    /// Overflow-menu card surface.
    menu_bg: u32,
    /// Menu icon-row circle fill (enabled / disabled).
    circle: u32,
    circle_disabled: u32,
    /// Tab-switcher card surface (also the tab-search pill).
    card: u32,
    /// Bright accent surface: the switcher's + button and the
    /// selected card.
    accent_soft: u32,
    /// Ink on `accent_soft` (the + glyph, the selected title).
    accent_ink: u32,
    /// Active segment of the switcher's segmented control.
    segment: u32,
    /// Page-placeholder fill inside a switcher thumbnail.
    page: u32,
}

const LIGHT: Palette = Palette {
    // gm3_baseline_surface_light; the switcher page is the surface.
    frame: rgb(0xFF, 0xFF, 0xFF),
    toolbar: rgb(0xFF, 0xFF, 0xFF),
    // gm3_baseline_surface_container_high_light: the pill's fill.
    omnibox: rgb(0xE9, 0xEE, 0xF6),
    // baseline_neutral_10 / baseline_neutral_variant_30.
    text: rgb(0x1F, 0x1F, 0x1F),
    text_secondary: rgb(0x44, 0x47, 0x46),
    disabled: rgb(0xA6, 0xA6, 0xA6),
    ink: (rgb(0x1F, 0x1F, 0x1F), 0x0F),
    ink_pressed: (rgb(0x1F, 0x1F, 0x1F), 0x14),
    // baseline_neutral_variant_90.
    content_separator: rgb(0xE1, 0xE3, 0xE1),
    popup: rgb(0xFF, 0xFF, 0xFF),
    divider: rgb(0xE1, 0xE3, 0xE1),
    // baseline_primary_40.
    primary: rgb(0x0B, 0x57, 0xD0),
    on_primary: rgb(0xFF, 0xFF, 0xFF),
    // gm3_baseline_surface_container_light.
    tonal: rgb(0xF0, 0xF4, 0xF9),
    menu_bg: rgb(0xFF, 0xFF, 0xFF),
    circle: rgb(0xF0, 0xF4, 0xF9),
    circle_disabled: rgb(0xE9, 0xEE, 0xF6),
    card: rgb(0xF0, 0xF4, 0xF9),
    // baseline_primary_90, with baseline_primary_30 ink.
    accent_soft: rgb(0xD3, 0xE3, 0xFD),
    accent_ink: rgb(0x08, 0x42, 0xA0),
    segment: rgb(0xFF, 0xFF, 0xFF),
    page: rgb(0xFF, 0xFF, 0xFF),
};

const DARK: Palette = Palette {
    // gm3_baseline_surface_dark (#131314; the reference build's
    // near-black, measured #121318 through screenshot compression).
    frame: rgb(0x13, 0x13, 0x14),
    toolbar: rgb(0x13, 0x13, 0x14),
    // gm3_baseline_surface_container_highest_dark (measured #333439
    // on the reference build).
    omnibox: rgb(0x33, 0x35, 0x37),
    // baseline_neutral_90 / baseline_neutral_variant_80.
    text: rgb(0xE3, 0xE3, 0xE3),
    text_secondary: rgb(0xC4, 0xC7, 0xC5),
    disabled: rgb(0x8B, 0x8B, 0x8B),
    ink: (rgb(0xFD, 0xFC, 0xFB), 0x1A),
    ink_pressed: (rgb(0xFD, 0xFC, 0xFB), 0x29),
    // baseline_neutral_variant_30.
    content_separator: rgb(0x44, 0x47, 0x46),
    // gm3_baseline_surface_container_dark: the dropdown's fill.
    popup: rgb(0x1E, 0x1F, 0x20),
    divider: rgb(0x44, 0x47, 0x46),
    // baseline_primary_80, with baseline_primary_20 ink.
    primary: rgb(0xA8, 0xC7, 0xFA),
    on_primary: rgb(0x06, 0x2E, 0x6F),
    // gm3_baseline_surface_container_dark.
    tonal: rgb(0x1E, 0x1F, 0x20),
    // default_bg_color_dark_elev_5 (neutral-10 with surface tint at
    // 14%): measured #38393E on the reference build.
    menu_bg: rgb(0x37, 0x39, 0x3D),
    // gm3_baseline_surface_container_dark (measured #1F2025).
    circle: rgb(0x1E, 0x1F, 0x20),
    // Measured on the reference build (its disabled forward button).
    circle_disabled: rgb(0x4C, 0x4D, 0x52),
    // gm3_baseline_surface_container_highest_dark (measured #333439).
    card: rgb(0x33, 0x35, 0x37),
    // Measured on the reference build: the + button and the
    // selected card's periwinkle.
    accent_soft: rgb(0xB0, 0xC6, 0xFF),
    // Measured: the selected card's title ink.
    accent_ink: rgb(0x1F, 0x35, 0x6E),
    // gm3_baseline_surface_bright_dark (measured #38393E).
    segment: rgb(0x37, 0x39, 0x3B),
    page: rgb(0x20, 0x21, 0x24),
};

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

fn unit(scale: f32) -> f32 {
    if scale.is_finite() && scale >= 1.0 {
        scale
    } else {
        1.0
    }
}

/// Logical units -> device pixels, snapped to whole pixels (the same
/// convention as `chrome`'s `snap`).
fn snap(logical: f32, scale: f32) -> f32 {
    (logical * unit(scale)).round()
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

/// One tab as the switcher and the count button need it. Favicons use
/// the desktop frame's `(width, height, RGBA bytes)` shape.
pub struct TabPaint {
    pub title: String,
    pub url: String,
    pub favicon: Option<(u32, u32, Vec<u8>)>,
    /// Private (incognito-equivalent) tab: the switcher keeps these in
    /// their own list behind the mode toggle, as the reference does.
    pub private: bool,
}

/// Everything the mobile frame paints. Owned by the host (the mobile
/// shell model), mirrored per frame like the desktop `chrome::State`.
pub struct State<'a> {
    pub width: f32,
    pub height: f32,
    pub tabs: Vec<TabPaint>,
    pub active: usize,
    /// Raw omnibox text (the URL while unfocused, the edit buffer
    /// while focused).
    pub omnibox: String,
    pub omnibox_focused: bool,
    /// Caret position in `omnibox`, in chars.
    pub cursor: usize,
    pub secure: Secure,
    pub bookmarked: bool,
    pub can_back: bool,
    pub can_forward: bool,
    pub loading: bool,
    /// Load progress 0..=1 for the line under the toolbar.
    pub progress: f32,
    pub suggestions: Vec<Suggestion>,
    /// Keyboard-chosen suggestion row, as on desktop.
    pub suggestion: Option<usize>,
    pub menu_open: bool,
    /// Overflow-menu list scroll offset (DIP), owned by the host:
    /// the sheet's list is taller than the capped sheet, as on the
    /// reference build, whose menu scrolls under its fixed icon row.
    pub menu_scroll: f32,
    /// The "Desktop site" menu checkbox state.
    pub desktop_site: bool,
    /// How much of the toolbar is currently scrolled off the top, in
    /// DIP (0 = fully shown, [`TOOLBAR_H`] = fully hidden). The host
    /// moves this with content scroll and snaps it at gesture end; it
    /// is ignored (the bar shows) while the omnibox is focused or the
    /// menu is open, matching the reference's forced-shown states.
    pub toolbar_hidden: f32,
    /// The tab switcher covers the screen.
    pub switcher: bool,
    /// The switcher is showing the private list (its mode toggle).
    pub switcher_private: bool,
    /// Switcher grid scroll offset (DIP), owned by the host.
    pub switcher_scroll: f32,
    pub pointer: (f32, f32),
    pub pressed: bool,
    pub fonts: &'a FontBook,
    /// Device pixels per logical pixel.
    pub scale: f32,
    pub dark: bool,
    /// Mithu Lite: the overflow menu keeps only the essentials.
    pub lite: bool,
}

/// The glyph set the mobile frame draws, in the reference's
/// material style: solid silhouettes on a 24 DIP grid, painted by
/// this module's own path code (see `paint_glyph`). The desktop
/// frame keeps its outline set; the phone's chrome reads as the
/// reference's only with filled glyphs, so the mobile frame does
/// not reuse them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Glyph {
    Back,
    Forward,
    Reload,
    Stop,
    Star,
    StarFilled,
    Download,
    Plus,
    Close,
    Dots,
    Search,
    Home,
    History,
    Trash,
    Sliders,
    Incognito,
    Grid,
    Tabs,
    Share,
    FindPage,
    Translate,
    Listen,
    Book,
    Settings,
    Help,
    Info,
    Lock,
    NotSecure,
    Globe,
    NewTab,
}

/// Overflow-menu entries. The first five are the sheet's icon row;
/// the rest are list rows (see [`menu_items`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MenuAction {
    Back,
    Forward,
    Reload,
    Star,
    DownloadPage,
    NewTab,
    PrivateTab,
    NewGroup,
    History,
    DeleteData,
    SiteControls,
    Downloads,
    Bookmarks,
    RecentTabs,
    Share,
    Find,
    Translate,
    Listen,
    ReadingMode,
    AddToHome,
    DesktopSite,
    Settings,
    Help,
}

/// The sheet's top icon row, in the reference build's order (back,
/// forward, bookmark this page, download page, reload). Back and
/// forward disable in place when there is nowhere to go, and reload
/// becomes stop while a page loads.
pub const MENU_ICON_ROW: [MenuAction; 5] = [
    MenuAction::Back,
    MenuAction::Forward,
    MenuAction::Star,
    MenuAction::DownloadPage,
    MenuAction::Reload,
];

/// The sheet's list rows for an edition, grouped the way the
/// reference build's main menu groups them: tab creation, then
/// browsing-data entries, then library pages, then page actions,
/// then browser-level entries, with a divider between groups.
/// `(action, label, icon)` per row. Lite keeps the essentials (tabs,
/// history, downloads, bookmarks, share, find, settings, help) in
/// the same relative order and grouping.
fn menu_groups(lite: bool) -> Vec<Vec<(MenuAction, &'static str, Option<Glyph>)>> {
    let mut groups = vec![
        vec![
            (MenuAction::NewTab, "New tab", Some(Glyph::NewTab)),
            (
                MenuAction::PrivateTab,
                "New private tab",
                Some(Glyph::Incognito),
            ),
            (
                MenuAction::NewGroup,
                "Add tab to new group",
                Some(Glyph::Grid),
            ),
        ],
        vec![
            (MenuAction::History, "History", Some(Glyph::History)),
            (
                MenuAction::DeleteData,
                "Delete browsing data",
                Some(Glyph::Trash),
            ),
            (
                MenuAction::SiteControls,
                "Site controls",
                Some(Glyph::Sliders),
            ),
        ],
        vec![
            (MenuAction::Downloads, "Downloads", Some(Glyph::Download)),
            (
                MenuAction::Bookmarks,
                "Bookmarks",
                Some(Glyph::StarFilled),
            ),
            (
                MenuAction::RecentTabs,
                "Recent tabs",
                Some(Glyph::Tabs),
            ),
        ],
        vec![
            (MenuAction::Share, "Share…", Some(Glyph::Share)),
            (MenuAction::Find, "Find in page", Some(Glyph::FindPage)),
            (
                MenuAction::Translate,
                "Translate…",
                Some(Glyph::Translate),
            ),
            (
                MenuAction::Listen,
                "Listen to this page",
                Some(Glyph::Listen),
            ),
            (
                MenuAction::ReadingMode,
                "Show reading mode",
                Some(Glyph::Book),
            ),
        ],
        vec![
            (
                MenuAction::AddToHome,
                "Add to Home screen",
                Some(Glyph::Home),
            ),
            (MenuAction::DesktopSite, "Desktop site", None),
            (MenuAction::Settings, "Settings", Some(Glyph::Settings)),
            (MenuAction::Help, "Help & feedback", Some(Glyph::Help)),
        ],
    ];
    if lite {
        for group in &mut groups {
            group.retain(|(action, _, _)| {
                matches!(
                    action,
                    MenuAction::NewTab
                        | MenuAction::History
                        | MenuAction::Downloads
                        | MenuAction::Bookmarks
                        | MenuAction::Share
                        | MenuAction::Find
                        | MenuAction::Settings
                        | MenuAction::Help
                )
            });
        }
        groups.retain(|group| !group.is_empty());
    }
    groups
}

/// The sheet's list rows for an edition, flattened in display order.
pub fn menu_items(lite: bool) -> Vec<(MenuAction, &'static str, Option<Glyph>)> {
    menu_groups(lite).into_iter().flatten().collect()
}

/// One vertical slot in the sheet below the icon row: a list row (by
/// index into [`menu_items`]) or a group divider.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum MenuSlot {
    Item(usize),
    Divider,
}

fn menu_slots(lite: bool) -> Vec<MenuSlot> {
    let mut slots = Vec::new();
    let mut index = 0;
    for (group_index, group) in menu_groups(lite).iter().enumerate() {
        if group_index > 0 {
            slots.push(MenuSlot::Divider);
        }
        for _ in group {
            slots.push(MenuSlot::Item(index));
            index += 1;
        }
    }
    slots
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hit {
    /// The omnibox pill: focus it (or keep editing).
    Omnibox,
    /// Leave omnibox editing: the system Back button, or a tap on the
    /// page while the omnibox is focused.
    Unfocus,
    /// The clear (×) button at the focused pill's trailing edge:
    /// empty the edit buffer and keep editing.
    ClearText,
    /// The security chip inside the pill.
    PageInfo,
    /// Reload the page (from the menu's icon row, where it becomes
    /// stop while a page loads).
    Reload,
    /// The tab-count button: open the switcher.
    TabSwitcher,
    /// The ⋮ button: toggle the overflow sheet.
    Menu,
    MenuAction(MenuAction),
    Suggestion(usize),
    /// The switcher's close (×) button: back to the active tab.
    SwitcherClose,
    /// The switcher's new-tab (+) button.
    NewTab,
    /// The switcher's mode toggle: show this list (true = private).
    SwitcherMode(bool),
    Tab(usize),
    CloseTab(usize),
    Content,
    None,
}

/// Device-pixel height of the toolbar band at full size: the most
/// page content ever has to clear.
pub fn top_inset(scale: f32) -> f32 {
    snap(TOOLBAR_H, unit(scale))
}

/// How far the toolbar is actually scrolled off in this state, in
/// DIP: zero while the omnibox is focused or the menu is open (the
/// reference forces its controls shown in those states).
fn bar_shift(state: &State<'_>) -> f32 {
    if state.omnibox_focused || state.menu_open {
        0.0
    } else {
        state.toolbar_hidden.clamp(0.0, TOOLBAR_H)
    }
}

/// The toolbar band's bottom edge in this state, in DIP: where page
/// content currently starts.
fn bar_bottom(state: &State<'_>) -> f32 {
    TOOLBAR_H - bar_shift(state)
}

/// Device-pixel height of the *visible* toolbar band in this state:
/// where page content currently starts. Hosts that scroll content
/// under the bar use this to pad the top of the page.
pub fn visible_top_inset(state: &State<'_>) -> f32 {
    snap(bar_bottom(state), unit(state.scale))
}

// Layout: single source of truth for paint and hit-testing. All values
// are logical (pre-scale); callers scale through `dip` when painting.

struct Bar {
    pill: Rect,
    chip: Rect,
    tabs_button: Rect,
    menu_button: Rect,
}

fn bar_layout(state: &State<'_>) -> Bar {
    let w = state.width;
    let shift = bar_shift(state);
    let y = (TOOLBAR_H - OMNIBOX_H) / 2.0 - shift;
    if state.omnibox_focused {
        let pill = Rect {
            x: BAR_MARGIN,
            y,
            w: (w - 2.0 * BAR_MARGIN).max(0.0),
            h: OMNIBOX_H,
        };
        return Bar {
            chip: Rect {
                x: pill.x,
                y: pill.y,
                w: TOUCH,
                h: OMNIBOX_H,
            },
            pill,
            tabs_button: Rect {
                x: 0.0,
                y: 0.0,
                w: 0.0,
                h: 0.0,
            },
            menu_button: Rect {
                x: 0.0,
                y: 0.0,
                w: 0.0,
                h: 0.0,
            },
        };
    }
    let menu_button = Rect {
        x: w - TOUCH,
        y: (TOOLBAR_H - TOUCH) / 2.0 - shift,
        w: TOUCH,
        h: TOUCH,
    };
    let tabs_button = Rect {
        x: w - 2.0 * TOUCH,
        y: (TOOLBAR_H - TOUCH) / 2.0 - shift,
        w: TOUCH,
        h: TOUCH,
    };
    let pill = Rect {
        x: BAR_MARGIN,
        y,
        w: (tabs_button.x - BAR_MARGIN - BAR_MARGIN).max(0.0),
        h: OMNIBOX_H,
    };
    Bar {
        chip: Rect {
            x: pill.x,
            y: pill.y,
            w: TOUCH,
            h: OMNIBOX_H,
        },
        pill,
        tabs_button,
        menu_button,
    }
}

/// The focused pill's clear (×) slot: a touch target at the pill's
/// trailing edge, present only while editing with text in the buffer.
fn clear_button_rect(state: &State<'_>, bar: &Bar) -> Option<Rect> {
    if state.omnibox_focused && !state.omnibox.is_empty() {
        Some(Rect {
            x: bar.pill.right() - TOUCH,
            y: bar.pill.y,
            w: TOUCH,
            h: bar.pill.h,
        })
    } else {
        None
    }
}

/// The sheet's full content height: icon row, every slot, and the
/// bottom padding.
fn menu_content_h(lite: bool) -> f32 {
    let slots: f32 = menu_slots(lite)
        .iter()
        .map(|slot| match slot {
            MenuSlot::Item(_) => MENU_ROW,
            MenuSlot::Divider => MENU_DIVIDER_H,
        })
        .sum();
    MENU_ICON_ROW_H + slots + 8.0
}

fn menu_rect(state: &State<'_>) -> Rect {
    // The reference build's card measures ~69% of the screen width
    // with a ~7 DIP right margin, anchored at the top; its height is
    // the content height, capped so the sheet never reaches the
    // screen's bottom edge (the list scrolls inside instead).
    let w = (state.width * 0.692).max(0.0);
    let h = menu_content_h(state.lite).min((state.height - MENU_TOP - 24.0).max(0.0));
    Rect {
        x: (state.width - state.width * 0.017 - w).max(0.0),
        y: MENU_TOP,
        w,
        h,
    }
}

/// The list's scrollable height for this state: how far the content
/// can move under the sheet's fixed icon row.
fn menu_max_scroll(state: &State<'_>) -> f32 {
    let sheet = menu_rect(state);
    (menu_content_h(state.lite) - sheet.h).max(0.0)
}

fn menu_scroll(state: &State<'_>) -> f32 {
    state.menu_scroll.clamp(0.0, menu_max_scroll(state))
}

/// One icon-row button's hit cell: the row carries 8 DIP of side
/// padding (`overflow_menu_icon_row_padding`) and the five buttons
/// share the rest evenly, so each circle sits at its cell's centre
/// (first centre ≈35 DIP from the card's edge on the reference
/// build, pitch ≈54 DIP).
fn menu_icon_rect(state: &State<'_>, index: usize) -> Rect {
    let sheet = menu_rect(state);
    let cell = (sheet.w - 16.0) / MENU_ICON_ROW.len() as f32;
    Rect {
        x: sheet.x + 8.0 + cell * index as f32,
        y: sheet.y,
        w: cell,
        h: MENU_ICON_ROW_H,
    }
}

/// The centre of one icon-row circle.
fn menu_circle_center(state: &State<'_>, index: usize) -> (f32, f32) {
    let rect = menu_icon_rect(state, index);
    rect.center()
}

/// The rect of one sheet slot (a list row or a divider), by position
/// in the slot list, shifted by the list's scroll offset.
fn menu_slot_rect(state: &State<'_>, slot_index: usize) -> Rect {
    let sheet = menu_rect(state);
    let mut y = sheet.y + MENU_ICON_ROW_H - menu_scroll(state);
    for (position, slot) in menu_slots(state.lite).iter().enumerate() {
        let h = match slot {
            MenuSlot::Item(_) => MENU_ROW,
            MenuSlot::Divider => MENU_DIVIDER_H,
        };
        if position == slot_index {
            return Rect {
                x: sheet.x,
                y,
                w: sheet.w,
                h,
            };
        }
        y += h;
    }
    Rect {
        x: sheet.x,
        y,
        w: sheet.w,
        h: 0.0,
    }
}

fn menu_row_rect(state: &State<'_>, index: usize) -> Rect {
    let sheet = menu_rect(state);
    let mut y = sheet.y + MENU_ICON_ROW_H - menu_scroll(state);
    for slot in menu_slots(state.lite) {
        match slot {
            MenuSlot::Item(item) if item == index => {
                return Rect {
                    x: sheet.x,
                    y,
                    w: sheet.w,
                    h: MENU_ROW,
                };
            }
            MenuSlot::Item(_) => y += MENU_ROW,
            MenuSlot::Divider => y += MENU_DIVIDER_H,
        }
    }
    Rect {
        x: sheet.x,
        y,
        w: sheet.w,
        h: 0.0,
    }
}

fn suggestions_rect(state: &State<'_>) -> Rect {
    // Full-width and attached to the toolbar's bottom edge, the way
    // the reference's dropdown meets the bar (no floating card gap).
    Rect {
        x: 0.0,
        y: bar_bottom(state),
        w: state.width.max(0.0),
        h: state.suggestions.len() as f32 * SUGGESTION_ROW,
    }
}

fn suggestion_row_rect(state: &State<'_>, index: usize) -> Rect {
    let card = suggestions_rect(state);
    Rect {
        x: card.x,
        y: card.y + index as f32 * SUGGESTION_ROW,
        w: card.w,
        h: if index < state.suggestions.len() {
            SUGGESTION_ROW
        } else {
            0.0
        },
    }
}

/// Switcher top-bar geometry, following the reference build: a
/// 44 DIP action row (the accent new-tab button at the left, the
/// segmented list toggle centred, the overflow button at the
/// right), then the 44 DIP "Search your tabs" pill, then the grid.
const SWITCHER_BUTTON: f32 = 44.0;
const SWITCHER_BAR_Y: f32 = 8.0;
const SWITCHER_SEARCH_Y: f32 = 60.0;
const SWITCHER_SEARCH_H: f32 = 44.0;
const SWITCHER_GRID_TOP: f32 = 120.0;
/// The segmented toggle's size (two 52 DIP segments).
const SEGMENTED_W: f32 = 104.0;

/// The global indices of the tabs in the switcher's current list:
/// the reference keeps normal and private tabs in separate lists, so
/// the grid only ever shows one kind at a time.
fn visible_tabs(state: &State<'_>) -> Vec<usize> {
    state
        .tabs
        .iter()
        .enumerate()
        .filter(|(_, tab)| tab.private == state.switcher_private)
        .map(|(index, _)| index)
        .collect()
}

fn switcher_card_size(state: &State<'_>) -> (f32, f32) {
    let col = ((state.width - 2.0 * GRID_PAD - GRID_GAP) / 2.0).max(0.0);
    // Card = header strip + thumbnail + bottom inset. The thumbnail
    // follows the reference's portrait grid thumbnail aspect (width /
    // height = 0.85) inside ~4 DIP insets.
    let thumb_w = (col - 2.0 * THUMB_INSET).max(0.0);
    let thumb_h = thumb_w / 0.85;
    (col, CARD_TITLE_H + thumb_h + THUMB_INSET)
}

/// The card rect for the tab at *visible position* `index` in the
/// current switcher list (see [`visible_tabs`]).
fn switcher_card_rect(state: &State<'_>, index: usize) -> Rect {
    let (col_w, card_h) = switcher_card_size(state);
    let (col, row) = ((index % 2) as f32, (index / 2) as f32);
    Rect {
        x: GRID_PAD + col * (col_w + GRID_GAP),
        y: SWITCHER_GRID_TOP + row * (card_h + GRID_GAP) - state.switcher_scroll,
        w: col_w,
        h: card_h,
    }
}

/// The switcher's new-tab button: an accent rounded square at the
/// top-left, as on the reference build.
fn switcher_plus_rect(state: &State<'_>) -> Rect {
    let _ = state;
    Rect {
        x: GRID_PAD,
        y: SWITCHER_BAR_Y,
        w: SWITCHER_BUTTON,
        h: SWITCHER_BUTTON,
    }
}

/// The switcher's overflow (⋮) button at the top-right.
fn switcher_menu_rect(state: &State<'_>) -> Rect {
    Rect {
        x: state.width - GRID_PAD - SWITCHER_BUTTON,
        y: SWITCHER_BAR_Y,
        w: SWITCHER_BUTTON,
        h: SWITCHER_BUTTON,
    }
}

/// The switcher's segmented list toggle, centred in the top bar:
/// one segment per list (normal, private), styled after the
/// reference build's segmented control (its left segment carries
/// the tab count in a rounded square; ours switches lists, so the
/// right segment carries the private glyph).
fn switcher_toggle_rect(state: &State<'_>) -> Rect {
    Rect {
        x: (state.width - SEGMENTED_W) / 2.0,
        y: SWITCHER_BAR_Y,
        w: SEGMENTED_W,
        h: SWITCHER_BUTTON,
    }
}

fn switcher_toggle_segment(state: &State<'_>, private: bool) -> Rect {
    let pill = switcher_toggle_rect(state);
    Rect {
        x: if private { pill.x + pill.w / 2.0 } else { pill.x },
        y: pill.y,
        w: pill.w / 2.0,
        h: pill.h,
    }
}

/// The "Search your tabs" pill under the top bar. Paint-only: the
/// reference's tab search filters the grid; this frame paints the
/// pill as the reference presents it, and taps there are inert
/// (see `hit`).
fn switcher_search_rect(state: &State<'_>) -> Rect {
    Rect {
        x: GRID_PAD,
        y: SWITCHER_SEARCH_Y,
        w: (state.width - 2.0 * GRID_PAD).max(0.0),
        h: SWITCHER_SEARCH_H,
    }
}

fn switcher_close_rect(card: Rect) -> Rect {
    // The close button's hit box fills the header strip at the
    // card's right edge; the glyph is 18 DIP
    // (`tab_grid_close_button_size`) centred in the strip.
    Rect {
        x: card.right() - 44.0,
        y: card.y,
        w: 44.0,
        h: CARD_TITLE_H,
    }
}

/// Trait-local view of the desktop suggestion row's shape, so the
/// dropdown geometry here matches the row contents.
trait SuggestionShape {
    fn two_line_mobile(&self) -> bool;
}

impl SuggestionShape for Suggestion {
    fn two_line_mobile(&self) -> bool {
        self.kind == SuggestionKind::Search || !self.title.is_empty()
    }
}

// Paint

pub fn paint(pixels: &mut [u32], width: u32, height: u32, state: &State<'_>) {
    begin_paint(state);
    if state.switcher {
        // The private list paints dark even in a light theme, like
        // the reference's incognito switcher.
        if state.switcher_private {
            PAINT_DARK.set(true);
        }
        paint_switcher(pixels, width, height, state);
        PAINT_DARK.set(state.dark);
        return;
    }
    let p = pal();
    let w = state.width;
    let bottom = bar_bottom(state);

    // Toolbar band, translated up by the scrolled-off amount, and the
    // separator at its visible bottom edge.
    fill_rect(
        pixels,
        width,
        height,
        0.0,
        -dip(bar_shift(state)),
        w,
        dip(TOOLBAR_H),
        p.toolbar,
    );
    fill_rect(
        pixels,
        width,
        height,
        0.0,
        dip(bottom) - 1.0,
        w,
        1.0,
        p.content_separator,
    );
    if state.loading {
        let full = dip(w);
        let done = full * state.progress.clamp(0.0, 1.0);
        fill_rect(
            pixels,
            width,
            height,
            0.0,
            dip(bottom),
            done,
            dip(PROGRESS_H),
            p.primary,
        );
    }

    let bar = bar_layout(state);
    paint_omnibox(pixels, width, height, state, &bar);
    if !state.omnibox_focused {
        paint_tabs_button(pixels, width, height, state, bar.tabs_button);
        icon_button(
            pixels,
            width,
            height,
            state,
            bar.menu_button,
            Glyph::Dots,
            true,
        );
    }

    if state.omnibox_focused && !state.suggestions.is_empty() {
        paint_suggestions(pixels, width, height, state);
    }
    if state.menu_open {
        paint_menu(pixels, width, height, state);
    }
}

fn paint_omnibox(pixels: &mut [u32], width: u32, height: u32, state: &State<'_>, bar: &Bar) {
    let p = pal();
    let pill = Rect {
        x: dip(bar.pill.x),
        y: dip(bar.pill.y),
        w: dip(bar.pill.w),
        h: dip(bar.pill.h),
    };
    let fill = if state.omnibox_focused {
        // The reference's focused pill takes the surface colour and
        // carries no outline ring (that is the desktop frame's
        // treatment); the dropdown hangs from it in the same fill.
        p.popup
    } else {
        p.omnibox
    };
    fill_round(
        pixels,
        width,
        height,
        pill.x,
        pill.y,
        pill.w,
        pill.h,
        pill.h / 2.0,
        fill,
    );

    let (cx, cy) = (
        dip(bar.chip.x + TOUCH / 2.0),
        dip(bar.chip.y + bar.chip.h / 2.0),
    );
    if state.omnibox_focused {
        // The reference leads the focused pill with the search glyph
        // (its engine icon slot), not a back arrow: leaving editing is
        // the system Back button's job, or a tap on the page.
        glyph_icon(
            pixels,
            width,
            height,
            cx,
            cy,
            dip(ICON),
            Glyph::Search,
            p.text_secondary,
        );
    } else {
        let glyph = match state.secure {
            Secure::Https => Glyph::Sliders,
            Secure::Http => Glyph::NotSecure,
            // The new-tab page (and any internal page whose display
            // text is empty) gets the search glyph, as in the
            // reference's empty omnibox.
            Secure::Internal if display_url(&state.omnibox).is_empty() => Glyph::Search,
            Secure::Internal => Glyph::Info,
        };
        glyph_icon(
            pixels,
            width,
            height,
            cx,
            cy,
            dip(ICON),
            glyph,
            p.text_secondary,
        );
    }

    // Trailing edge of the pill: while editing with text present, the
    // reference shows a clear (×) button there. (Stopping a load lives
    // in the menu's icon row, where reload becomes stop; the pill
    // itself carries no stop glyph.)
    let clear = clear_button_rect(state, bar);
    let text_right = if let Some(rect) = clear {
        glyph_icon(
            pixels,
            width,
            height,
            dip(rect.x + rect.w / 2.0),
            dip(rect.y + rect.h / 2.0),
            dip(20.0),
            Glyph::Close,
            p.text_secondary,
        );
        dip(rect.x)
    } else {
        pill.right() - dip(12.0)
    };

    let text_x = dip(bar.chip.x + TOUCH);
    let center_y = dip(bar.pill.y + bar.pill.h / 2.0);
    let size = dip(OMNIBOX_FONT);
    let max_w = (text_right - text_x).max(0.0);
    if state.omnibox_focused {
        let text = &state.omnibox;
        let shown = elide(state.fonts, text, OMNIBOX_FONT, max_w);
        draw_text(
            pixels,
            width,
            height,
            state.fonts,
            text_x,
            baseline(center_y, size),
            OMNIBOX_FONT,
            p.text,
            &shown,
        );
        // Caret after the text up to the cursor.
        let upto: String = text.chars().take(state.cursor).collect();
        let caret_x = text_x + text_width(state.fonts, &upto, OMNIBOX_FONT);
        if caret_x < text_right {
            fill_rect(
                pixels,
                width,
                height,
                caret_x,
                center_y - size * 0.55,
                dip(2.0),
                size * 1.1,
                p.primary,
            );
        }
    } else if display_url(&state.omnibox).is_empty() {
        let hint = format!(
            "Search {} or type a web address",
            crate::search_engine_label()
        );
        let shown = elide(state.fonts, &hint, OMNIBOX_FONT, max_w);
        draw_text(
            pixels,
            width,
            height,
            state.fonts,
            text_x,
            baseline(center_y, size),
            OMNIBOX_FONT,
            p.text_secondary,
            &shown,
        );
    } else {
        let shown = elide(
            state.fonts,
            &display_url(&state.omnibox),
            OMNIBOX_FONT,
            max_w,
        );
        draw_text(
            pixels,
            width,
            height,
            state.fonts,
            text_x,
            baseline(center_y, size),
            OMNIBOX_FONT,
            p.text,
            &shown,
        );
    }
}

fn paint_tabs_button(pixels: &mut [u32], width: u32, height: u32, state: &State<'_>, rect: Rect) {
    let p = pal();
    if state.pressed && rect.contains(state.pointer.0, state.pointer.1) {
        let (ink, alpha) = p.ink_pressed;
        let (cx, cy) = rect.center();
        fill_circle_alpha(
            pixels,
            width,
            height,
            dip(cx),
            dip(cy),
            dip(TOUCH / 2.0),
            ink,
            alpha,
        );
    }
    // The reference draws a rounded square carrying the open-tab count.
    let size = dip(24.0);
    let (cx, cy) = rect.center();
    let (x, y) = (dip(cx) - size / 2.0, dip(cy) - size / 2.0);
    stroke_round(
        pixels,
        width,
        height,
        x,
        y,
        size,
        size,
        dip(5.0),
        dip(2.0),
        p.text_secondary,
    );
    let count = state.tabs.len().to_string();
    let tw = text_width(state.fonts, &count, TITLE_FONT);
    draw_text(
        pixels,
        width,
        height,
        state.fonts,
        dip(cx) - tw / 2.0,
        baseline(dip(cy), dip(TITLE_FONT)),
        TITLE_FONT,
        p.text,
        &count,
    );
}

fn icon_button(
    pixels: &mut [u32],
    width: u32,
    height: u32,
    state: &State<'_>,
    rect: Rect,
    glyph: Glyph,
    enabled: bool,
) {
    let p = pal();
    let (cx, cy) = rect.center();
    if state.pressed && rect.contains(state.pointer.0, state.pointer.1) {
        let (ink, alpha) = p.ink_pressed;
        fill_circle_alpha(
            pixels,
            width,
            height,
            dip(cx),
            dip(cy),
            dip(TOUCH / 2.0),
            ink,
            alpha,
        );
    }
    let color = if enabled {
        p.text_secondary
    } else {
        p.disabled
    };
    glyph_icon(
        pixels,
        width,
        height,
        dip(cx),
        dip(cy),
        dip(ICON),
        glyph,
        color,
    );
}

/// Centre-anchored solid glyph, in device pixels (the same
/// convention the raster helpers use throughout).
fn glyph_icon(
    pixels: &mut [u32],
    width: u32,
    height: u32,
    cx: f32,
    cy: f32,
    size: f32,
    glyph: Glyph,
    color: u32,
) {
    paint_glyph(pixels, width, height, cx, cy, size, glyph, color);
}

/// A glyph-space builder: points are written on the 24-unit grid
/// the reference's icons are drawn on, then mapped around
/// `(cx, cy)` at `size` device pixels.
struct Grid {
    cx: f32,
    cy: f32,
    u: f32,
}

impl Grid {
    fn pt(&self, x: f32, y: f32) -> (f32, f32) {
        (self.cx + (x - 12.0) * self.u, self.cy + (y - 12.0) * self.u)
    }

    fn rect(&self, b: &mut PathBuilder, x: f32, y: f32, w: f32, h: f32) {
        let (x0, y0) = self.pt(x, y);
        let (x1, y1) = self.pt(x + w, y + h);
        b.move_to(x0, y0);
        b.line_to(x1, y0);
        b.line_to(x1, y1);
        b.line_to(x0, y1);
        b.close();
    }

    /// Rect subpath with the opposite winding, so it cuts a hole
    /// in a winding fill.
    fn rect_rev(&self, b: &mut PathBuilder, x: f32, y: f32, w: f32, h: f32) {
        let (x0, y0) = self.pt(x, y);
        let (x1, y1) = self.pt(x + w, y + h);
        b.move_to(x0, y0);
        b.line_to(x0, y1);
        b.line_to(x1, y1);
        b.line_to(x1, y0);
        b.close();
    }

    fn rrect(&self, b: &mut PathBuilder, x: f32, y: f32, w: f32, h: f32, r: f32) {
        const K: f32 = 0.552_284_8;
        let (x0, y0) = self.pt(x, y);
        let (x1, y1) = self.pt(x + w, y + h);
        let r = (r * self.u).clamp(0.0, ((x1 - x0) / 2.0).min((y1 - y0) / 2.0));
        b.move_to(x0 + r, y0);
        b.line_to(x1 - r, y0);
        b.cubic_to(x1 - r + K * r, y0, x1, y0 + r - K * r, x1, y0 + r);
        b.line_to(x1, y1 - r);
        b.cubic_to(x1, y1 - r + K * r, x1 - r + K * r, y1, x1 - r, y1);
        b.line_to(x0 + r, y1);
        b.cubic_to(x0 + r - K * r, y1, x0, y1 - r + K * r, x0, y1 - r);
        b.line_to(x0, y0 + r);
        b.cubic_to(x0, y0 + r - K * r, x0 + r - K * r, y0, x0 + r, y0);
        b.close();
    }

    /// Circle subpath; `reverse` flips the winding so the circle
    /// cuts a hole in a winding fill.
    fn circle(&self, b: &mut PathBuilder, x: f32, y: f32, r: f32, reverse: bool) {
        const K: f32 = 0.552_284_8;
        let (cx, cy) = self.pt(x, y);
        let r = r * self.u;
        let k = K * r;
        if reverse {
            b.move_to(cx - r, cy);
            b.cubic_to(cx - r, cy - k, cx - k, cy - r, cx, cy - r);
            b.cubic_to(cx + k, cy - r, cx + r, cy - k, cx + r, cy);
            b.cubic_to(cx + r, cy + k, cx + k, cy + r, cx, cy + r);
            b.cubic_to(cx - k, cy + r, cx - r, cy + k, cx - r, cy);
        } else {
            b.move_to(cx - r, cy);
            b.cubic_to(cx - r, cy + k, cx - k, cy + r, cx, cy + r);
            b.cubic_to(cx + k, cy + r, cx + r, cy + k, cx + r, cy);
            b.cubic_to(cx + r, cy - k, cx + k, cy - r, cx, cy - r);
            b.cubic_to(cx - k, cy - r, cx - r, cy - k, cx - r, cy);
        }
        b.close();
    }

    fn poly(&self, b: &mut PathBuilder, points: &[(f32, f32)]) {
        for (index, &(x, y)) in points.iter().enumerate() {
            let (px, py) = self.pt(x, y);
            if index == 0 {
                b.move_to(px, py);
            } else {
                b.line_to(px, py);
            }
        }
        b.close();
    }

    /// Points along a circular arc (grid centre/radius, degrees,
    /// screen convention: 0° right, 90° down).
    fn arc_points(&self, x: f32, y: f32, r: f32, from: f32, to: f32) -> Vec<(f32, f32)> {
        let steps = ((to - from).abs() / 9.0).ceil().max(1.0) as usize;
        (0..=steps)
            .map(|i| {
                let a = (from + (to - from) * i as f32 / steps as f32).to_radians();
                (x + r * a.cos(), y + r * a.sin())
            })
            .collect()
    }
}

fn fill_builder(pixels: &mut [u32], width: u32, height: u32, b: PathBuilder, color: u32) {
    if let Some(path) = b.finish() {
        fill_path(pixels, width, height, &path, color, 255);
    }
}

fn stroke_points(
    pixels: &mut [u32],
    width: u32,
    height: u32,
    g: &Grid,
    points: &[(f32, f32)],
    stroke_w: f32,
    color: u32,
    close: bool,
) {
    let mut b = PathBuilder::new();
    for (index, &(x, y)) in points.iter().enumerate() {
        let (px, py) = g.pt(x, y);
        if index == 0 {
            b.move_to(px, py);
        } else {
            b.line_to(px, py);
        }
    }
    if close {
        b.close();
    }
    let stroke = sk::Stroke {
        width: stroke_w * g.u,
        ..sk::Stroke::default()
    };
    if let Some(path) = b.finish() {
        if let Some(outline) = path.stroke(&stroke, 1.0) {
            fill_path(pixels, width, height, &outline, color, 255);
        }
    }
}

fn star_points() -> Vec<(f32, f32)> {
    let mut points = Vec::new();
    for i in 0..10 {
        let (r, a) = if i % 2 == 0 {
            (9.4, -90.0 + i as f32 * 36.0)
        } else {
            (3.9, -90.0 + i as f32 * 36.0)
        };
        let a = a.to_radians();
        points.push((12.0 + r * a.cos(), 12.2 + r * a.sin()));
    }
    points
}

/// Paint one solid glyph centred at `(cx, cy)` (device pixels) in a
/// `size` box. The shapes are this project's own drawings in the
/// reference's material manner: filled silhouettes, weighty strokes
/// where the reference's glyph is a line (search, globe).
#[allow(clippy::too_many_arguments)]
fn paint_glyph(
    pixels: &mut [u32],
    width: u32,
    height: u32,
    cx: f32,
    cy: f32,
    size: f32,
    glyph: Glyph,
    color: u32,
) {
    let g = Grid {
        cx,
        cy,
        u: size / 24.0,
    };
    let mut b = PathBuilder::new();
    match glyph {
        Glyph::Back => {
            g.poly(&mut b, &[(12.6, 4.4), (12.6, 19.6), (5.0, 12.0)]);
            g.rect(&mut b, 10.8, 10.6, 9.8, 2.8);
        }
        Glyph::Forward => {
            g.poly(&mut b, &[(11.4, 4.4), (19.0, 12.0), (11.4, 19.6)]);
            g.rect(&mut b, 3.4, 10.6, 9.8, 2.8);
        }
        Glyph::Reload => {
            // An arc band (285°) with the arrowhead at its
            // clockwise end, top-right (separate fills, so the
            // head's overlap with the band cannot cancel).
            let mut band = g.arc_points(12.0, 12.0, 8.2, -15.0, 270.0);
            band.extend(g.arc_points(12.0, 12.0, 5.9, 270.0, -15.0));
            g.poly(&mut b, &band);
            fill_builder(pixels, width, height, b, color);
            let mut head = PathBuilder::new();
            g.poly(&mut head, &[(20.9, 6.3), (19.9, 13.2), (14.7, 8.5)]);
            fill_builder(pixels, width, height, head, color);
            return;
        }
        Glyph::Stop | Glyph::Close => {
            let w = if glyph == Glyph::Stop { 3.0 } else { 2.5 };
            stroke_points(pixels, width, height, &g, &[(7.0, 7.0), (17.0, 17.0)], w, color, false);
            stroke_points(pixels, width, height, &g, &[(17.0, 7.0), (7.0, 17.0)], w, color, false);
            return;
        }
        Glyph::Star => {
            stroke_points(pixels, width, height, &g, &star_points(), 1.7, color, true);
            return;
        }
        Glyph::StarFilled => {
            g.poly(&mut b, &star_points());
        }
        Glyph::Download => {
            g.rect(&mut b, 10.9, 3.4, 2.2, 7.6);
            g.poly(&mut b, &[(5.8, 9.6), (18.2, 9.6), (12.0, 16.6)]);
            g.rect(&mut b, 5.0, 14.4, 2.2, 5.4);
            g.rect(&mut b, 16.8, 14.4, 2.2, 5.4);
            g.rect(&mut b, 5.0, 17.8, 14.0, 2.2);
        }
        Glyph::Plus => {
            g.rect(&mut b, 10.9, 4.4, 2.2, 15.2);
            g.rect(&mut b, 4.4, 10.9, 15.2, 2.2);
        }
        Glyph::Dots => {
            g.circle(&mut b, 12.0, 4.9, 2.05, false);
            g.circle(&mut b, 12.0, 12.0, 2.05, false);
            g.circle(&mut b, 12.0, 19.1, 2.05, false);
        }
        Glyph::Search => {
            g.circle(&mut b, 10.8, 10.8, 8.6, false);
            g.circle(&mut b, 10.8, 10.8, 6.2, true);
            fill_builder(pixels, width, height, b, color);
            stroke_points(
                pixels,
                width,
                height,
                &g,
                &[(15.4, 15.4), (20.6, 20.6)],
                2.9,
                color,
                false,
            );
            return;
        }
        Glyph::Home => {
            g.poly(
                &mut b,
                &[
                    (3.0, 12.2),
                    (12.0, 4.0),
                    (21.0, 12.2),
                    (18.6, 12.2),
                    (18.6, 20.0),
                    (13.8, 20.0),
                    (13.8, 15.0),
                    (10.2, 15.0),
                    (10.2, 20.0),
                    (5.4, 20.0),
                    (5.4, 12.2),
                ],
            );
        }
        Glyph::History => {
            let arc = g.arc_points(12.0, 12.0, 8.3, 235.0, 530.0);
            stroke_points(pixels, width, height, &g, &arc, 2.3, color, false);
            stroke_points(
                pixels,
                width,
                height,
                &g,
                &[(12.0, 12.0), (12.0, 7.9)],
                2.2,
                color,
                false,
            );
            stroke_points(
                pixels,
                width,
                height,
                &g,
                &[(12.0, 12.0), (15.1, 14.1)],
                2.2,
                color,
                false,
            );
            let mut b2 = PathBuilder::new();
            g.poly(&mut b2, &[(6.1, 4.3), (11.0, 4.5), (7.8, 8.9)]);
            fill_builder(pixels, width, height, b2, color);
            return;
        }
        Glyph::Trash => {
            g.rect(&mut b, 3.6, 5.4, 16.8, 2.1);
            g.rect(&mut b, 9.3, 3.4, 5.4, 2.0);
            g.poly(&mut b, &[(6.2, 8.6), (17.8, 8.6), (16.9, 20.2), (7.1, 20.2)]);
        }
        Glyph::Sliders => {
            for (row_y, knob_x) in [(6.4, 15.6), (12.0, 8.4), (17.6, 14.2)] {
                g.rect(&mut b, 3.2, row_y - 1.05, knob_x - 3.3 - 3.2, 2.1);
                g.rect(
                    &mut b,
                    knob_x + 3.3,
                    row_y - 1.05,
                    20.8 - (knob_x + 3.3),
                    2.1,
                );
                g.circle(&mut b, knob_x, row_y, 3.3, false);
                g.circle(&mut b, knob_x, row_y, 1.55, true);
            }
        }
        Glyph::Incognito => {
            // Hat dome and brim over a pair of glasses. The dome
            // winds with the brim rect (top traversed right-to-left)
            // so their overlap fills.
            let dome = g.arc_points(12.0, 10.6, 6.8, 360.0, 180.0);
            g.poly(&mut b, &dome);
            g.rect(&mut b, 2.6, 10.2, 18.8, 2.2);
            g.circle(&mut b, 7.5, 16.6, 3.6, false);
            g.circle(&mut b, 7.5, 16.6, 1.8, true);
            g.circle(&mut b, 16.5, 16.6, 3.6, false);
            g.circle(&mut b, 16.5, 16.6, 1.8, true);
            g.rect(&mut b, 10.4, 15.3, 3.2, 1.8);
            g.rect(&mut b, 2.9, 14.8, 2.6, 1.5);
            g.rect(&mut b, 18.5, 14.8, 2.6, 1.5);
        }
        Glyph::Grid => {
            for (x, y) in [(4.3, 4.3), (12.6, 4.3), (4.3, 12.6), (12.6, 12.6)] {
                g.rrect(&mut b, x, y, 7.1, 7.1, 1.7);
            }
        }
        Glyph::Tabs => {
            stroke_points(
                pixels,
                width,
                height,
                &g,
                &[(9.0, 4.0), (20.0, 4.0), (20.0, 15.0)],
                2.1,
                color,
                false,
            );
            let mut outline = PathBuilder::new();
            g.rrect(&mut outline, 3.6, 8.4, 11.8, 11.8, 2.6);
            let stroke = sk::Stroke {
                width: 2.1 * g.u,
                ..sk::Stroke::default()
            };
            if let Some(path) = outline.finish() {
                if let Some(stroked) = path.stroke(&stroke, 1.0) {
                    fill_path(pixels, width, height, &stroked, color, 255);
                }
            }
            return;
        }
        Glyph::Share => {
            g.circle(&mut b, 17.8, 4.9, 2.7, false);
            g.circle(&mut b, 5.8, 12.0, 2.7, false);
            g.circle(&mut b, 17.8, 19.1, 2.7, false);
            fill_builder(pixels, width, height, b, color);
            stroke_points(
                pixels,
                width,
                height,
                &g,
                &[(8.1, 10.7), (15.5, 6.3)],
                2.0,
                color,
                false,
            );
            stroke_points(
                pixels,
                width,
                height,
                &g,
                &[(8.1, 13.3), (15.5, 17.7)],
                2.0,
                color,
                false,
            );
            return;
        }
        Glyph::FindPage => {
            let mut outline = PathBuilder::new();
            g.rrect(&mut outline, 5.4, 3.0, 11.2, 18.0, 1.8);
            let stroke = sk::Stroke {
                width: 1.9 * g.u,
                ..sk::Stroke::default()
            };
            if let Some(path) = outline.finish() {
                if let Some(stroked) = path.stroke(&stroke, 1.0) {
                    fill_path(pixels, width, height, &stroked, color, 255);
                }
            }
            g.circle(&mut b, 14.6, 14.6, 3.7, false);
            g.circle(&mut b, 14.6, 14.6, 2.0, true);
            fill_builder(pixels, width, height, b, color);
            stroke_points(
                pixels,
                width,
                height,
                &g,
                &[(17.0, 17.0), (20.2, 20.2)],
                2.2,
                color,
                false,
            );
            return;
        }
        Glyph::Translate => {
            for (line, w) in [
                (&[(2.8, 4.6), (11.2, 4.6)][..], 1.9),
                (&[(7.0, 4.6), (7.0, 8.6)][..], 1.9),
                (&[(7.0, 8.6), (3.6, 13.8)][..], 1.9),
                (&[(7.0, 8.6), (10.4, 13.8)][..], 1.9),
                (&[(4.9, 10.7), (9.1, 10.7)][..], 1.9),
                (&[(13.8, 20.0), (17.6, 9.6), (21.4, 20.0)][..], 1.9),
                (&[(15.3, 16.2), (19.9, 16.2)][..], 1.9),
            ] {
                stroke_points(pixels, width, height, &g, line, w, color, false);
            }
            return;
        }
        Glyph::Listen => {
            g.circle(&mut b, 12.0, 12.0, 9.4, false);
            g.circle(&mut b, 12.0, 12.0, 7.1, true);
            g.poly(&mut b, &[(10.3, 8.7), (10.3, 15.3), (15.9, 12.0)]);
        }
        Glyph::Book => {
            g.poly(
                &mut b,
                &[
                    (5.2, 4.6),
                    (12.0, 6.6),
                    (18.8, 4.6),
                    (18.8, 18.6),
                    (12.0, 20.4),
                    (5.2, 18.6),
                ],
            );
        }
        Glyph::Settings => {
            g.circle(&mut b, 12.0, 12.0, 6.3, false);
            g.circle(&mut b, 12.0, 12.0, 3.0, true);
            for k in 0..8 {
                let a = (k as f32 * 45.0).to_radians();
                let (dx, dy) = (a.cos(), a.sin());
                let (nx, ny) = (-dy, dx);
                g.poly(
                    &mut b,
                    &[
                        (12.0 + dx * 5.0 - nx * 2.1, 12.0 + dy * 5.0 - ny * 2.1),
                        (12.0 + dx * 5.0 + nx * 2.1, 12.0 + dy * 5.0 + ny * 2.1),
                        (12.0 + dx * 9.5 + nx * 1.5, 12.0 + dy * 9.5 + ny * 1.5),
                        (12.0 + dx * 9.5 - nx * 1.5, 12.0 + dy * 9.5 - ny * 1.5),
                    ],
                );
            }
        }
        Glyph::Help => {
            g.circle(&mut b, 12.0, 12.0, 9.6, false);
            g.circle(&mut b, 12.0, 12.0, 7.0, true);
            fill_builder(pixels, width, height, b, color);
            let hook = g.arc_points(12.0, 10.2, 3.3, 180.0, 385.0);
            stroke_points(pixels, width, height, &g, &hook, 2.1, color, false);
            stroke_points(
                pixels,
                width,
                height,
                &g,
                &[(12.0, 13.4), (12.0, 15.2)],
                2.1,
                color,
                false,
            );
            let mut dot = PathBuilder::new();
            g.circle(&mut dot, 12.0, 18.2, 1.35, false);
            fill_builder(pixels, width, height, dot, color);
            return;
        }
        Glyph::Info => {
            g.circle(&mut b, 12.0, 12.0, 9.4, false);
            g.circle(&mut b, 12.0, 6.9, 1.5, true);
            g.rect(&mut b, 10.9, 10.8, 2.2, 6.0);
        }
        Glyph::Lock => {
            g.rrect(&mut b, 5.4, 10.8, 13.2, 9.6, 2.0);
            g.circle(&mut b, 12.0, 15.2, 1.5, false);
            g.rect_rev(&mut b, 11.15, 15.2, 1.7, 3.0);
            fill_builder(pixels, width, height, b, color);
            let shackle = g.arc_points(12.0, 10.8, 4.6, 180.0, 360.0);
            stroke_points(pixels, width, height, &g, &shackle, 2.3, color, false);
            return;
        }
        Glyph::NotSecure => {
            g.poly(&mut b, &[(12.0, 3.8), (21.6, 19.8), (2.4, 19.8)]);
            g.rect_rev(&mut b, 11.0, 9.4, 2.0, 5.4);
            g.circle(&mut b, 12.0, 17.2, 1.3, false);
        }
        Glyph::Globe => {
            let ring = g.arc_points(12.0, 12.0, 9.2, 0.0, 360.0);
            stroke_points(pixels, width, height, &g, &ring, 1.9, color, true);
            let meridian: Vec<(f32, f32)> = (0..=24)
                .map(|i| {
                    let a = (i as f32 / 24.0 * 360.0).to_radians();
                    (12.0 + 4.4 * a.sin(), 12.0 - 9.2 * a.cos())
                })
                .collect();
            stroke_points(pixels, width, height, &g, &meridian, 1.7, color, true);
            stroke_points(
                pixels,
                width,
                height,
                &g,
                &[(2.9, 12.0), (21.1, 12.0)],
                1.7,
                color,
                false,
            );
            return;
        }
        Glyph::NewTab => {
            let mut outline = PathBuilder::new();
            g.rrect(&mut outline, 4.0, 4.0, 16.0, 16.0, 2.8);
            let stroke = sk::Stroke {
                width: 2.1 * g.u,
                ..sk::Stroke::default()
            };
            if let Some(path) = outline.finish() {
                if let Some(stroked) = path.stroke(&stroke, 1.0) {
                    fill_path(pixels, width, height, &stroked, color, 255);
                }
            }
            g.rect(&mut b, 11.0, 7.6, 2.0, 8.8);
            g.rect(&mut b, 7.6, 11.0, 8.8, 2.0);
        }
    }
    fill_builder(pixels, width, height, b, color);
}

fn paint_suggestions(pixels: &mut [u32], width: u32, height: u32, state: &State<'_>) {
    let p = pal();
    let card = suggestions_rect(state);
    let card = Rect {
        x: dip(card.x),
        y: dip(card.y),
        w: dip(card.w),
        h: dip(card.h),
    };
    // The dropdown meets the toolbar flush: shadow all around, but
    // the body is built from a square-topped rect over a rounded
    // strip, so the top corners stay square and only the bottom
    // corners take the card radius.
    shadow(pixels, width, height, card, dip(CARD_RADIUS));
    fill_rect(
        pixels,
        width,
        height,
        card.x,
        card.y,
        card.w,
        (card.h - dip(CARD_RADIUS)).max(0.0),
        p.popup,
    );
    fill_round(
        pixels,
        width,
        height,
        card.x,
        card.y + card.h - dip(2.0 * CARD_RADIUS),
        card.w,
        dip(2.0 * CARD_RADIUS),
        dip(CARD_RADIUS),
        p.popup,
    );
    for (index, row) in state.suggestions.iter().enumerate() {
        let rect = suggestion_row_rect(state, index);
        if state.suggestion == Some(index) {
            fill_round(
                pixels,
                width,
                height,
                dip(rect.x) + dip(4.0),
                dip(rect.y) + dip(2.0),
                dip(rect.w) - dip(8.0),
                dip(rect.h) - dip(4.0),
                dip(8.0),
                p.tonal,
            );
        } else if state.pressed && rect.contains(state.pointer.0, state.pointer.1) {
            let (ink, alpha) = p.ink_pressed;
            fill_round_alpha(
                pixels,
                width,
                height,
                dip(rect.x) + dip(4.0),
                dip(rect.y) + dip(2.0),
                dip(rect.w) - dip(8.0),
                dip(rect.h) - dip(4.0),
                dip(8.0),
                ink,
                alpha,
            );
        }
        let glyph = match row.kind {
            SuggestionKind::History => Glyph::History,
            SuggestionKind::Bookmark => Glyph::StarFilled,
            SuggestionKind::Search => Glyph::Search,
        };
        let (cx, cy) = (dip(rect.x + 28.0), dip(rect.y + rect.h / 2.0));
        glyph_icon(
            pixels,
            width,
            height,
            cx,
            cy,
            dip(24.0),
            glyph,
            p.text_secondary,
        );
        let text_x = dip(rect.x + 56.0);
        let max_w = dip(rect.w - 56.0 - 12.0);
        if row.two_line_mobile() {
            let primary = elide(state.fonts, row.primary(), 16.0, max_w);
            draw_text(
                pixels,
                width,
                height,
                state.fonts,
                text_x,
                baseline(dip(rect.y + rect.h / 2.0) - dip(10.0), dip(16.0)),
                16.0,
                p.text,
                &primary,
            );
            if let Some(secondary) = row.secondary() {
                let secondary = elide(state.fonts, &secondary, 14.0, max_w);
                draw_text(
                    pixels,
                    width,
                    height,
                    state.fonts,
                    text_x,
                    baseline(dip(rect.y + rect.h / 2.0) + dip(12.0), dip(14.0)),
                    14.0,
                    p.text_secondary,
                    &secondary,
                );
            }
        } else {
            let primary = elide(state.fonts, row.primary(), 16.0, max_w);
            draw_text(
                pixels,
                width,
                height,
                state.fonts,
                text_x,
                baseline(dip(rect.y + rect.h / 2.0), dip(16.0)),
                16.0,
                p.text,
                &primary,
            );
        }
    }
}

fn paint_menu(pixels: &mut [u32], width: u32, height: u32, state: &State<'_>) {
    let p = pal();
    // Scrim over the whole screen under the sheet: the reference's
    // popup overlaps its toolbar, and everything behind the card is
    // dimmed (default_scrim_color, black at 65% — the 0x3D alpha
    // here composites over the already-dimmed page the host left).
    fill_rect_alpha(
        pixels,
        width,
        height,
        0.0,
        0.0,
        dip(state.width),
        dip(state.height),
        0,
        0x3D,
    );
    let sheet = menu_rect(state);
    let sheet_px = Rect {
        x: dip(sheet.x),
        y: dip(sheet.y),
        w: dip(sheet.w),
        h: dip(sheet.h),
    };
    elevated(pixels, width, height, sheet_px, dip(MENU_RADIUS), p.menu_bg);
    // Snapshot the sheet and its shadow: the list below is painted
    // unclipped (rows slide under the icon row and past the sheet's
    // bottom while scrolling) and then everything outside the
    // sheet's rounded shape is restored from this snapshot.
    let snapshot = pixels.to_vec();

    // Group dividers: a hairline at each divider slot's centre,
    // inset 16 DIP from the sheet's edges, as on the reference
    // build.
    for (slot_index, slot) in menu_slots(state.lite).iter().enumerate() {
        if matches!(slot, MenuSlot::Divider) {
            let rect = menu_slot_rect(state, slot_index);
            fill_rect(
                pixels,
                width,
                height,
                sheet_px.x + dip(16.0),
                dip(rect.y + rect.h / 2.0),
                sheet_px.w - dip(32.0),
                1.0,
                p.divider,
            );
        }
    }

    for (index, (action, label, icon)) in menu_items(state.lite).iter().enumerate() {
        let rect = menu_row_rect(state, index);
        if rect.bottom() < sheet.y + MENU_ICON_ROW_H || rect.y > sheet.bottom() {
            continue;
        }
        if state.pressed && rect.contains(state.pointer.0, state.pointer.1) {
            let (ink, alpha) = p.ink_pressed;
            fill_rect_alpha(
                pixels,
                width,
                height,
                dip(rect.x),
                dip(rect.y),
                dip(rect.w),
                dip(rect.h),
                ink,
                alpha,
            );
        }
        if let Some(glyph) = icon {
            let (cx, cy) = (rect.x + 28.0, rect.y + rect.h / 2.0);
            glyph_icon(
                pixels,
                width,
                height,
                dip(cx),
                dip(cy),
                dip(24.0),
                *glyph,
                p.text_secondary,
            );
        }
        let center_y = dip(rect.y + rect.h / 2.0);
        draw_text(
            pixels,
            width,
            height,
            state.fonts,
            dip(rect.x + 54.0),
            baseline(center_y, dip(MENU_FONT)),
            MENU_FONT,
            p.text,
            label,
        );
        if *action == MenuAction::DesktopSite {
            // Checkbox at the row's right edge.
            let box_size = dip(18.0);
            let bx = dip(rect.right() - 16.0) - box_size;
            let by = center_y - box_size / 2.0;
            if state.desktop_site {
                fill_round(
                    pixels,
                    width,
                    height,
                    bx,
                    by,
                    box_size,
                    box_size,
                    dip(3.0),
                    p.primary,
                );
                draw_check(pixels, width, height, bx, by, box_size, p.on_primary);
            } else {
                stroke_round(
                    pixels,
                    width,
                    height,
                    bx,
                    by,
                    box_size,
                    box_size,
                    dip(3.0),
                    dip(2.0),
                    p.text_secondary,
                );
            }
        }
    }

    clip_to_sheet(
        pixels,
        &snapshot,
        width,
        height,
        sheet_px,
        dip(MENU_ICON_ROW_H),
        dip(MENU_RADIUS),
    );

    // Scroll fades (`menu_vertical_fade_distance`, 15 DIP): the
    // list fades into the sheet at the edges it can scroll past.
    let scroll = menu_scroll(state);
    if scroll > 0.0 {
        fade_strip(
            pixels,
            width,
            height,
            sheet_px,
            sheet_px.y + dip(MENU_ICON_ROW_H),
            1.0,
            p.menu_bg,
        );
    }
    if menu_max_scroll(state) > scroll {
        fade_strip(
            pixels,
            width,
            height,
            sheet_px,
            sheet_px.bottom(),
            -1.0,
            p.menu_bg,
        );
    }

    // The icon row: five circular buttons on filled circles, fixed
    // above the scrolling list.
    for (index, action) in MENU_ICON_ROW.iter().enumerate() {
        let cell = menu_icon_rect(state, index);
        let (cx, cy) = menu_circle_center(state, index);
        let (glyph, enabled) = match action {
            MenuAction::Back => (Glyph::Back, state.can_back),
            MenuAction::Forward => (Glyph::Forward, state.can_forward),
            MenuAction::Reload => (
                if state.loading {
                    Glyph::Stop
                } else {
                    Glyph::Reload
                },
                true,
            ),
            MenuAction::Star => (
                if state.bookmarked {
                    Glyph::StarFilled
                } else {
                    Glyph::Star
                },
                true,
            ),
            // Saving the page is meaningless on internal pages, where
            // the reference disables its download entry too.
            _ => (
                Glyph::Download,
                !matches!(state.secure, Secure::Internal),
            ),
        };
        fill_circle_alpha(
            pixels,
            width,
            height,
            dip(cx),
            dip(cy),
            dip(MENU_CIRCLE / 2.0),
            if enabled { p.circle } else { p.circle_disabled },
            255,
        );
        if state.pressed && cell.contains(state.pointer.0, state.pointer.1) {
            let (ink, alpha) = p.ink_pressed;
            fill_circle_alpha(
                pixels,
                width,
                height,
                dip(cx),
                dip(cy),
                dip(TOUCH / 2.0),
                ink,
                alpha,
            );
        }
        let color = if enabled { p.text } else { p.disabled };
        glyph_icon(
            pixels,
            width,
            height,
            dip(cx),
            dip(cy),
            dip(24.0),
            glyph,
            color,
        );
    }
}

/// Restore every pixel outside the sheet's rounded shape — or
/// above the list zone's top, where rows scroll under the fixed
/// icon row — from `snapshot` (taken right after the sheet and its
/// shadow were painted): the clip that lets the menu list scroll
/// under the sheet's edges without painting outside them.
#[allow(clippy::too_many_arguments)]
fn clip_to_sheet(
    pixels: &mut [u32],
    snapshot: &[u32],
    width: u32,
    height: u32,
    sheet: Rect,
    list_top_dip: f32,
    radius: f32,
) {
    let list_top = sheet.y + list_top_dip;
    let x0 = (sheet.x - dip(MENU_ROW)).max(0.0) as i32;
    let y0 = (sheet.y - dip(MENU_ROW)).max(0.0) as i32;
    let x1 = ((sheet.right() + dip(MENU_ROW)).min(width as f32)) as i32;
    let y1 = ((sheet.bottom() + dip(MENU_ROW)).min(height as f32)) as i32;
    let (inner_x0, inner_x1) = (sheet.x + radius, sheet.right() - radius);
    let (inner_y0, inner_y1) = (sheet.y + radius, sheet.bottom() - radius);
    for y in y0..y1 {
        for x in x0..x1 {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let in_sheet = px >= sheet.x && px < sheet.right() && py >= sheet.y && py < sheet.bottom();
            // Pixels above the list zone restore as well: the icon
            // row is painted after the clip, over the restored
            // sheet.
            let inside = if in_sheet && py >= list_top {
                let (nx, ny) = (px.clamp(inner_x0, inner_x1), py.clamp(inner_y0, inner_y1));
                (px - nx) * (px - nx) + (py - ny) * (py - ny) <= radius * radius
            } else {
                false
            };
            if !inside {
                let index = (y as u32 * width + x as u32) as usize;
                pixels[index] = snapshot[index];
            }
        }
    }
}

/// One 15 DIP scroll fade: horizontal 1px strips of the sheet
/// colour, strongest at the edge (`edge_y`, device pixels) and
/// fading out in `dir` (+1 = downward from the edge, -1 = upward).
fn fade_strip(
    pixels: &mut [u32],
    width: u32,
    height: u32,
    sheet: Rect,
    edge_y: f32,
    dir: f32,
    color: u32,
) {
    let band = dip(15.0);
    let steps = band.round().max(1.0) as i32;
    for i in 0..steps {
        let t = i as f32 / steps as f32;
        let alpha = ((1.0 - t) * 200.0) as u8;
        let y = if dir > 0.0 {
            edge_y + i as f32
        } else {
            edge_y - (i + 1) as f32
        };
        fill_rect_alpha(pixels, width, height, sheet.x, y, sheet.w, 1.0, color, alpha);
    }
}

fn draw_check(pixels: &mut [u32], width: u32, height: u32, x: f32, y: f32, size: f32, color: u32) {
    let mut builder = PathBuilder::new();
    builder.move_to(x + size * 0.22, y + size * 0.52);
    builder.line_to(x + size * 0.42, y + size * 0.72);
    builder.line_to(x + size * 0.78, y + size * 0.30);
    let stroke = sk::Stroke {
        width: (size * 0.14).max(1.5),
        ..sk::Stroke::default()
    };
    if let Some(path) = builder.finish() {
        if let Some(filled) = path.stroke(&stroke, 1.0) {
            fill_path(pixels, width, height, &filled, color, 255);
        }
    }
}

fn paint_switcher(pixels: &mut [u32], width: u32, height: u32, state: &State<'_>) {
    let p = pal();
    fill_rect(
        pixels,
        width,
        height,
        0.0,
        0.0,
        dip(state.width),
        dip(state.height),
        p.frame,
    );

    let visible = visible_tabs(state);
    for (position, global) in visible.iter().enumerate() {
        let index = *global;
        let tab = &state.tabs[index];
        let card = switcher_card_rect(state, position);
        if card.bottom() < 0.0 || card.y > state.height {
            continue;
        }
        let selected = index == state.active;
        let card_px = Rect {
            x: dip(card.x),
            y: dip(card.y),
            w: dip(card.w),
            h: dip(card.h),
        };
        // The whole card is one rounded surface (radius 24): the
        // header strip is the card's own top band, and the selected
        // card turns the accent colour outright, as on the
        // reference build.
        fill_round(
            pixels,
            width,
            height,
            card_px.x,
            card_px.y,
            card_px.w,
            card_px.h,
            dip(CARD_RADIUS_GRID),
            if selected { p.accent_soft } else { p.card },
        );
        if state.pressed && card.contains(state.pointer.0, state.pointer.1) {
            let (ink, alpha) = p.ink;
            fill_round_alpha(
                pixels,
                width,
                height,
                card_px.x,
                card_px.y,
                card_px.w,
                card_px.h,
                dip(CARD_RADIUS_GRID),
                ink,
                alpha,
            );
        }
        let title_color = if selected { p.accent_ink } else { p.text };
        // Header strip: favicon (or a letter tile), the title, close.
        let title_cy = dip(card.y + CARD_TITLE_H / 2.0);
        match &tab.favicon {
            Some((fw, fh, bytes)) => {
                blit_favicon(
                    pixels,
                    width,
                    height,
                    dip(card.x + 11.0),
                    title_cy - dip(10.0),
                    dip(20.0),
                    *fw,
                    *fh,
                    bytes,
                );
            }
            None => {
                let tile = dip(20.0);
                fill_round(
                    pixels,
                    width,
                    height,
                    dip(card.x + 11.0),
                    title_cy - tile / 2.0,
                    tile,
                    tile,
                    dip(5.0),
                    p.popup,
                );
                let initial: String = tab
                    .title
                    .chars()
                    .next()
                    .unwrap_or('?')
                    .to_uppercase()
                    .collect();
                let tw = text_width(state.fonts, &initial, CARD_FONT);
                draw_text(
                    pixels,
                    width,
                    height,
                    state.fonts,
                    dip(card.x + 11.0) + tile / 2.0 - tw / 2.0,
                    baseline(title_cy, dip(CARD_FONT)),
                    CARD_FONT,
                    p.primary,
                    &initial,
                );
            }
        }
        let title = elide(
            state.fonts,
            &tab.title,
            CARD_FONT,
            dip(card.w - 40.0 - 44.0),
        );
        draw_text(
            pixels,
            width,
            height,
            state.fonts,
            dip(card.x + 40.0),
            baseline(title_cy, dip(CARD_FONT)),
            CARD_FONT,
            title_color,
            &title,
        );
        let close_rect = switcher_close_rect(card);
        let (ccx, ccy) = close_rect.center();
        if state.pressed && close_rect.contains(state.pointer.0, state.pointer.1) {
            let (ink, alpha) = p.ink_pressed;
            fill_circle_alpha(
                pixels,
                width,
                height,
                dip(ccx),
                dip(ccy),
                dip(16.0),
                ink,
                alpha,
            );
        }
        glyph_icon(
            pixels,
            width,
            height,
            dip(ccx),
            dip(ccy),
            dip(18.0),
            Glyph::Close,
            if selected {
                p.accent_ink
            } else {
                p.text_secondary
            },
        );
        // Thumbnail area: the page snapshot on a real host; here the
        // page-toned area with the site glyph, as the harness and
        // hosts without snapshots paint it. Its corners follow the
        // reference card: 12 DIP at the top, 20 at the bottom
        // (`tab_grid_card_thumbnail_corner_radius_top` / `_bottom`).
        let thumb = Rect {
            x: card_px.x + dip(THUMB_INSET),
            y: dip(card.y + CARD_TITLE_H),
            w: card_px.w - dip(2.0 * THUMB_INSET),
            h: card_px.h - dip(CARD_TITLE_H) - dip(THUMB_INSET),
        };
        fill_round4(
            pixels,
            width,
            height,
            thumb.x,
            thumb.y,
            thumb.w,
            thumb.h,
            dip(12.0),
            dip(12.0),
            dip(20.0),
            dip(20.0),
            p.page,
        );
        let (tcx, tcy) = (thumb.x + thumb.w / 2.0, thumb.y + thumb.h / 2.0);
        glyph_icon(
            pixels,
            width,
            height,
            tcx,
            tcy,
            dip(36.0),
            Glyph::Globe,
            p.text_secondary,
        );
    }

    // The top zone rides above the scrolling grid: repaint its
    // background, then the controls and the search pill.
    fill_rect(
        pixels,
        width,
        height,
        0.0,
        0.0,
        dip(state.width),
        dip(SWITCHER_GRID_TOP),
        p.frame,
    );
    paint_switcher_bar(pixels, width, height, state);

    if visible.is_empty() {
        // An empty list (only reachable for the private list) gets
        // the reference's empty-state treatment: a glyph and an
        // explanation, centred on the page.
        let (cx, cy) = (state.width / 2.0, state.height * 0.42);
        glyph_icon(
            pixels,
            width,
            height,
            dip(cx),
            dip(cy),
            dip(48.0),
            Glyph::Incognito,
            p.text_secondary,
        );
        let label = "No private tabs";
        let tw = text_width(state.fonts, label, 16.0);
        draw_text(
            pixels,
            width,
            height,
            state.fonts,
            dip(cx) - tw / 2.0,
            baseline(dip(cy + 52.0), dip(16.0)),
            16.0,
            p.text,
            label,
        );
        let sub = "Tabs you open in private mode will show up here.";
        let tw = text_width(state.fonts, sub, SMALL_FONT);
        draw_text(
            pixels,
            width,
            height,
            state.fonts,
            dip(cx) - tw / 2.0,
            baseline(dip(cy + 76.0), dip(SMALL_FONT)),
            SMALL_FONT,
            p.text_secondary,
            sub,
        );
    }
}

/// The switcher's top bar: the accent new-tab button, the centred
/// segmented list toggle, the overflow button, and the tab-search
/// pill — the reference build's composition. (Its ⋮ opens a small
/// menu there; this frame's button leaves the switcher, the action
/// its close button has always carried — see `hit`.)
fn paint_switcher_bar(pixels: &mut [u32], width: u32, height: u32, state: &State<'_>) {
    let p = pal();
    // Search pill first (it sits below the button row).
    let search = switcher_search_rect(state);
    fill_round(
        pixels,
        width,
        height,
        dip(search.x),
        dip(search.y),
        dip(search.w),
        dip(search.h),
        dip(search.h / 2.0),
        p.card,
    );
    draw_text(
        pixels,
        width,
        height,
        state.fonts,
        dip(search.x + 16.0),
        baseline(dip(search.y + search.h / 2.0), dip(16.0)),
        16.0,
        p.text_secondary,
        "Search your tabs",
    );

    // New-tab button: the accent rounded square.
    let plus = switcher_plus_rect(state);
    let (pcx, pcy) = plus.center();
    fill_round(
        pixels,
        width,
        height,
        dip(plus.x),
        dip(plus.y),
        dip(plus.w),
        dip(plus.h),
        dip(14.0),
        p.accent_soft,
    );
    if state.pressed && plus.contains(state.pointer.0, state.pointer.1) {
        let (ink, alpha) = p.ink_pressed;
        fill_round_alpha(
            pixels,
            width,
            height,
            dip(plus.x),
            dip(plus.y),
            dip(plus.w),
            dip(plus.h),
            dip(14.0),
            ink,
            alpha,
        );
    }
    glyph_icon(
        pixels,
        width,
        height,
        dip(pcx),
        dip(pcy),
        dip(24.0),
        Glyph::Plus,
        p.accent_ink,
    );

    // Segmented toggle: track, the active segment's fill, then the
    // segment contents (the normal list's count in its rounded
    // square; the private glyph).
    let toggle = switcher_toggle_rect(state);
    fill_round(
        pixels,
        width,
        height,
        dip(toggle.x),
        dip(toggle.y),
        dip(toggle.w),
        dip(toggle.h),
        dip(toggle.h / 2.0),
        p.tonal,
    );
    for private in [false, true] {
        let segment = switcher_toggle_segment(state, private);
        let (cx, cy) = segment.center();
        let active = private == state.switcher_private;
        if active {
            fill_round(
                pixels,
                width,
                height,
                dip(segment.x) + dip(3.0),
                dip(segment.y) + dip(3.0),
                dip(segment.w) - dip(6.0),
                dip(segment.h) - dip(6.0),
                dip(segment.h / 2.0),
                p.segment,
            );
        }
        if state.pressed && segment.contains(state.pointer.0, state.pointer.1) {
            let (ink, alpha) = p.ink_pressed;
            fill_circle_alpha(
                pixels,
                width,
                height,
                dip(cx),
                dip(cy),
                dip(20.0),
                ink,
                alpha,
            );
        }
        let color = if active { p.text } else { p.text_secondary };
        if private {
            glyph_icon(
                pixels,
                width,
                height,
                dip(cx),
                dip(cy),
                dip(20.0),
                Glyph::Incognito,
                color,
            );
        } else {
            // The count square: a rounded-square outline carrying
            // the normal list's tab count.
            let size = dip(20.0);
            let (x, y) = (dip(cx) - size / 2.0, dip(cy) - size / 2.0);
            stroke_round(
                pixels,
                width,
                height,
                x,
                y,
                size,
                size,
                dip(5.0),
                dip(2.0),
                color,
            );
            let count = state
                .tabs
                .iter()
                .filter(|tab| !tab.private)
                .count()
                .to_string();
            let tw = text_width(state.fonts, &count, SMALL_FONT);
            draw_text(
                pixels,
                width,
                height,
                state.fonts,
                dip(cx) - tw / 2.0,
                baseline(dip(cy), dip(SMALL_FONT)),
                SMALL_FONT,
                color,
                &count,
            );
        }
    }

    // Overflow button at the right.
    let menu = switcher_menu_rect(state);
    let (mcx, mcy) = menu.center();
    if state.pressed && menu.contains(state.pointer.0, state.pointer.1) {
        let (ink, alpha) = p.ink_pressed;
        fill_circle_alpha(
            pixels,
            width,
            height,
            dip(mcx),
            dip(mcy),
            dip(22.0),
            ink,
            alpha,
        );
    }
    glyph_icon(
        pixels,
        width,
        height,
        dip(mcx),
        dip(mcy),
        dip(24.0),
        Glyph::Dots,
        p.text_secondary,
    );
}

// Hit testing: the mirror of paint, topmost surface first.

pub fn hit(state: &State<'_>, x: f32, y: f32) -> Hit {
    if state.switcher {
        if switcher_plus_rect(state).contains(x, y) {
            return Hit::NewTab;
        }
        // The ⋮ button leaves the switcher (see paint_switcher_bar).
        if switcher_menu_rect(state).contains(x, y) {
            return Hit::SwitcherClose;
        }
        for private in [false, true] {
            if switcher_toggle_segment(state, private).contains(x, y) {
                return Hit::SwitcherMode(private);
            }
        }
        // The search pill is paint-only; the whole top zone is inert
        // for the grid.
        if y < SWITCHER_GRID_TOP {
            return Hit::None;
        }
        // Cards are laid out by visible position but report the
        // tab's global index.
        for (position, global) in visible_tabs(state).iter().enumerate() {
            let card = switcher_card_rect(state, position);
            if card.bottom() < SWITCHER_GRID_TOP || card.y > state.height {
                continue;
            }
            if switcher_close_rect(card).contains(x, y) {
                return Hit::CloseTab(*global);
            }
            if card.contains(x, y) {
                return Hit::Tab(*global);
            }
        }
        return Hit::None;
    }
    if state.menu_open {
        let sheet = menu_rect(state);
        if !sheet.contains(x, y) {
            return Hit::None;
        }
        for (index, action) in MENU_ICON_ROW.iter().enumerate() {
            if menu_icon_rect(state, index).contains(x, y) {
                return Hit::MenuAction(*action);
            }
        }
        // Rows are hittable only in the list zone below the fixed
        // icon row (they scroll under it).
        if y < sheet.y + MENU_ICON_ROW_H {
            return Hit::None;
        }
        for (index, (action, _, _)) in menu_items(state.lite).iter().enumerate() {
            if menu_row_rect(state, index).contains(x, y) {
                return Hit::MenuAction(*action);
            }
        }
        return Hit::None;
    }
    if state.omnibox_focused && !state.suggestions.is_empty() {
        for index in 0..state.suggestions.len() {
            if suggestion_row_rect(state, index).contains(x, y) {
                return Hit::Suggestion(index);
            }
        }
    }
    let bar = bar_layout(state);
    if state.omnibox_focused {
        if let Some(clear) = clear_button_rect(state, &bar) {
            if clear.contains(x, y) {
                return Hit::ClearText;
            }
        }
        if bar.pill.contains(x, y) {
            return Hit::Omnibox;
        }
        // A tap on the page leaves editing, as in the reference.
        if y >= bar_bottom(state) {
            return Hit::Unfocus;
        }
        return Hit::None;
    }
    if bar.chip.contains(x, y) {
        return Hit::PageInfo;
    }
    if bar.pill.contains(x, y) {
        return Hit::Omnibox;
    }
    if bar.tabs_button.contains(x, y) {
        return Hit::TabSwitcher;
    }
    if bar.menu_button.contains(x, y) {
        return Hit::Menu;
    }
    if y < bar_bottom(state) {
        return Hit::None;
    }
    Hit::Content
}

/// The omnibox display text for a URL: scheme and `www.` elided, the
/// same simplification the desktop frame applies.
fn display_url(url: &str) -> String {
    let text = url.trim();
    let text = text
        .strip_prefix("https://")
        .or_else(|| text.strip_prefix("http://"))
        .unwrap_or(text);
    let text = text.strip_prefix("www.").unwrap_or(text);
    if text == "mithu://newtab" || text.is_empty() {
        return String::new();
    }
    text.trim_end_matches('/').to_string()
}

/// Truncate `text` with an ellipsis so it fits `max_w` device pixels
/// at logical `size`.
fn elide(fonts: &FontBook, text: &str, size: f32, max_w: f32) -> String {
    if max_w <= 0.0 || text_width(fonts, text, size) <= max_w {
        return text.to_string();
    }
    let ellipsis = "…";
    let ew = text_width(fonts, ellipsis, size);
    let mut out = String::new();
    for ch in text.chars() {
        let candidate = format!("{out}{ch}");
        if text_width(fonts, &candidate, size) + ew > max_w {
            break;
        }
        out = candidate;
    }
    format!("{out}{ellipsis}")
}

/// Baseline for text vertically centred at `center_y` (device px),
/// given the device-pixel font size: the cap-height centring the
/// desktop frame uses (0.714 em).
fn baseline(center_y: f32, size: f32) -> f32 {
    (center_y + size * 0.714 / 2.0).round()
}

// Raster helpers, mirroring `chrome`'s (which are private to it).

fn put(pixels: &mut [u32], width: u32, height: u32, x: i32, y: i32, color: u32) {
    if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
        return;
    }
    pixels[(y as u32 * width + x as u32) as usize] = color;
}

fn mix(fg: u32, bg: u32, alpha: u8) -> u32 {
    let a = alpha as u32;
    let inv = 255 - a;
    let ch = |shift: u32| {
        ((((fg >> shift) & 255) * a + ((bg >> shift) & 255) * inv + 127) / 255) << shift
    };
    ch(16) | ch(8) | ch(0)
}

fn blend(pixels: &mut [u32], width: u32, height: u32, x: i32, y: i32, color: u32, alpha: u8) {
    if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
        return;
    }
    let dest = &mut pixels[(y as u32 * width + x as u32) as usize];
    *dest = mix(color, *dest, alpha);
}

fn fill_rect(
    pixels: &mut [u32],
    width: u32,
    height: u32,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    color: u32,
) {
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

fn fill_rect_alpha(
    pixels: &mut [u32],
    width: u32,
    height: u32,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    color: u32,
    alpha: u8,
) {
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

fn fill_path(pixels: &mut [u32], width: u32, height: u32, path: &Path, color: u32, alpha: u8) {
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
    let Some(mut mask) = Mask::new(mw, mh) else {
        return;
    };
    mask.fill_path(
        path,
        FillRule::Winding,
        true,
        Transform::from_translate(-x0 as f32, -y0 as f32),
    );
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

fn rrect(x: f32, y: f32, w: f32, h: f32, radius: f32) -> Option<Path> {
    const K: f32 = 0.552_284_8;
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let r = radius.clamp(0.0, (w / 2.0).min(h / 2.0));
    let (right, bottom) = (x + w, y + h);
    let mut p = PathBuilder::new();
    p.move_to(x + r, y);
    p.line_to(right - r, y);
    if r > 0.0 {
        p.cubic_to(right - r + K * r, y, right, y + r - K * r, right, y + r);
    }
    p.line_to(right, bottom - r);
    if r > 0.0 {
        p.cubic_to(
            right,
            bottom - r + K * r,
            right - r + K * r,
            bottom,
            right - r,
            bottom,
        );
    }
    p.line_to(x + r, bottom);
    if r > 0.0 {
        p.cubic_to(x + r - K * r, bottom, x, bottom - r + K * r, x, bottom - r);
    }
    p.line_to(x, y + r);
    if r > 0.0 {
        p.cubic_to(x, y + r - K * r, x + r - K * r, y, x + r, y);
    }
    p.close();
    p.finish()
}

fn fill_round(
    pixels: &mut [u32],
    width: u32,
    height: u32,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
    color: u32,
) {
    fill_round_alpha(pixels, width, height, x, y, w, h, radius, color, 255);
}

fn fill_round_alpha(
    pixels: &mut [u32],
    width: u32,
    height: u32,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
    color: u32,
    alpha: u8,
) {
    if let Some(path) = rrect(x, y, w, h, radius) {
        fill_path(pixels, width, height, &path, color, alpha);
    }
}

/// Fill a rounded rect whose corners take different radii
/// (top-left, top-right, bottom-right, bottom-left) — the tab
/// thumbnail's shape (12 DIP top, 20 DIP bottom).
#[allow(clippy::too_many_arguments)]
fn fill_round4(
    pixels: &mut [u32],
    width: u32,
    height: u32,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    tl: f32,
    tr: f32,
    br: f32,
    bl: f32,
    color: u32,
) {
    const K: f32 = 0.552_284_8;
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let cap = (w / 2.0).min(h / 2.0);
    let (tl, tr, br, bl) = (
        tl.clamp(0.0, cap),
        tr.clamp(0.0, cap),
        br.clamp(0.0, cap),
        bl.clamp(0.0, cap),
    );
    let (right, bottom) = (x + w, y + h);
    let mut p = PathBuilder::new();
    p.move_to(x + tl, y);
    p.line_to(right - tr, y);
    if tr > 0.0 {
        p.cubic_to(right - tr + K * tr, y, right, y + tr - K * tr, right, y + tr);
    }
    p.line_to(right, bottom - br);
    if br > 0.0 {
        p.cubic_to(right, bottom - br + K * br, right - br + K * br, bottom, right - br, bottom);
    }
    p.line_to(x + bl, bottom);
    if bl > 0.0 {
        p.cubic_to(x + bl - K * bl, bottom, x, bottom - bl + K * bl, x, bottom - bl);
    }
    p.line_to(x, y + tl);
    if tl > 0.0 {
        p.cubic_to(x, y + tl - K * tl, x + tl - K * tl, y, x + tl, y);
    }
    p.close();
    if let Some(path) = p.finish() {
        fill_path(pixels, width, height, &path, color, 255);
    }
}

fn stroke_round(
    pixels: &mut [u32],
    width: u32,
    height: u32,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
    thickness: f32,
    color: u32,
) {
    let Some(path) = rrect(
        x + thickness / 2.0,
        y + thickness / 2.0,
        w - thickness,
        h - thickness,
        (radius - thickness / 2.0).max(0.0),
    ) else {
        return;
    };
    let stroke = sk::Stroke {
        width: thickness,
        ..sk::Stroke::default()
    };
    if let Some(outline) = path.stroke(&stroke, 1.0) {
        fill_path(pixels, width, height, &outline, color, 255);
    }
}

fn fill_circle_alpha(
    pixels: &mut [u32],
    width: u32,
    height: u32,
    cx: f32,
    cy: f32,
    radius: f32,
    color: u32,
    alpha: u8,
) {
    if let Some(path) = PathBuilder::from_circle(cx, cy, radius.max(0.5)) {
        fill_path(pixels, width, height, &path, color, alpha);
    }
}

/// A surface with the views elevation shadow under it: the same
/// two-layer model the desktop frame uses (see `chrome`'s `shadow`),
/// so phone and desktop popups cast identical shadows.
fn elevated(pixels: &mut [u32], width: u32, height: u32, rect: Rect, radius: f32, color: u32) {
    shadow(pixels, width, height, rect, radius);
    fill_round(
        pixels, width, height, rect.x, rect.y, rect.w, rect.h, radius, color,
    );
}

/// The shadow Chromium's BubbleBorder draws for bubbles and menus
/// (STANDARD_SHADOW): two black layers, both offset (0, 2 DIP) — a
/// key layer blurred 4 DIP at alpha 0x33 and an ambient layer blurred
/// 6 DIP at alpha 0x1A. The colours are plain black at those alphas
/// in light and dark themes alike, so there is no dark-mode boost
/// (the model this module used before, which spread a heavier shadow
/// in the dark theme, is gone).
fn shadow(pixels: &mut [u32], width: u32, height: u32, rect: Rect, radius: f32) {
    // Widest, weakest layer first so the tighter key layer lands on top.
    shadow_layer(pixels, width, height, rect, radius, 6.0, 0x1A);
    shadow_layer(pixels, width, height, rect, radius, 4.0, 0x33);
}

/// One blurred black layer of the popup shadow; mirrors `chrome`'s
/// helper of the same name. `blur` is the falloff distance outside
/// the shape in DIP and `alpha` the layer's nominal opacity; blurring
/// a solid shape halves its coverage right at the edge, so the
/// visible peak outside is `alpha` / 2, fading to zero `blur` DIP
/// out. With no real blur available, the layer is approximated by
/// concentric rounded rects whose per-step alpha composites to that
/// peak at the edge.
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

fn blit_favicon(
    pixels: &mut [u32],
    width: u32,
    height: u32,
    x: f32,
    y: f32,
    dest: f32,
    fw: u32,
    fh: u32,
    bytes: &[u8],
) {
    if fw == 0 || fh == 0 || bytes.len() < (fw * fh * 4) as usize {
        return;
    }
    let dest = dest.round().max(1.0) as u32;
    let left = x.round() as i32;
    let top = y.round() as i32;
    for row in 0..dest {
        for col in 0..dest {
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
            blend(
                pixels,
                width,
                height,
                left + col as i32,
                top + row as i32,
                color,
                (a / n) as u8,
            );
        }
    }
}

fn text_lut(color: u32) -> &'static [u8; 256] {
    use std::sync::OnceLock;
    static DARK_TEXT: OnceLock<[u8; 256]> = OnceLock::new();
    static LIGHT_TEXT: OnceLock<[u8; 256]> = OnceLock::new();
    let luma =
        (((color >> 16) & 255) * 299 + ((color >> 8) & 255) * 587 + (color & 255) * 114) / 1000;
    let build = |gamma: f32| {
        let mut table = [0u8; 256];
        for (index, slot) in table.iter_mut().enumerate() {
            let c = index as f32 / 255.0;
            *slot = (c.powf(1.0 / gamma) * 255.0).round().clamp(0.0, 255.0) as u8;
        }
        table
    };
    if luma < 128 {
        DARK_TEXT.get_or_init(|| build(1.45))
    } else {
        LIGHT_TEXT.get_or_init(|| build(1.2))
    }
}

/// Width of `text` in device pixels at logical `size` (the same
/// convention as `chrome`'s `text_width`).
fn text_width(fonts: &FontBook, text: &str, size: f32) -> f32 {
    let size = snap(size, paint_scale()).max(1.0);
    fonts
        .shape(text, size, false, false, "")
        .iter()
        .map(|glyph| glyph.advance)
        .sum()
}

fn draw_text(
    pixels: &mut [u32],
    width: u32,
    height: u32,
    fonts: &FontBook,
    x: f32,
    baseline_y: f32,
    size: f32,
    color: u32,
    text: &str,
) {
    let size = snap(size, paint_scale()).max(1.0);
    let glyphs = fonts.shape(text, size, false, false, "");
    let lut = text_lut(color);
    let baseline_y = baseline_y.round();
    let mut pen = x.round();
    for glyph in glyphs {
        blit_glyph(pixels, width, height, pen, baseline_y, &glyph, color, lut);
        pen += glyph.advance;
    }
}

fn blit_glyph(
    pixels: &mut [u32],
    width: u32,
    height: u32,
    pen: f32,
    baseline_y: f32,
    glyph: &TextGlyph,
    color: u32,
    lut: &[u8; 256],
) {
    let left = (pen + glyph.x_offset).round() as i32 + glyph.xmin;
    let top = glyph_top(baseline_y, glyph);
    for row in 0..glyph.height {
        for col in 0..glyph.width {
            let raw = glyph.coverage[row * glyph.width + col];
            if raw == 0 {
                continue;
            }
            let coverage = lut[raw as usize] as u32;
            if coverage > 0 {
                blend(
                    pixels,
                    width,
                    height,
                    left + col as i32,
                    top + row as i32,
                    color,
                    coverage.min(255) as u8,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fonts() -> FontBook {
        FontBook::bundled()
    }

    fn tab(title: &str, url: &str) -> TabPaint {
        TabPaint {
            title: title.into(),
            url: url.into(),
            favicon: None,
            private: false,
        }
    }

    fn sample_state(fonts: &FontBook) -> State<'_> {
        State {
            width: 390.0,
            height: 844.0,
            tabs: vec![
                tab(
                    "Wikipedia, the free encyclopedia",
                    "https://en.wikipedia.org/wiki/Main_Page",
                ),
                tab("Rust Programming Language", "https://www.rust-lang.org/"),
                tab("New Tab", "mithu://newtab"),
            ],
            active: 0,
            omnibox: "https://en.wikipedia.org/wiki/Main_Page".into(),
            omnibox_focused: false,
            cursor: 0,
            secure: Secure::Https,
            bookmarked: false,
            can_back: true,
            can_forward: false,
            loading: false,
            progress: 0.0,
            suggestions: Vec::new(),
            suggestion: None,
            menu_open: false,
            menu_scroll: 0.0,
            desktop_site: false,
            toolbar_hidden: 0.0,
            switcher: false,
            switcher_private: false,
            switcher_scroll: 0.0,
            pointer: (-1.0, -1.0),
            pressed: false,
            fonts,
            scale: 1.0,
            dark: false,
            lite: false,
        }
    }

    #[test]
    fn toolbar_targets_are_touch_sized() {
        let fonts = fonts();
        let state = sample_state(&fonts);
        let bar = bar_layout(&state);
        // Every toolbar control meets the 48 DIP touch minimum, and
        // the pill never runs under the buttons.
        assert!(bar.tabs_button.w >= TOUCH && bar.tabs_button.h >= TOUCH);
        assert!(bar.menu_button.w >= TOUCH && bar.menu_button.h >= TOUCH);
        assert!(bar.chip.w >= TOUCH);
        assert!(bar.pill.right() <= bar.tabs_button.x);
        assert!(bar.pill.h >= 40.0);
        // Focused: the pill owns the whole bar.
        let mut focused = sample_state(&fonts);
        focused.omnibox_focused = true;
        let bar = bar_layout(&focused);
        assert_eq!(bar.tabs_button.w, 0.0);
        assert!(bar.pill.w >= focused.width - 2.0 * BAR_MARGIN - 1.0);
    }

    #[test]
    fn hit_testing_matches_the_toolbar() {
        let fonts = fonts();
        let state = sample_state(&fonts);
        let bar = bar_layout(&state);
        let (cx, cy) = bar.menu_button.center();
        assert_eq!(hit(&state, cx, cy), Hit::Menu);
        let (cx, cy) = bar.tabs_button.center();
        assert_eq!(hit(&state, cx, cy), Hit::TabSwitcher);
        let (cx, cy) = bar.chip.center();
        assert_eq!(hit(&state, cx, cy), Hit::PageInfo);
        let (cx, cy) = bar.pill.center();
        assert_eq!(hit(&state, cx, cy), Hit::Omnibox);
        assert_eq!(hit(&state, 200.0, 500.0), Hit::Content);
    }

    #[test]
    fn menu_geometry_and_lite_filtering() {
        let fonts = fonts();
        let mut state = sample_state(&fonts);
        state.menu_open = true;
        let sheet = menu_rect(&state);
        assert!(sheet.right() <= state.width);
        // The sheet is anchored at the top, overlapping the toolbar
        // band, and capped above the screen's bottom edge.
        assert_eq!(sheet.y, MENU_TOP);
        assert!(sheet.bottom() <= state.height - 24.0 + 0.01);
        // The full list is taller than the capped sheet: it scrolls.
        assert!(menu_max_scroll(&state) > 0.0);
        // Rows on screen hit-test to their actions.
        for (index, (action, _, _)) in menu_items(false).iter().enumerate() {
            let rect = menu_row_rect(&state, index);
            if rect.bottom() > sheet.bottom() {
                continue;
            }
            assert_eq!(
                hit(&state, rect.x + 20.0, rect.y + 26.0),
                Hit::MenuAction(*action)
            );
            assert!(rect.h >= TOUCH);
        }
        // Scrolled to the end, the last row is on the sheet and hits.
        state.menu_scroll = menu_max_scroll(&state);
        let last = menu_items(false).len() - 1;
        let rect = menu_row_rect(&state, last);
        assert!(rect.bottom() <= sheet.bottom() + 0.01);
        assert_eq!(
            hit(&state, rect.x + 20.0, rect.y + 26.0),
            Hit::MenuAction(menu_items(false)[last].0)
        );
        // Lite drops the full-edition-only rows.
        let lite_labels: Vec<&str> = menu_items(true)
            .iter()
            .map(|(_, label, _)| *label)
            .collect();
        assert!(lite_labels.contains(&"Downloads"));
        assert!(!lite_labels.contains(&"Desktop site"));
        assert!(!lite_labels.contains(&"New private tab"));
        assert!(menu_items(true).len() < menu_items(false).len());
    }

    #[test]
    fn switcher_cards_hit_test() {
        let fonts = fonts();
        let mut state = sample_state(&fonts);
        state.switcher = true;
        let card = switcher_card_rect(&state, 1);
        assert_eq!(hit(&state, card.x + 20.0, card.y + 60.0), Hit::Tab(1));
        let close = switcher_close_rect(card);
        let (cx, cy) = close.center();
        assert_eq!(hit(&state, cx, cy), Hit::CloseTab(1));
        let new_tab = switcher_plus_rect(&state);
        let (cx, cy) = new_tab.center();
        assert_eq!(hit(&state, cx, cy), Hit::NewTab);
        // The ⋮ button leaves the switcher.
        let menu = switcher_menu_rect(&state);
        let (cx, cy) = menu.center();
        assert_eq!(hit(&state, cx, cy), Hit::SwitcherClose);
        // The search pill is paint-only.
        let search = switcher_search_rect(&state);
        let (cx, cy) = search.center();
        assert_eq!(hit(&state, cx, cy), Hit::None);
        // Two columns fit the phone width exactly.
        let (col_w, _) = switcher_card_size(&state);
        assert!((2.0 * col_w + GRID_GAP + 2.0 * GRID_PAD - state.width).abs() < 0.01);
    }

    #[test]
    fn menu_order_and_grouping_match_the_reference() {
        use MenuAction::*;
        let actions: Vec<MenuAction> = menu_items(false).iter().map(|(a, _, _)| *a).collect();
        assert_eq!(
            actions,
            vec![
                NewTab, PrivateTab, NewGroup, History, DeleteData, SiteControls, Downloads,
                Bookmarks, RecentTabs, Share, Find, Translate, Listen, ReadingMode, AddToHome,
                DesktopSite, Settings, Help,
            ]
        );
        assert_eq!(
            MENU_ICON_ROW,
            [Back, Forward, Star, DownloadPage, Reload]
        );
        let lite: Vec<MenuAction> = menu_items(true).iter().map(|(a, _, _)| *a).collect();
        assert_eq!(
            lite,
            vec![
                NewTab, History, Downloads, Bookmarks, Share, Find, Settings, Help,
            ]
        );
        // Four group dividers per edition.
        for lite in [false, true] {
            let dividers = menu_slots(lite)
                .iter()
                .filter(|slot| matches!(slot, MenuSlot::Divider))
                .count();
            assert_eq!(dividers, 4);
        }
        let fonts = fonts();
        let mut state = sample_state(&fonts);
        state.menu_open = true;
        // History (first row of group two) starts one divider slot
        // below the divider-free position.
        let new_group = menu_row_rect(&state, 2);
        let history = menu_row_rect(&state, 3);
        assert!((history.y - new_group.y - MENU_ROW - MENU_DIVIDER_H).abs() < 0.01);
        // A divider slot itself is not a hit target.
        let divider = menu_slot_rect(&state, 3);
        assert_eq!(
            hit(&state, divider.x + 20.0, divider.y + divider.h / 2.0),
            Hit::None
        );
        // Every list row on the sheet still hit-tests to its action.
        let sheet = menu_rect(&state);
        for (index, (action, _, _)) in menu_items(false).iter().enumerate() {
            let rect = menu_row_rect(&state, index);
            if rect.bottom() > sheet.bottom() {
                continue;
            }
            assert_eq!(
                hit(&state, rect.x + 20.0, rect.y + 26.0),
                Hit::MenuAction(*action)
            );
        }
    }

    #[test]
    fn toolbar_scroll_translates_the_bar() {
        let fonts = fonts();
        let mut state = sample_state(&fonts);
        // Fully hidden: the pill is off the top and taps are content.
        state.toolbar_hidden = TOOLBAR_H;
        let bar = bar_layout(&state);
        assert!(bar.pill.bottom() <= 0.0);
        assert_eq!(hit(&state, 200.0, 10.0), Hit::Content);
        assert_eq!(visible_top_inset(&state), 0.0);
        // Half hidden: the visible inset tracks the bar.
        state.toolbar_hidden = TOOLBAR_H / 2.0;
        assert!((visible_top_inset(&state) - TOOLBAR_H / 2.0).abs() < 1.0);
        // Focusing the omnibox forces the bar shown.
        state.omnibox_focused = true;
        let bar = bar_layout(&state);
        assert!((bar.pill.y - (TOOLBAR_H - OMNIBOX_H) / 2.0).abs() < 0.01);
        // So does opening the menu.
        state.omnibox_focused = false;
        state.menu_open = true;
        assert_eq!(bar_bottom(&state), TOOLBAR_H);
    }

    #[test]
    fn hidden_toolbar_leaves_the_page_alone() {
        let fonts = fonts();
        let mut state = sample_state(&fonts);
        state.toolbar_hidden = TOOLBAR_H;
        let (w, h) = (390u32, 844u32);
        let mut pixels = vec![0xffffffu32; (w * h) as usize];
        paint(&mut pixels, w, h, &state);
        assert!(pixels.iter().all(|px| *px == 0xffffff));
        // Half hidden: the pill's lower half is on screen.
        state.toolbar_hidden = TOOLBAR_H / 2.0;
        let mut pixels = vec![0xffffffu32; (w * h) as usize];
        paint(&mut pixels, w, h, &state);
        let top_band = pixels
            .iter()
            .take((w * 20) as usize)
            .filter(|px| **px != 0xffffff)
            .count();
        assert!(top_band > 1_000, "half-hidden bar painted {top_band}");
    }

    #[test]
    fn focused_omnibox_clear_button_and_dismiss() {
        let fonts = fonts();
        let mut state = sample_state(&fonts);
        state.omnibox_focused = true;
        state.omnibox = "git".into();
        state.cursor = 3;
        let bar = bar_layout(&state);
        let clear = clear_button_rect(&state, &bar).expect("clear slot");
        let (cx, cy) = clear.center();
        assert_eq!(hit(&state, cx, cy), Hit::ClearText);
        // The leading chip keeps editing (it paints the search glyph).
        let (cx, cy) = bar.chip.center();
        assert_eq!(hit(&state, cx, cy), Hit::Omnibox);
        // A tap on the page leaves editing.
        assert_eq!(hit(&state, 200.0, 500.0), Hit::Unfocus);
        // Empty buffer: no clear slot.
        state.omnibox = String::new();
        state.cursor = 0;
        assert!(clear_button_rect(&state, &bar).is_none());
    }

    #[test]
    fn suggestion_rows_use_the_reference_height() {
        let fonts = fonts();
        let mut state = sample_state(&fonts);
        state.omnibox_focused = true;
        state.omnibox = "git".into();
        state.suggestions = crate::chrome::build_suggestions(
            "git",
            vec![
                Suggestion::history("GitHub".into(), "https://github.com/".into()),
                Suggestion::history(String::new(), "https://git-scm.com/".into()),
            ],
        );
        for index in 0..state.suggestions.len() {
            assert_eq!(suggestion_row_rect(&state, index).h, SUGGESTION_ROW);
        }
        let card = suggestions_rect(&state);
        assert_eq!(card.x, 0.0);
        assert_eq!(card.w, state.width);
        assert_eq!(card.y, TOOLBAR_H);
    }

    #[test]
    fn switcher_separates_private_tabs() {
        let fonts = fonts();
        let mut state = sample_state(&fonts);
        state.tabs.push(TabPaint {
            title: "Secret".into(),
            url: "https://secret.example/".into(),
            favicon: None,
            private: true,
        });
        state.switcher = true;
        // Normal list: the private tab is absent.
        assert_eq!(visible_tabs(&state), vec![0, 1, 2]);
        // Private list: one card, reporting the global index.
        state.switcher_private = true;
        assert_eq!(visible_tabs(&state), vec![3]);
        let card = switcher_card_rect(&state, 0);
        assert_eq!(hit(&state, card.x + 20.0, card.y + 60.0), Hit::Tab(3));
        let close = switcher_close_rect(card);
        let (cx, cy) = close.center();
        assert_eq!(hit(&state, cx, cy), Hit::CloseTab(3));
        // The toggle reports mode switches.
        for private in [false, true] {
            let segment = switcher_toggle_segment(&state, private);
            let (cx, cy) = segment.center();
            assert_eq!(hit(&state, cx, cy), Hit::SwitcherMode(private));
        }
        // Card thumbnails follow the reference portrait aspect.
        let (col_w, card_h) = switcher_card_size(&state);
        let thumb_h = card_h - CARD_TITLE_H - THUMB_INSET;
        assert!(((col_w - 2.0 * THUMB_INSET) / thumb_h - 0.85).abs() < 0.01);
    }

    #[test]
    fn paint_produces_ink_in_every_mode() {
        let fonts = fonts();
        for mutate in [
            |_s: &mut State<'_>| {},
            |s: &mut State<'_>| s.menu_open = true,
            |s: &mut State<'_>| s.switcher = true,
            |s: &mut State<'_>| {
                s.switcher = true;
                s.switcher_private = true;
                s.tabs.push(TabPaint {
                    title: "Secret".into(),
                    url: "https://secret.example/".into(),
                    favicon: None,
                    private: true,
                });
            },
            |s: &mut State<'_>| {
                s.switcher = true;
                s.switcher_private = true;
            },
            |s: &mut State<'_>| {
                s.omnibox_focused = true;
                s.omnibox = "git".into();
                s.suggestions = crate::chrome::build_suggestions(
                    "git",
                    vec![Suggestion::history(
                        "GitHub".into(),
                        "https://github.com/".into(),
                    )],
                );
            },
        ] {
            let mut state = sample_state(&fonts);
            mutate(&mut state);
            let (w, h) = (390u32, 844u32);
            let mut pixels = vec![0xffffffu32; (w * h) as usize];
            paint(&mut pixels, w, h, &state);
            // Every mode paints substantial chrome ink over the page.
            let painted = pixels.iter().filter(|px| **px != 0xffffff).count();
            assert!(painted > 5_000, "a mode painted almost nothing: {painted}");
        }
    }

    #[test]
    fn solid_glyphs_paint_ink() {
        // Every glyph in the mobile set rasterizes to something.
        for glyph in [
            Glyph::Back,
            Glyph::Forward,
            Glyph::Reload,
            Glyph::Stop,
            Glyph::Star,
            Glyph::StarFilled,
            Glyph::Download,
            Glyph::Plus,
            Glyph::Close,
            Glyph::Dots,
            Glyph::Search,
            Glyph::Home,
            Glyph::History,
            Glyph::Trash,
            Glyph::Sliders,
            Glyph::Incognito,
            Glyph::Grid,
            Glyph::Tabs,
            Glyph::Share,
            Glyph::FindPage,
            Glyph::Translate,
            Glyph::Listen,
            Glyph::Book,
            Glyph::Settings,
            Glyph::Help,
            Glyph::Info,
            Glyph::Lock,
            Glyph::NotSecure,
            Glyph::Globe,
            Glyph::NewTab,
        ] {
            let (w, h) = (48u32, 48u32);
            let mut pixels = vec![0xffffffu32; (w * h) as usize];
            PAINT_SCALE.set(1.0);
            paint_glyph(&mut pixels, w, h, 24.0, 24.0, 48.0, glyph, 0x1f1f1f);
            let ink = pixels.iter().filter(|px| **px != 0xffffff).count();
            assert!(ink > 40, "{glyph:?} painted only {ink} ink pixels");
        }
    }

    #[test]
    fn display_url_elides_like_the_desktop_frame() {
        assert_eq!(display_url("https://www.example.com/a/"), "example.com/a");
        assert_eq!(display_url("mithu://newtab"), "");
        assert_eq!(display_url("http://127.0.0.1:8080/x"), "127.0.0.1:8080/x");
    }
}

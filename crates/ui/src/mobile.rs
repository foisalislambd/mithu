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
//! - The overflow menu is a card anchored under the toolbar's right
//!   edge: an icon action row (forward, bookmark, download page, page
//!   info, reload — Chrome's Android main-menu icon row, in its order)
//!   over 48 DIP list rows grouped the way the reference groups them,
//!   with a divider between groups.
//! - The toolbar is a scroll-aware browser control: the shell feeds
//!   content scroll into [`State::toolbar_hidden`] and the bar
//!   translates off the top as the page scrolls down, snapping back or
//!   away when the gesture settles — the reference's browser-controls
//!   behaviour, modelled as state the host drives.
//! - Tabs open in a full-screen **tab switcher**: a two-column grid of
//!   cards (title bar with favicon and close button over a thumbnail
//!   area), the layout the reference uses on phones. Normal and
//!   private tabs live in two separate lists behind a mode toggle,
//!   and the private list always paints dark, as the reference's
//!   incognito switcher does.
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

use mithu_text::{FontBook, Glyph, glyph_top};
use resvg::tiny_skia::{self as sk, FillRule, Mask, Path, PathBuilder, Transform};

use crate::chrome::{Secure, Suggestion, SuggestionKind};
use crate::icons::{self, Kind};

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
/// Overflow menu row height and its top icon-row height.
const MENU_ROW: f32 = 48.0;
const MENU_ICON_ROW_H: f32 = 52.0;
/// The slot a group divider occupies in the overflow menu: a 1 DIP
/// rule with 8 DIP of air on each side, as in the reference's menu.
const MENU_DIVIDER_H: f32 = 17.0;
/// Omnibox suggestion row height. The reference uses one 60 DIP row
/// (`omnibox_suggestion_height`) for one- and two-line rows alike.
const SUGGESTION_ROW: f32 = 60.0;
/// Card corner radius for the menu and the suggestion dropdown.
const CARD_RADIUS: f32 = 16.0;
/// Tab-switcher geometry: page padding, column gap, card title bar.
const GRID_PAD: f32 = 12.0;
const GRID_GAP: f32 = 12.0;
const CARD_TITLE_H: f32 = 40.0;

const OMNIBOX_FONT: f32 = 16.0;
const MENU_FONT: f32 = 14.0;
const TITLE_FONT: f32 = 13.0;
const SMALL_FONT: f32 = 12.0;

// The GM3 baseline tokens, duplicated from `chrome` (its palette is
// private): the mobile frame must match the desktop frame pixel for
// pixel on shared surfaces, so the values are the same by construction.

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
    tonal: u32,
}

const LIGHT: Palette = Palette {
    frame: rgb(0xD3, 0xE3, 0xFD),
    toolbar: rgb(0xFF, 0xFF, 0xFF),
    omnibox: rgb(0xED, 0xF2, 0xFA),
    text: rgb(0x1F, 0x1F, 0x1F),
    text_secondary: rgb(0x47, 0x47, 0x47),
    disabled: rgb(0xA6, 0xA6, 0xA6),
    ink: (rgb(0x1F, 0x1F, 0x1F), 0x0F),
    ink_pressed: (rgb(0x1F, 0x1F, 0x1F), 0x14),
    content_separator: rgb(0xE1, 0xE3, 0xE1),
    popup: rgb(0xFF, 0xFF, 0xFF),
    divider: rgb(0xD3, 0xE3, 0xFD),
    primary: rgb(0x0B, 0x57, 0xD0),
    tonal: rgb(0xD3, 0xE3, 0xFD),
};

const DARK: Palette = Palette {
    frame: rgb(0x1F, 0x20, 0x20),
    toolbar: rgb(0x3C, 0x3C, 0x3C),
    omnibox: rgb(0x28, 0x28, 0x28),
    text: rgb(0xE3, 0xE3, 0xE3),
    text_secondary: rgb(0xC7, 0xC7, 0xC7),
    disabled: rgb(0x8B, 0x8B, 0x8B),
    ink: (rgb(0xFD, 0xFC, 0xFB), 0x1A),
    ink_pressed: (rgb(0xFD, 0xFC, 0xFB), 0x29),
    content_separator: rgb(0x44, 0x47, 0x46),
    popup: rgb(0x28, 0x28, 0x28),
    divider: rgb(0x5E, 0x5E, 0x5E),
    primary: rgb(0xA8, 0xC7, 0xFA),
    tonal: rgb(0x00, 0x4A, 0x77),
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

/// Overflow-menu entries. The first five are the sheet's icon row; the
/// rest are list rows (see [`menu_items`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MenuAction {
    Forward,
    Reload,
    Star,
    PageInfo,
    DownloadPage,
    NewTab,
    PrivateTab,
    History,
    Downloads,
    Bookmarks,
    Share,
    Find,
    AddToHome,
    DesktopSite,
    Settings,
    Help,
}

/// The sheet's top icon row, in the reference's order (Chrome for
/// Android's main menu: forward, bookmark this page, download page,
/// page info, reload). Forward disables in place when there is
/// nowhere to go, and reload becomes stop while a page loads.
pub const MENU_ICON_ROW: [MenuAction; 5] = [
    MenuAction::Forward,
    MenuAction::Star,
    MenuAction::DownloadPage,
    MenuAction::PageInfo,
    MenuAction::Reload,
];

/// The sheet's list rows for an edition, grouped the way the
/// reference's main menu groups them: tab creation, then library
/// pages, then page actions, then browser-level entries, with a
/// divider between groups. `(action, label, icon)` per row. Lite
/// keeps the essentials (tabs, history, downloads, bookmarks, share,
/// find, settings, help) in the same relative order and grouping; the
/// full edition adds private tabs, the home-screen shortcut, and the
/// desktop-site toggle.
fn menu_groups(lite: bool) -> Vec<Vec<(MenuAction, &'static str, Option<Kind>)>> {
    let mut groups = vec![
        vec![
            (MenuAction::NewTab, "New tab", Some(Kind::Plus)),
            (
                MenuAction::PrivateTab,
                "New private tab",
                Some(Kind::PrivateWindow),
            ),
        ],
        vec![
            (MenuAction::History, "History", Some(Kind::History)),
            (MenuAction::Downloads, "Downloads", Some(Kind::Download)),
            (
                MenuAction::Bookmarks,
                "Bookmarks",
                Some(Kind::StarFilled),
            ),
        ],
        vec![
            (MenuAction::Share, "Share", Some(Kind::Share)),
            (MenuAction::Find, "Find in page", Some(Kind::Search)),
            (MenuAction::AddToHome, "Add to Home screen", Some(Kind::Home)),
            (MenuAction::DesktopSite, "Desktop site", None),
        ],
        vec![
            (MenuAction::Settings, "Settings", Some(Kind::Settings)),
            (MenuAction::Help, "Help & feedback", Some(Kind::Help)),
        ],
    ];
    if lite {
        for group in &mut groups {
            group.retain(|(action, _, _)| {
                !matches!(
                    action,
                    MenuAction::PrivateTab | MenuAction::AddToHome | MenuAction::DesktopSite
                )
            });
        }
        groups.retain(|group| !group.is_empty());
    }
    groups
}

/// The sheet's list rows for an edition, flattened in display order.
pub fn menu_items(lite: bool) -> Vec<(MenuAction, &'static str, Option<Kind>)> {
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

fn menu_rect(state: &State<'_>) -> Rect {
    let w = (state.width - 16.0).min(344.0).max(0.0);
    let slots: f32 = menu_slots(state.lite)
        .iter()
        .map(|slot| match slot {
            MenuSlot::Item(_) => MENU_ROW,
            MenuSlot::Divider => MENU_DIVIDER_H,
        })
        .sum();
    Rect {
        x: (state.width - 8.0 - w).max(0.0),
        y: bar_bottom(state) + 8.0,
        w,
        h: MENU_ICON_ROW_H + slots + 9.0,
    }
}

fn menu_icon_rect(state: &State<'_>, index: usize) -> Rect {
    let sheet = menu_rect(state);
    let cell = sheet.w / MENU_ICON_ROW.len() as f32;
    Rect {
        x: sheet.x + cell * index as f32,
        y: sheet.y,
        w: cell,
        h: MENU_ICON_ROW_H,
    }
}

/// The rect of one sheet slot (a list row or a divider), by position
/// in the slot list.
fn menu_slot_rect(state: &State<'_>, slot_index: usize) -> Rect {
    let sheet = menu_rect(state);
    let mut y = sheet.y + MENU_ICON_ROW_H + 1.0;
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
    let mut y = sheet.y + MENU_ICON_ROW_H + 1.0;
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

/// Switcher header height (mode toggle + new-tab + close).
const SWITCHER_HEADER: f32 = 56.0;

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
    // Card = title bar + thumbnail + bottom inset. The thumbnail
    // follows the reference's portrait grid thumbnail aspect (width /
    // height = 0.85) inside 8 DIP side insets.
    let thumb_w = (col - 16.0).max(0.0);
    let thumb_h = thumb_w / 0.85;
    (col, CARD_TITLE_H + thumb_h + 8.0)
}

/// The card rect for the tab at *visible position* `index` in the
/// current switcher list (see [`visible_tabs`]).
fn switcher_card_rect(state: &State<'_>, index: usize) -> Rect {
    let (col_w, card_h) = switcher_card_size(state);
    let (col, row) = ((index % 2) as f32, (index / 2) as f32);
    Rect {
        x: GRID_PAD + col * (col_w + GRID_GAP),
        y: SWITCHER_HEADER + GRID_PAD + row * (card_h + GRID_GAP) - state.switcher_scroll,
        w: col_w,
        h: card_h,
    }
}

/// The switcher mode toggle: a two-segment pill at the header's left,
/// one segment per list (normal, private).
fn switcher_toggle_rect(state: &State<'_>) -> Rect {
    let _ = state;
    Rect {
        x: GRID_PAD,
        y: (SWITCHER_HEADER - 40.0) / 2.0,
        w: 112.0,
        h: 40.0,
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

fn switcher_close_rect(card: Rect) -> Rect {
    // A 32 DIP hit box at the title bar's right edge (the glyph is 16).
    Rect {
        x: card.right() - 36.0,
        y: card.y + 4.0,
        w: 32.0,
        h: 32.0,
    }
}

fn switcher_button_rect(state: &State<'_>, from_right: usize) -> Rect {
    Rect {
        x: state.width - TOUCH * (from_right as f32 + 1.0),
        y: (SWITCHER_HEADER - TOUCH) / 2.0,
        w: TOUCH,
        h: TOUCH,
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
            Kind::Menu,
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
        p.toolbar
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
    if state.omnibox_focused {
        stroke_round(
            pixels,
            width,
            height,
            pill.x,
            pill.y,
            pill.w,
            pill.h,
            pill.h / 2.0,
            dip(2.0),
            p.primary,
        );
    }

    let (cx, cy) = (
        dip(bar.chip.x + TOUCH / 2.0),
        dip(bar.chip.y + bar.chip.h / 2.0),
    );
    if state.omnibox_focused {
        // The reference leads the focused pill with the search glyph
        // (its engine icon slot), not a back arrow: leaving editing is
        // the system Back button's job, or a tap on the page.
        centered_icon(
            pixels,
            width,
            height,
            cx,
            cy,
            dip(ICON),
            Kind::Search,
            p.text_secondary,
        );
    } else {
        let kind = match state.secure {
            Secure::Https => Kind::PageInfo,
            Secure::Http => Kind::NotSecure,
            // The new-tab page (and any internal page whose display
            // text is empty) gets the search glyph, as in the
            // reference's empty omnibox.
            Secure::Internal if display_url(&state.omnibox).is_empty() => Kind::Search,
            Secure::Internal => Kind::Info,
        };
        centered_icon(
            pixels,
            width,
            height,
            cx,
            cy,
            dip(20.0),
            kind,
            p.text_secondary,
        );
    }

    // Trailing edge of the pill: while editing with text present, the
    // reference shows a clear (×) button there. (Stopping a load lives
    // in the menu's icon row, where reload becomes stop; the pill
    // itself carries no stop glyph.)
    let clear = clear_button_rect(state, bar);
    let text_right = if let Some(rect) = clear {
        centered_icon(
            pixels,
            width,
            height,
            dip(rect.x + rect.w / 2.0),
            dip(rect.y + rect.h / 2.0),
            dip(20.0),
            Kind::Close,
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
    kind: Kind,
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
    centered_icon(
        pixels,
        width,
        height,
        dip(cx),
        dip(cy),
        dip(ICON),
        kind,
        color,
    );
}

fn centered_icon(
    pixels: &mut [u32],
    width: u32,
    height: u32,
    cx: f32,
    cy: f32,
    size: f32,
    kind: Kind,
    color: u32,
) {
    icons::blit(
        pixels,
        width,
        height,
        cx - size / 2.0,
        cy - size / 2.0,
        size,
        kind,
        color,
    );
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
        let kind = match row.kind {
            SuggestionKind::History => Kind::History,
            SuggestionKind::Bookmark => Kind::StarFilled,
            SuggestionKind::Search => Kind::Search,
        };
        let (cx, cy) = (dip(rect.x + 30.0), dip(rect.y + rect.h / 2.0));
        centered_icon(
            pixels,
            width,
            height,
            cx,
            cy,
            dip(24.0),
            kind,
            p.text_secondary,
        );
        let text_x = dip(rect.x + 60.0);
        let max_w = dip(rect.w - 60.0 - 12.0);
        if row.two_line_mobile() {
            let primary = elide(state.fonts, row.primary(), 15.0, max_w);
            draw_text(
                pixels,
                width,
                height,
                state.fonts,
                text_x,
                baseline(dip(rect.y + rect.h / 2.0) - dip(10.0), dip(15.0)),
                15.0,
                p.text,
                &primary,
            );
            if let Some(secondary) = row.secondary() {
                let secondary = elide(state.fonts, &secondary, SMALL_FONT, max_w);
                draw_text(
                    pixels,
                    width,
                    height,
                    state.fonts,
                    text_x,
                    baseline(dip(rect.y + rect.h / 2.0) + dip(12.0), dip(SMALL_FONT)),
                    SMALL_FONT,
                    p.text_secondary,
                    &secondary,
                );
            }
        } else {
            let primary = elide(state.fonts, row.primary(), 15.0, max_w);
            draw_text(
                pixels,
                width,
                height,
                state.fonts,
                text_x,
                baseline(dip(rect.y + rect.h / 2.0), dip(15.0)),
                15.0,
                p.text,
                &primary,
            );
        }
    }
}

fn paint_menu(pixels: &mut [u32], width: u32, height: u32, state: &State<'_>) {
    let p = pal();
    // Scrim over the page under the sheet.
    fill_rect_alpha(
        pixels,
        width,
        height,
        0.0,
        dip(bar_bottom(state)),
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
    elevated(pixels, width, height, sheet_px, dip(12.0), p.popup);

    for (index, action) in MENU_ICON_ROW.iter().enumerate() {
        let rect = menu_icon_rect(state, index);
        let (cx, cy) = rect.center();
        let (kind, enabled) = match action {
            MenuAction::Forward => (Kind::Forward, state.can_forward),
            MenuAction::Reload => (
                if state.loading {
                    Kind::Stop
                } else {
                    Kind::Reload
                },
                true,
            ),
            MenuAction::Star => (
                if state.bookmarked {
                    Kind::StarFilled
                } else {
                    Kind::Star
                },
                true,
            ),
            // Saving the page is meaningless on internal pages, where
            // the reference disables its download entry too.
            MenuAction::DownloadPage => (
                Kind::Download,
                !matches!(state.secure, Secure::Internal),
            ),
            _ => (Kind::Info, true),
        };
        let color = if enabled {
            p.text_secondary
        } else {
            p.disabled
        };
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
        centered_icon(
            pixels,
            width,
            height,
            dip(cx),
            dip(cy),
            dip(ICON),
            kind,
            color,
        );
    }
    fill_rect(
        pixels,
        width,
        height,
        sheet_px.x,
        dip(sheet.y + MENU_ICON_ROW_H),
        sheet_px.w,
        1.0,
        p.divider,
    );

    // Group dividers: a hairline across the sheet at each slot's
    // centre.
    for (slot_index, slot) in menu_slots(state.lite).iter().enumerate() {
        if matches!(slot, MenuSlot::Divider) {
            let rect = menu_slot_rect(state, slot_index);
            fill_rect(
                pixels,
                width,
                height,
                sheet_px.x,
                dip(rect.y + rect.h / 2.0),
                sheet_px.w,
                1.0,
                p.divider,
            );
        }
    }

    for (index, (action, label, icon)) in menu_items(state.lite).iter().enumerate() {
        let rect = menu_row_rect(state, index);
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
        let text_x = if let Some(kind) = icon {
            let (cx, cy) = (rect.x + 28.0, rect.y + rect.h / 2.0);
            centered_icon(
                pixels,
                width,
                height,
                dip(cx),
                dip(cy),
                dip(20.0),
                *kind,
                p.text_secondary,
            );
            rect.x + 56.0
        } else {
            rect.x + 56.0
        };
        let center_y = dip(rect.y + rect.h / 2.0);
        draw_text(
            pixels,
            width,
            height,
            state.fonts,
            dip(text_x),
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
                draw_check(pixels, width, height, bx, by, box_size, p.popup);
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

    // Header: the mode toggle at the left (the reference separates
    // its normal and incognito lists behind a toggle like this);
    // new-tab and close at the right, each a 48 DIP target. (The
    // reference's grid header carries no tab-count title; the count
    // lives on the toolbar's tab button.)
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
        if private == state.switcher_private {
            fill_round(
                pixels,
                width,
                height,
                dip(segment.x) + dip(2.0),
                dip(segment.y) + dip(2.0),
                dip(segment.w) - dip(4.0),
                dip(segment.h) - dip(4.0),
                dip(segment.h / 2.0),
                p.popup,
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
        let kind = if private {
            Kind::PrivateWindow
        } else {
            Kind::TabGroups
        };
        let color = if private == state.switcher_private {
            p.text
        } else {
            p.text_secondary
        };
        centered_icon(
            pixels,
            width,
            height,
            dip(cx),
            dip(cy),
            dip(20.0),
            kind,
            color,
        );
    }
    let new_tab = switcher_button_rect(state, 1);
    icon_button(pixels, width, height, state, new_tab, Kind::Plus, true);
    let close = switcher_button_rect(state, 0);
    icon_button(pixels, width, height, state, close, Kind::Close, true);

    let visible = visible_tabs(state);
    if visible.is_empty() {
        // An empty list (only reachable for the private list) gets
        // the reference's empty-state treatment: a glyph and an
        // explanation, centred on the page.
        let (cx, cy) = (state.width / 2.0, state.height * 0.38);
        centered_icon(
            pixels,
            width,
            height,
            dip(cx),
            dip(cy),
            dip(48.0),
            Kind::PrivateWindow,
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
        return;
    }

    for (position, global) in visible.iter().enumerate() {
        let index = *global;
        let tab = &state.tabs[index];
        let card = switcher_card_rect(state, position);
        if card.bottom() < SWITCHER_HEADER || card.y > state.height {
            continue;
        }
        let card_px = Rect {
            x: dip(card.x),
            y: dip(card.y),
            w: dip(card.w),
            h: dip(card.h),
        };
        fill_round(
            pixels,
            width,
            height,
            card_px.x,
            card_px.y,
            card_px.w,
            card_px.h,
            dip(12.0),
            p.popup,
        );
        if index == state.active {
            stroke_round(
                pixels,
                width,
                height,
                card_px.x,
                card_px.y,
                card_px.w,
                card_px.h,
                dip(12.0),
                dip(2.0),
                p.primary,
            );
        }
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
                dip(12.0),
                ink,
                alpha,
            );
        }
        // Title bar: favicon (or a letter tile), the title, close.
        let title_cy = dip(card.y + CARD_TITLE_H / 2.0);
        match &tab.favicon {
            Some((fw, fh, bytes)) => {
                blit_favicon(
                    pixels,
                    width,
                    height,
                    dip(card.x + 12.0),
                    title_cy - dip(8.0),
                    dip(16.0),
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
                    dip(card.x + 10.0),
                    title_cy - tile / 2.0,
                    tile,
                    tile,
                    dip(5.0),
                    p.tonal,
                );
                let initial: String = tab
                    .title
                    .chars()
                    .next()
                    .unwrap_or('?')
                    .to_uppercase()
                    .collect();
                let tw = text_width(state.fonts, &initial, TITLE_FONT);
                draw_text(
                    pixels,
                    width,
                    height,
                    state.fonts,
                    dip(card.x + 10.0) + tile / 2.0 - tw / 2.0,
                    baseline(title_cy, dip(TITLE_FONT)),
                    TITLE_FONT,
                    p.primary,
                    &initial,
                );
            }
        }
        let title = elide(
            state.fonts,
            &tab.title,
            TITLE_FONT,
            dip(card.w - 44.0 - 40.0),
        );
        draw_text(
            pixels,
            width,
            height,
            state.fonts,
            dip(card.x + 38.0),
            baseline(title_cy, dip(TITLE_FONT)),
            TITLE_FONT,
            p.text,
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
        centered_icon(
            pixels,
            width,
            height,
            dip(ccx),
            dip(ccy),
            dip(18.0),
            Kind::Close,
            p.text_secondary,
        );
        // Thumbnail area: the page snapshot on a real host; here the
        // omnibox-tinted area with the site glyph, as the harness and
        // hosts without snapshots paint it.
        let thumb = Rect {
            x: card_px.x + dip(8.0),
            y: dip(card.y + CARD_TITLE_H),
            w: card_px.w - dip(16.0),
            h: card_px.h - dip(CARD_TITLE_H) - dip(8.0),
        };
        fill_round(
            pixels,
            width,
            height,
            thumb.x,
            thumb.y,
            thumb.w,
            thumb.h,
            dip(8.0),
            p.omnibox,
        );
        let (tcx, tcy) = (thumb.x + thumb.w / 2.0, thumb.y + thumb.h / 2.0);
        centered_icon(
            pixels,
            width,
            height,
            tcx,
            tcy,
            dip(36.0),
            Kind::Globe,
            p.text_secondary,
        );
    }
}

// Hit testing: the mirror of paint, topmost surface first.

pub fn hit(state: &State<'_>, x: f32, y: f32) -> Hit {
    if state.switcher {
        let close = switcher_button_rect(state, 0);
        if close.contains(x, y) {
            return Hit::SwitcherClose;
        }
        let new_tab = switcher_button_rect(state, 1);
        if new_tab.contains(x, y) {
            return Hit::NewTab;
        }
        for private in [false, true] {
            if switcher_toggle_segment(state, private).contains(x, y) {
                return Hit::SwitcherMode(private);
            }
        }
        // Cards are laid out by visible position but report the
        // tab's global index.
        for (position, global) in visible_tabs(state).iter().enumerate() {
            let card = switcher_card_rect(state, position);
            if card.bottom() < SWITCHER_HEADER || card.y > state.height {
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
        for (index, action) in MENU_ICON_ROW.iter().enumerate() {
            if menu_icon_rect(state, index).contains(x, y) {
                return Hit::MenuAction(*action);
            }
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
    glyph: &Glyph,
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
        assert!(sheet.y >= TOOLBAR_H);
        for (index, (action, _, _)) in menu_items(false).iter().enumerate() {
            let rect = menu_row_rect(&state, index);
            assert_eq!(
                hit(&state, rect.x + 20.0, rect.y + 24.0),
                Hit::MenuAction(*action)
            );
            assert!(rect.h >= TOUCH);
        }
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
        let new_tab = switcher_button_rect(&state, 1);
        let (cx, cy) = new_tab.center();
        assert_eq!(hit(&state, cx, cy), Hit::NewTab);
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
                NewTab, PrivateTab, History, Downloads, Bookmarks, Share, Find, AddToHome,
                DesktopSite, Settings, Help,
            ]
        );
        assert_eq!(
            MENU_ICON_ROW,
            [Forward, Star, DownloadPage, PageInfo, Reload]
        );
        let lite: Vec<MenuAction> = menu_items(true).iter().map(|(a, _, _)| *a).collect();
        assert_eq!(
            lite,
            vec![
                NewTab, History, Downloads, Bookmarks, Share, Find, Settings, Help,
            ]
        );
        // Three group dividers per edition.
        for lite in [false, true] {
            let dividers = menu_slots(lite)
                .iter()
                .filter(|slot| matches!(slot, MenuSlot::Divider))
                .count();
            assert_eq!(dividers, 3);
        }
        let fonts = fonts();
        let mut state = sample_state(&fonts);
        state.menu_open = true;
        // History (first row of group two) starts one divider slot
        // below the divider-free position.
        let private = menu_row_rect(&state, 1);
        let history = menu_row_rect(&state, 2);
        assert!((history.y - private.y - MENU_ROW - MENU_DIVIDER_H).abs() < 0.01);
        // A divider slot itself is not a hit target.
        let divider = menu_slot_rect(&state, 2);
        assert_eq!(
            hit(&state, divider.x + 20.0, divider.y + divider.h / 2.0),
            Hit::None
        );
        // Every list row still hit-tests to its action.
        for (index, (action, _, _)) in menu_items(false).iter().enumerate() {
            let rect = menu_row_rect(&state, index);
            assert_eq!(
                hit(&state, rect.x + 20.0, rect.y + 24.0),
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
        let thumb_h = card_h - CARD_TITLE_H - 8.0;
        assert!(((col_w - 16.0) / thumb_h - 0.85).abs() < 0.01);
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
    fn display_url_elides_like_the_desktop_frame() {
        assert_eq!(display_url("https://www.example.com/a/"), "example.com/a");
        assert_eq!(display_url("mithu://newtab"), "");
        assert_eq!(display_url("http://127.0.0.1:8080/x"), "127.0.0.1:8080/x");
    }
}

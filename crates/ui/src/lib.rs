//! Desktop frame shared by the Servo build and Mithu Lite.
//!
//! The tab strip, toolbar, omnibox, bookmarks bar, and status bubble are
//! painted here. Lucide outline icons are rasterized in [`icons`]. Neither
//! build draws a Google or Chrome mark.

use url::Url;

pub mod brand;
pub mod chrome;
pub mod clipboard;
pub mod frame;
pub mod icons;
pub mod memory;
pub mod menus;
pub mod mobile;
pub mod pages;
pub mod scroll;
pub mod v05;
pub use browser_ui;

/// Top of the toolbar: kTabStripHeight (41) minus kTabstripToolbarOverlap (1).
pub const TAB_H: f32 = 40.0;
/// kToolbarButtonHeight (34) + TOOLBAR_INTERIOR_MARGIN (6) above and below.
pub const TOOLBAR_H: f32 = 46.0;
/// kBookmarkBarButtonHeight (28) + 6.
pub const BOOKMARK_BAR_H: f32 = 34.0;
pub const CAPTION_W: f32 = 46.0;
pub const BTN: f32 = 34.0;

pub const TAB_STRIP: u32 = rgb(211, 227, 253);
pub const TOOLBAR: u32 = rgb(255, 255, 255);
pub const ICON: u32 = rgb(71, 71, 71);
pub const ICON_OFF: u32 = rgb(143, 143, 143);
pub const OMNIBOX: u32 = rgb(237, 242, 250);
pub const ADDRESS: u32 = rgb(255, 255, 255);
pub const ADDRESS_BORDER: u32 = rgb(199, 199, 199);
pub const ADDRESS_FOCUS: u32 = rgb(11, 87, 208);
pub const INK: u32 = rgb(31, 31, 31);
pub const MUTED: u32 = rgb(71, 71, 71);
pub const HOVER: u32 = rgb(168, 199, 250);
pub const PLUS: u32 = rgb(236, 243, 254);
pub const STAR: u32 = rgb(242, 180, 0);
pub const PAGE: u32 = rgb(255, 255, 255);

pub const fn rgb(r: u32, g: u32, b: u32) -> u32 {
    (r << 16) | (g << 8) | b
}

/// Turn omnibox text into a URL. A hostname without a scheme is HTTPS.
/// Other text is a DuckDuckGo query. No Google host is used.
pub fn parse_location(input: &str) -> Url {
    let text = input.trim();
    if text.is_empty() {
        return Url::parse("about:blank").expect("blank");
    }
        if text.starts_with("about:")
        || text.starts_with("data:")
        || text.starts_with("file:")
        || text.contains("://")
    {
        return maybe_https(
            Url::parse(text).unwrap_or_else(|_| Url::parse("about:blank").expect("blank")),
        );
    }
    if !text.contains(' ') && text.contains('.') {
        return Url::parse(&format!("https://{text}"))
            .unwrap_or_else(|_| Url::parse("about:blank").expect("blank"));
    }
    maybe_https(pages::search_url(&search_engine(), text))
}

/// Whether [`parse_location`] would treat the input as a URL rather than
/// a search query: it carries a scheme, or it is a bare hostname. The
/// omnibox uses this to decide whether the dropdown offers a search row.
pub fn is_url_like(input: &str) -> bool {
    let text = input.trim();
    if text.is_empty() {
        return false;
    }
    if text.starts_with("about:")
        || text.starts_with("data:")
        || text.starts_with("file:")
        || text.contains("://")
    {
        return true;
    }
    !text.contains(' ') && text.contains('.')
}

fn maybe_https(mut url: Url) -> Url {
    if https_only() && url.scheme() == "http" {
        let host = url.host_str().unwrap_or("");
        let local = host == "localhost" || host == "127.0.0.1" || host == "::1";
        if !local {
            let _ = url.set_scheme("https");
        }
    }
    url
}

fn search_engine() -> String {
    SEARCH_ENGINE.with(|engine| engine.borrow().clone())
}

thread_local! {
    static SEARCH_ENGINE: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
    static SEARCH_LABEL: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
    static HTTPS_ONLY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Display name of the address-bar search engine, for the omnibox placeholder.
pub fn search_engine_label() -> String {
    SEARCH_LABEL.with(|label| {
        let label = label.borrow();
        if label.is_empty() { "DuckDuckGo".into() } else { label.clone() }
    })
}

pub fn set_search_label(label: &str) {
    SEARCH_LABEL.with(|slot| *slot.borrow_mut() = label.to_string());
}

/// Address-bar search used by both editions. Empty or unknown keeps DuckDuckGo.
/// A custom engine id is kept when it is not one of the built-in names; the
/// template is registered separately by [`pages::sync_runtime`].
pub fn set_search_engine(name: &str) {
    let name = match name {
        "bing" | "wikipedia" | "duckduckgo" => name.to_string(),
        other if !other.is_empty() && pages::known_engine(other) => other.to_string(),
        _ => "duckduckgo".into(),
    };
    SEARCH_ENGINE.with(|engine| *engine.borrow_mut() = name);
}

/// When set, explicit `http://` locations (other than localhost) open as HTTPS.
pub fn set_https_only(on: bool) {
    HTTPS_ONLY.with(|cell| cell.set(on));
}

pub fn https_only() -> bool {
    HTTPS_ONLY.with(|cell| cell.get())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn location_parser_uses_https_and_not_a_google_host() {
        let url = parse_location("example.com");
        assert_eq!(url.as_str(), "https://example.com/");
        let search = parse_location("mithu browser");
        assert_eq!(search.domain(), Some("duckduckgo.com"));
        set_https_only(true);
        assert_eq!(
            parse_location("http://example.com/a").as_str(),
            "https://example.com/a"
        );
        assert_eq!(
            parse_location("http://127.0.0.1/a").as_str(),
            "http://127.0.0.1/a"
        );
        set_https_only(false);
    }

    #[test]
    fn url_like_agrees_with_the_location_parser() {
        // Hostnames and scheme-ful inputs are URLs; anything else is a
        // search query. Each case is checked against parse_location's own
        // outcome (a duckduckgo.com result means it searched).
        for input in [
            "example.com",
            "https://example.com/a",
            "about:blank",
            "127.0.0.1:8080/x",
        ] {
            assert!(is_url_like(input), "{input}");
            assert_ne!(
                parse_location(input).domain(),
                Some("duckduckgo.com"),
                "{input}"
            );
        }
        for input in ["", "mithu browser", "localhost", "what is rust"] {
            assert!(!is_url_like(input), "{input}");
        }
        assert_eq!(
            parse_location("mithu browser").domain(),
            Some("duckduckgo.com")
        );
    }

    #[test]
    fn chrome_height_includes_the_bookmarks_bar() {
        let fonts = mithu_text::FontBook::load();
        let state = chrome::State {
            width: 1280.0,
            height: 800.0,
            tabs: vec![chrome::TabPaint {
                title: "New Tab".into(),
                url: String::new(),
                favicon: None,
                group: 0,
                group_name: String::new(),
                collapsed: false,
                pinned: false,
            }],
            active: 0,
            omnibox: String::new(),
            omnibox_focused: false,
            cursor: 0,
            secure: chrome::Secure::Internal,
            bookmarked: false,
            bookmarks: Vec::new(),
            bookmarks_open: true,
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
            fonts: &fonts,
            scale: 1.0,
            dark: false,
            show_home: true,
            group_editor: false,
            permission_prompt: "",
        };
        // Bar switched on but no bookmarks: section hidden, no space.
        assert_eq!(chrome::content_chrome(&state), TAB_H + TOOLBAR_H);
        let mut with_bookmark = state;
        with_bookmark.bookmarks = vec![("Example".into(), "https://example.com/".into())];
        assert_eq!(
            chrome::content_chrome(&with_bookmark),
            TAB_H + TOOLBAR_H + BOOKMARK_BAR_H
        );
        let state = with_bookmark;
        let mut pixels = vec![0u32; 1280 * 800];
        chrome::paint(&mut pixels, 1280, 800, &state);
        assert!(pixels.iter().any(|pixel| *pixel != 0));
    }

    #[test]
    fn bundled_fonts_paint_the_new_tab_title() {
        let fonts = mithu_text::FontBook::bundled();
        let state = chrome::State {
            width: 1280.0,
            height: 800.0,
            tabs: vec![chrome::TabPaint {
                title: "New Tab".into(),
                url: String::new(),
                favicon: None,
                group: 0,
                group_name: String::new(),
                collapsed: false,
                pinned: false,
            }],
            active: 0,
            omnibox: String::new(),
            omnibox_focused: false,
            cursor: 0,
            secure: chrome::Secure::Internal,
            bookmarked: false,
            bookmarks: Vec::new(),
            bookmarks_open: true,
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
            fonts: &fonts,
            scale: 1.0,
            dark: false,
            show_home: true,
            group_editor: false,
            permission_prompt: "",
        };
        let mut pixels = vec![0u32; 1280 * 800];
        chrome::paint(&mut pixels, 1280, 800, &state);
        // The frame's new-tab surface used to be a painted logo page;
        // the HTML document owns the content area now, so the new-tab
        // text the frame itself draws is the tab's title in the strip.
        // A missing font fills that band with solid boxes, which have
        // no light pixels inside the ink.
        let mut dark = 0u32;
        let mut light_beside_dark = 0u32;
        for y in 6..32 {
            for x in 30..320 {
                let pixel = pixels[(y * 1280 + x) as usize];
                let dark_pixel = (pixel & 0xff) < 80;
                if dark_pixel {
                    dark += 1;
                    let right = pixels[(y * 1280 + x + 1) as usize];
                    if (right & 0xff) > 200 {
                        light_beside_dark += 1;
                    }
                }
            }
        }
        assert!(dark > 40, "no title ink, dark={dark}");
        assert!(
            light_beside_dark > 10,
            "title ink has no gaps, so the glyphs are boxes; edges={light_beside_dark}"
        );
        if let Ok(path) = std::env::var("MITHU_FRAME") {
            let mut ppm = format!("P6\n1280 800\n255\n").into_bytes();
            for pixel in &pixels {
                ppm.push(((pixel >> 16) & 255) as u8);
                ppm.push(((pixel >> 8) & 255) as u8);
                ppm.push((pixel & 255) as u8);
            }
            std::fs::write(path, ppm).expect("write frame");
        }
    }

    fn sample(fonts: &mithu_text::FontBook, scale: f32, dark: bool) -> chrome::State<'_> {
        chrome::State {
            width: 1100.0 * scale,
            height: 980.0 * scale,
            tabs: vec![
                chrome::TabPaint { title: "New Tab".into(), url: String::new(), favicon: None, group: 1, group_name: "Work".into(), collapsed: false, pinned: false },
                chrome::TabPaint { title: "Mithu notes".into(), url: String::new(), favicon: None, group: 1, group_name: "Work".into(), collapsed: true, pinned: false },
                chrome::TabPaint { title: "A longer page title".into(), url: String::new(), favicon: None, group: 0, group_name: String::new(), collapsed: false, pinned: false },
            ],
            active: 0,
            omnibox: String::new(),
            omnibox_focused: false,
            cursor: 0,
            secure: chrome::Secure::Https,
            bookmarked: true,
            bookmarks: vec![
                ("Notes".into(), "https://example.com/notes".into()),
                ("Maps".into(), "https://example.com/maps".into()),
            ],
            bookmarks_open: true,
            can_back: true,
            can_forward: false,
            loading: true,
            progress: 0.4,
            link_status: "https://example.com/notes".into(),
            pointer: (180.0 * scale, 70.0 * scale),
            pressed: false,
            menu: Some(chrome::Popup::App),
            menu_labels: menus::labels(&menus::app_menu(), 100),
            submenu_at: Some(5),
            submenu_labels: menus::labels(&menus::children(menus::MenuId::History), 100),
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
            scale,
            dark,
            show_home: true,
            group_editor: false,
            permission_prompt: "",
        }
    }

    #[test]
    fn write_ui_contact_sheets() {
        let Ok(dir) = std::env::var("MITHU_UI_DIR") else {
            return;
        };
        let fonts = mithu_text::FontBook::bundled();
        for (name, scale, dark) in [
            ("100", 1.0, false),
            ("125", 1.25, false),
            ("150", 1.5, false),
            ("200", 2.0, false),
            ("100-dark", 1.0, true),
        ] {
            let state = sample(&fonts, scale, dark);
            let w = state.width.round() as u32;
            let h = state.height.round() as u32;
            let mut pixels = vec![0u32; (w * h) as usize];
            chrome::paint(&mut pixels, w, h, &state);
            let path = std::path::Path::new(&dir).join(format!("frame-{name}.ppm"));
            write_ppm(&path, &pixels, w, h);
        }
        let mut grouped = sample(&fonts, 1.0, false);
        grouped.menu = None;
        grouped.group_editor = true;
        grouped.permission_prompt = "example.com wants camera";
        let w = grouped.width.round() as u32;
        let h = grouped.height.round() as u32;
        let mut pixels = vec![0u32; (w * h) as usize];
        chrome::paint(&mut pixels, w, h, &grouped);
        write_ppm(&std::path::Path::new(&dir).join("group-permission.ppm"), &pixels, w, h);
    }

    fn write_ppm(path: &std::path::Path, pixels: &[u32], w: u32, h: u32) {
        let mut ppm = format!("P6\n{w} {h}\n255\n").into_bytes();
        for pixel in pixels {
            ppm.push(((pixel >> 16) & 255) as u8);
            ppm.push(((pixel >> 8) & 255) as u8);
            ppm.push((pixel & 255) as u8);
        }
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(path, ppm).expect("write ppm");
    }
}

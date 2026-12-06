//! Paint the desktop frame headlessly and write PNGs for review.
//!
//! `cargo run -p mithu-ui --example chrome_shots -- <out-dir>`

use mithu_ui::chrome::{self, Popup, Secure, State, TabPaint};

fn tab(title: &str, group: u8) -> TabPaint {
    TabPaint {
        title: title.into(),
        url: String::new(),
        favicon: None,
        group,
        group_name: String::new(),
        collapsed: false,
        pinned: false,
    }
}

struct Scene {
    name: &'static str,
    dark: bool,
    scale: f32,
    pointer: (f32, f32),
    omnibox: &'static str,
    secure: Secure,
    focused: bool,
    menu: bool,
    loading: bool,
    bookmarks: bool,
    /// A lone New Tab tab at full window height. The page itself is
    /// the webview's HTML document; the frame paints nothing there.
    newtab: bool,
    /// Named tab group with its editor open and a permission prompt.
    group: bool,
    /// Page-info popup open under the omnibox.
    page_info: bool,
    /// Focused omnibox with the rich suggestion dropdown open.
    rich: bool,
    /// Focused omnibox showing an inline autocomplete suffix.
    autocomplete: bool,
    /// Downloads bubble open over a mix of download states.
    downloads: bool,
    /// Bookmark editor bubble open on a freshly added bookmark.
    bookmark_edit: bool,
    /// Transient zoom bubble showing 125%.
    zoom: bool,
    /// Delete-browsing-data dialog open.
    clear: bool,
    /// The first two tabs are pinned.
    pinned: bool,
    /// Sixty tabs: the strip overflows and scrolls.
    overflow: bool,
    /// Tab-search panel open with this filter typed.
    search_panel: bool,
    /// Active tab index and strip scroll offset (DIP) for the scene.
    active: usize,
    scroll: f32,
    query: &'static str,
}

/// The host matches for the typed text "git" in the dropdown scenes:
/// a bookmark and history rows, one of them without a title.
fn rich_matches() -> Vec<chrome::Suggestion> {
    vec![
        chrome::Suggestion::bookmark(
            "GitHub - foisalislambd/mithu: A Rust browser".into(),
            "https://github.com/foisalislambd/mithu".into(),
        ),
        chrome::Suggestion::history(
            "Git - Wikipedia".into(),
            "https://en.wikipedia.org/wiki/Git".into(),
        ),
        chrome::Suggestion::history(String::new(), "https://git-scm.com/docs".into()),
        chrome::Suggestion::history("GitHub Docs".into(), "https://docs.github.com/en".into()),
    ]
}

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "shots".into());
    std::fs::create_dir_all(&out).expect("out dir");
    let fonts = mithu_text::FontBook::load();
    let base = Scene {
        name: "light",
        dark: false,
        scale: 1.0,
        pointer: (-1.0, -1.0),
        omnibox: "https://en.wikipedia.org/wiki/Main_Page",
        secure: Secure::Https,
        focused: false,
        menu: false,
        loading: false,
        bookmarks: true,
        newtab: false,
        group: false,
        page_info: false,
        rich: false,
        autocomplete: false,
        downloads: false,
        bookmark_edit: false,
        zoom: false,
        clear: false,
        pinned: false,
        overflow: false,
        search_panel: false,
        active: 0,
        scroll: 0.0,
        query: "",
    };
    let scenes = [
        Scene { ..base },
        Scene { name: "dark", dark: true, ..base },
        Scene { name: "light-hover-tab", pointer: (420.0, 22.0), ..base },
        Scene { name: "dark-hover-tab", dark: true, pointer: (420.0, 22.0), ..base },
        Scene { name: "light-hover-back", pointer: (60.0, 63.0), ..base },
        Scene { name: "light-http", omnibox: "http://neverssl.com/", secure: Secure::Http, ..base },
        Scene { name: "light-newtab", omnibox: "", secure: Secure::Internal, ..base },
        Scene { name: "light-focused", focused: true, ..base },
        Scene { name: "light-menu", menu: true, ..base },
        Scene { name: "dark-menu", dark: true, menu: true, ..base },
        Scene { name: "light-loading", loading: true, ..base },
        Scene { name: "light-2x", scale: 2.0, ..base },
        Scene { name: "light-nobookmarks", bookmarks: false, ..base },
        Scene { name: "dark-newtab-page", dark: true, omnibox: "", secure: Secure::Internal, newtab: true, ..base },
        Scene { name: "light-menu-newtab", omnibox: "", secure: Secure::Internal, menu: true, newtab: true, ..base },
        Scene { name: "light-group-permission", omnibox: "https://example.com/notes", newtab: false, group: true, ..base },
        Scene { name: "light-page-info", page_info: true, ..base },
        Scene { name: "light-page-info-http", omnibox: "http://neverssl.com/", secure: Secure::Http, page_info: true, ..base },
        Scene { name: "light-suggestions", focused: true, omnibox: "git", rich: true, ..base },
        Scene { name: "light-autocomplete", focused: true, omnibox: "git", autocomplete: true, ..base },
        Scene { name: "light-downloads", downloads: true, ..base },
        Scene { name: "light-bookmark-editor", bookmark_edit: true, ..base },
        Scene { name: "light-zoom-bubble", zoom: true, ..base },
        Scene { name: "light-clear-data", clear: true, ..base },
        Scene { name: "light-pinned-tabs", pinned: true, ..base },
        Scene { name: "light-overflow-tabs", overflow: true, active: 12, scroll: 132.0, ..base },
        Scene { name: "light-tab-search-filter", search_panel: true, query: "git", ..base },
    ];
    for scene in scenes {
        let s = scene.scale;
        let (w, h) = (1280.0 * s, 220.0 * s);
        let mut tabs = vec![
            tab("Wikipedia, the free encyclopedia", 0),
            tab("Rust Programming Language", 0),
            tab("GitHub - foisalislambd/mithu: A Rust browser", 0),
            tab("New Tab", 0),
        ];
        if scene.newtab {
            tabs = vec![tab("New Tab", 0)];
        }
        if scene.group {
            tabs = vec![tab("Notes - example.com", 1), tab("Maps - example.com", 1), tab("Rust Programming Language", 0)];
            tabs[0].group_name = "Work".into();
            tabs[1].group_name = "Work".into();
        }
        // URLs for the tab-search filter and two pinned tabs.
        let urls = [
            "https://en.wikipedia.org/wiki/Main_Page",
            "https://www.rust-lang.org/",
            "https://github.com/foisalislambd/mithu",
            "mithu://newtab",
        ];
        for (tab, url) in tabs.iter_mut().zip(urls.iter()) {
            tab.url = url.to_string();
        }
        if scene.pinned {
            tabs[0].pinned = true;
            tabs[1].pinned = true;
        }
        if scene.overflow {
            tabs = (0..60)
                .map(|i| {
                    let mut t = tab(&format!("Example page number {}", i + 1), 0);
                    t.url = format!("https://example.com/page-{}", i + 1);
                    t
                })
                .collect();
        }
        let menu_labels: Vec<String> = mithu_ui::menus::labels(&mithu_ui::menus::app_menu(), 100);
        // The dropdown scenes run the real suggestion pipeline: the
        // builder adds the search row for the query "git", and the
        // autocomplete scene takes its suffix from the model.
        let (suggestions, completion) = if scene.rich {
            (
                chrome::build_suggestions("git", rich_matches()),
                String::new(),
            )
        } else if scene.autocomplete {
            let rows = chrome::build_suggestions(
                "git",
                vec![chrome::Suggestion::history(
                    "GitHub - foisalislambd/mithu: A Rust browser".into(),
                    "https://github.com/foisalislambd/mithu".into(),
                )],
            );
            let suffix = chrome::completion_suffix("git", &rows).unwrap_or_default();
            (rows, suffix)
        } else {
            (Vec::new(), String::new())
        };
        let state = State {
            width: w,
            height: h,
            tabs,
            active: scene.active,
            omnibox: scene.omnibox.into(),
            omnibox_focused: scene.focused,
            cursor: scene.omnibox.chars().count(),
            secure: scene.secure,
            bookmarked: scene.bookmark_edit,
            bookmarks: vec![
                ("Mithu".into(), "https://github.com/foisalislambd/mithu".into()),
                ("Rust docs".into(), "https://doc.rust-lang.org".into()),
                ("Wikipedia".into(), "https://wikipedia.org".into()),
            ],
            bookmarks_open: scene.bookmarks,
            can_back: true,
            can_forward: false,
            loading: scene.loading,
            progress: 0.4,
            link_status: String::new(),
            pointer: (scene.pointer.0 * s, scene.pointer.1 * s),
            pressed: false,
            menu: if scene.menu { Some(Popup::App) } else { None },
            menu_labels,
            submenu_at: None,
            submenu_labels: Vec::new(),
            tab_search: scene.search_panel,
            tab_search_query: scene.query.into(),
            tab_search_sel: if scene.search_panel { Some(0) } else { None },
            tab_scroll: scene.scroll,
            maximized: false,
            extensions: false,
            profile: false,
            downloads: if scene.downloads {
                vec![
                    chrome::DownloadRow {
                        name: "photo.png".into(),
                        url: "https://example.com/photo.png".into(),
                        state: "done".into(),
                        received: 842_000,
                        total: Some(842_000),
                    },
                    chrome::DownloadRow {
                        name: "notes.pdf".into(),
                        url: "https://example.com/notes.pdf".into(),
                        state: "progressing".into(),
                        received: 120_000,
                        total: None,
                    },
                    chrome::DownloadRow {
                        name: "mithu-0.3.0.tar.gz".into(),
                        url: "https://example.com/mithu-0.3.0.tar.gz".into(),
                        state: "progressing".into(),
                        received: 3_400_000,
                        total: Some(8_200_000),
                    },
                ]
            } else {
                Vec::new()
            },
            downloads_open: scene.downloads,
            bookmark_editor: if scene.bookmark_edit {
                Some(chrome::BookmarkEditor::new(
                    "https://en.wikipedia.org/wiki/Main_Page",
                    "Wikipedia, the free encyclopedia",
                    "Bookmarks bar",
                    true,
                ))
            } else {
                None
            },
            zoom_bubble: if scene.zoom { Some(1.25) } else { None },
            clear_data: if scene.clear { Some(chrome::ClearData::new()) } else { None },
            popup_progress: 1.0,
            page_info: scene.page_info,
            tab_drag: None,
            suggestions,
            suggestion: None,
            completion,
            find_open: false,
            find_focused: false,
            find_query: String::new(),
            find_count: (0, 0),
            fonts: &fonts,
            scale: s,
            dark: scene.dark,
            show_home: true,
            group_editor: scene.group,
            permission_prompt: if scene.group { "example.com wants to use your camera" } else { "" },
        };
        let full = scene.newtab || scene.group;
        let dropdown = scene.rich || scene.autocomplete;
        let (pw, ph) = (
            w as u32,
            if full || scene.clear {
                800.0 * s
            } else if scene.menu {
                720.0 * s
            } else if dropdown || scene.downloads || scene.search_panel {
                420.0 * s
            } else if scene.bookmark_edit || scene.zoom {
                340.0 * s
            } else {
                h
            } as u32,
        );
        let state = State { height: ph as f32, ..state };
        let page = if scene.dark { 0x202124 } else { 0xffffff };
        let mut pixels = vec![page; (pw * ph) as usize];
        chrome::paint(&mut pixels, pw, ph, &state);
        let path = format!("{out}/{}.png", scene.name);
        let file = std::fs::File::create(&path).expect("png");
        let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), pw, ph);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().expect("header");
        let mut bytes = Vec::with_capacity((pw * ph * 3) as usize);
        for px in pixels {
            bytes.extend_from_slice(&[(px >> 16) as u8, (px >> 8) as u8, px as u8]);
        }
        writer.write_image_data(&bytes).expect("write");
        println!("{path}");
    }
}

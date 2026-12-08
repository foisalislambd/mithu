//! Paint the mobile frame headlessly and write PNGs for review.
//!
//! `cargo run -p mithu-ui --example mobile_shots -- <out-dir>`
//!
//! Scenes are a 390×844 phone in portrait, the size the tab switcher
//! and overflow sheet are designed against. The page area is filled
//! with a flat page colour first, exactly as a host compositor would
//! present the web view under the frame.

use mithu_ui::chrome::{self, Secure, Suggestion};
use mithu_ui::mobile::{self, State, TabPaint};

fn tab(title: &str, url: &str, private: bool) -> TabPaint {
    TabPaint {
        title: title.into(),
        url: url.into(),
        favicon: None,
        private,
    }
}

fn base(fonts: &mithu_text::FontBook) -> State<'_> {
    State {
        width: 390.0,
        height: 844.0,
        tabs: vec![
            tab(
                "Wikipedia, the free encyclopedia",
                "https://en.wikipedia.org/wiki/Main_Page",
                false,
            ),
            tab(
                "Rust Programming Language",
                "https://www.rust-lang.org/",
                false,
            ),
            tab(
                "GitHub - foisalislambd/mithu: A Rust browser",
                "https://github.com/foisalislambd/mithu",
                false,
            ),
            tab("New Tab", "mithu://newtab", false),
            tab("Example Domain", "https://example.com/", true),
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

fn main() {
    let out = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "mobile-shots".into());
    std::fs::create_dir_all(&out).expect("out dir");
    let fonts = mithu_text::FontBook::load();

    let mut scenes: Vec<(&str, State<'_>)> = Vec::new();

    scenes.push(("mobile-light", base(&fonts)));
    scenes.push((
        "mobile-dark",
        State {
            dark: true,
            ..base(&fonts)
        },
    ));
    scenes.push((
        "mobile-newtab",
        State {
            omnibox: "mithu://newtab".into(),
            secure: Secure::Internal,
            active: 3,
            can_back: false,
            ..base(&fonts)
        },
    ));
    scenes.push((
        "mobile-loading",
        State {
            loading: true,
            progress: 0.45,
            ..base(&fonts)
        },
    ));
    let suggestions = chrome::build_suggestions(
        "git",
        vec![
            Suggestion::bookmark(
                "GitHub - foisalislambd/mithu: A Rust browser".into(),
                "https://github.com/foisalislambd/mithu".into(),
            ),
            Suggestion::history(
                "Git - Wikipedia".into(),
                "https://en.wikipedia.org/wiki/Git".into(),
            ),
            Suggestion::history(String::new(), "https://git-scm.com/docs".into()),
        ],
    );
    scenes.push((
        "mobile-focused",
        State {
            omnibox: "git".into(),
            omnibox_focused: true,
            cursor: 3,
            suggestions,
            ..base(&fonts)
        },
    ));
    scenes.push((
        "mobile-menu",
        State {
            menu_open: true,
            desktop_site: true,
            bookmarked: true,
            can_forward: true,
            ..base(&fonts)
        },
    ));
    scenes.push((
        "mobile-menu-dark",
        State {
            menu_open: true,
            dark: true,
            ..base(&fonts)
        },
    ));
    scenes.push((
        "mobile-menu-scrolled",
        State {
            menu_open: true,
            menu_scroll: 260.0,
            dark: true,
            ..base(&fonts)
        },
    ));
    scenes.push((
        "mobile-menu-lite",
        State {
            menu_open: true,
            lite: true,
            ..base(&fonts)
        },
    ));
    scenes.push((
        "mobile-switcher",
        State {
            switcher: true,
            ..base(&fonts)
        },
    ));
    scenes.push((
        "mobile-switcher-dark",
        State {
            switcher: true,
            dark: true,
            ..base(&fonts)
        },
    ));
    scenes.push((
        "mobile-toolbar-half",
        State {
            toolbar_hidden: mobile::TOOLBAR_H / 2.0,
            ..base(&fonts)
        },
    ));
    scenes.push((
        "mobile-toolbar-hidden",
        State {
            toolbar_hidden: mobile::TOOLBAR_H,
            ..base(&fonts)
        },
    ));
    scenes.push((
        "mobile-pressed-menu-row",
        State {
            menu_open: true,
            // Centre of the History row: sheet top 6 + icon row 72 +
            // three 52 DIP rows + half a row, inside the sheet.
            pointer: (200.0, 6.0 + 72.0 + 52.0 * 3.0 + 26.0),
            pressed: true,
            ..base(&fonts)
        },
    ));
    scenes.push((
        "mobile-switcher-private",
        State {
            switcher: true,
            switcher_private: true,
            ..base(&fonts)
        },
    ));
    scenes.push((
        "mobile-switcher-private-dark",
        State {
            switcher: true,
            switcher_private: true,
            dark: true,
            ..base(&fonts)
        },
    ));
    scenes.push((
        "mobile-switcher-private-empty",
        State {
            tabs: vec![
                tab(
                    "Wikipedia, the free encyclopedia",
                    "https://en.wikipedia.org/wiki/Main_Page",
                    false,
                ),
                tab("New Tab", "mithu://newtab", false),
            ],
            active: 0,
            switcher: true,
            switcher_private: true,
            ..base(&fonts)
        },
    ));

    for (name, state) in scenes {
        let (pw, ph) = (state.width as u32, state.height as u32);
        let page = if state.dark { 0x202124 } else { 0xffffff };
        let mut pixels = vec![page; (pw * ph) as usize];
        mobile::paint(&mut pixels, pw, ph, &state);
        let path = format!("{out}/{name}.png");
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

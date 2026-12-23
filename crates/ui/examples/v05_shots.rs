//! Paint the v0.5 chrome headlessly and write PNGs for review.
//!
//! `cargo run -p mithu-ui --example v05_shots -- <out-dir>`

use mithu_ui::browser_ui::{Action, Page, Profile, Record, Tab, Ui};

fn rec(id: u64, name: &str, detail: &str) -> Record {
    Record {
        id,
        name: name.into(),
        detail: detail.into(),
    }
}

fn demo(dark: bool) -> Ui {
    let mut ui = Ui::default();
    ui.dark = dark;
    ui.bookmarks_bar = true;
    ui.sync_tabs(
        vec![
            Tab {
                id: 1,
                page: Page {
                    title: "New Tab".into(),
                    ..Default::default()
                },
            },
            Tab {
                id: 2,
                page: Page {
                    title: "GitHub - foisalislambd/mithu".into(),
                    url: "https://github.com/foisalislambd/mithu".into(),
                    can_back: true,
                    bookmarked: true,
                    zoom_percent: 100,
                    ..Default::default()
                },
            },
            Tab {
                id: 3,
                page: Page {
                    title: "Wikipedia".into(),
                    url: "https://en.wikipedia.org/wiki/Main_Page".into(),
                    loading: true,
                    can_back: true,
                    can_forward: true,
                    zoom_percent: 100,
                    ..Default::default()
                },
            },
        ],
        1,
    );
    ui.set_profile(Profile {
        bookmarks: vec![
            rec(1, "GitHub", "https://github.com"),
            rec(2, "Wikipedia", "https://wikipedia.org"),
        ],
        history: vec![
            rec(1, "GitHub - foisalislambd/mithu", "https://github.com/foisalislambd/mithu"),
            rec(2, "Wikipedia", "https://en.wikipedia.org/wiki/Main_Page"),
        ],
        downloads: vec![rec(1, "mithu-android.apk", "complete")],
        search_provider: "DuckDuckGo".into(),
        ..Default::default()
    });
    ui
}

fn shot(out: &str, name: &str, ui: &Ui, w: u32, h: u32, fonts: &mithu_text::FontBook) {
    let frame = ui.frame(w as f32, h as f32);
    let mut pixels = vec![0x00ff_ffffu32; (w * h) as usize];
    mithu_ui::v05::paint(&mut pixels, w, h, fonts, &frame, 1.0);
    let mut rgba = Vec::with_capacity(pixels.len() * 4);
    for px in pixels {
        rgba.extend_from_slice(&[
            (px >> 16) as u8,
            (px >> 8) as u8,
            px as u8,
            255,
        ]);
    }
    let path = format!("{out}/{name}.png");
    let file = std::fs::File::create(&path).expect("create png");
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), w, h);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .expect("png header")
        .write_image_data(&rgba)
        .expect("png data");
    println!("{path}");
}

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "shots".into());
    std::fs::create_dir_all(&out).expect("out dir");
    let fonts = mithu_text::FontBook::load();

    shot(&out, "v05-desktop", &demo(false), 1280, 800, &fonts);
    shot(&out, "v05-desktop-dark", &demo(true), 1280, 800, &fonts);
    shot(&out, "v05-mobile", &demo(false), 390, 844, &fonts);
    shot(&out, "v05-mobile-dark", &demo(true), 390, 844, &fonts);

    let mut menu = demo(false);
    menu.dispatch(Action::Menu);
    shot(&out, "v05-menu", &menu, 1280, 800, &fonts);

    let mut settings = demo(false);
    settings.dispatch(Action::Settings);
    shot(&out, "v05-settings", &settings, 1280, 800, &fonts);

    let mut history = demo(false);
    history.dispatch(Action::History);
    shot(&out, "v05-history", &history, 1280, 800, &fonts);

    let mut mobile_menu = demo(false);
    mobile_menu.dispatch(Action::Menu);
    shot(&out, "v05-mobile-menu", &mobile_menu, 390, 844, &fonts);
}

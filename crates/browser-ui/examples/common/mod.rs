//! Linux reference backend. All FFI stays out of browser-ui.
use browser_ui::*;
use std::ffi::{c_void, CString};
pub type Ptr = *mut c_void;
#[link(name = "libcairo.so.2", kind = "dylib", modifiers = "+verbatim")]
extern "C" {
    pub fn cairo_image_surface_create(fmt: i32, w: i32, h: i32) -> Ptr;
    pub fn cairo_surface_write_to_png(s: Ptr, file: *const i8) -> i32;
    pub fn cairo_create(s: Ptr) -> Ptr;
    pub fn cairo_destroy(c: Ptr);
    pub fn cairo_surface_destroy(s: Ptr);
    fn cairo_save(c: Ptr);
    fn cairo_restore(c: Ptr);
    fn cairo_fill(c: Ptr);
    fn cairo_new_path(c: Ptr);
    fn cairo_close_path(c: Ptr);
    fn cairo_stroke(c: Ptr);
    fn cairo_clip(c: Ptr);
    fn cairo_translate(c: Ptr, x: f64, y: f64);
    fn cairo_set_line_width(c: Ptr, w: f64);
    fn cairo_set_line_cap(c: Ptr, v: i32);
    fn cairo_set_line_join(c: Ptr, v: i32);
    fn cairo_set_source_rgb(c: Ptr, r: f64, g: f64, b: f64);
    fn cairo_arc(c: Ptr, x: f64, y: f64, r: f64, a: f64, b: f64);
    fn cairo_move_to(c: Ptr, x: f64, y: f64);
    fn cairo_line_to(c: Ptr, x: f64, y: f64);
    fn cairo_rectangle(c: Ptr, x: f64, y: f64, w: f64, h: f64);
    fn cairo_pattern_create_linear(x: f64, y: f64, u: f64, v: f64) -> Ptr;
    fn cairo_pattern_add_color_stop_rgb(p: Ptr, n: f64, r: f64, g: f64, b: f64);
    fn cairo_set_source(c: Ptr, p: Ptr);
    fn cairo_pattern_destroy(p: Ptr);
}
#[link(
    name = "libpangocairo-1.0.so.0",
    kind = "dylib",
    modifiers = "+verbatim"
)]
extern "C" {
    fn pango_cairo_create_layout(c: Ptr) -> Ptr;
    fn pango_cairo_show_layout(c: Ptr, p: Ptr);
}
#[link(name = "libpango-1.0.so.0", kind = "dylib", modifiers = "+verbatim")]
extern "C" {
    fn pango_font_description_from_string(s: *const i8) -> Ptr;
    fn pango_font_description_free(d: Ptr);
    fn pango_layout_set_font_description(p: Ptr, d: Ptr);
    fn pango_layout_set_text(p: Ptr, s: *const i8, n: i32);
    fn pango_layout_set_width(p: Ptr, n: i32);
    fn pango_layout_set_alignment(p: Ptr, n: i32);
    fn pango_layout_set_ellipsize(p: Ptr, n: i32);
    fn pango_layout_set_single_paragraph_mode(p: Ptr, n: i32);
    fn pango_layout_get_pixel_size(p: Ptr, w: *mut i32, h: *mut i32);
}
#[link(name = "libgobject-2.0.so.0", kind = "dylib", modifiers = "+verbatim")]
extern "C" {
    fn g_object_unref(p: Ptr);
}
fn rgb(c: u32) -> (f64, f64, f64) {
    (
        (c >> 16) as f64 / 255.,
        ((c >> 8) & 255) as f64 / 255.,
        (c & 255) as f64 / 255.,
    )
}
unsafe fn color(c: Ptr, v: u32) {
    let (r, g, b) = rgb(v);
    cairo_set_source_rgb(c, r, g, b)
}
unsafe fn rect(c: Ptr, r: Rect) {
    cairo_rectangle(c, r.0.into(), r.1.into(), r.2.into(), r.3.into())
}
unsafe fn text(c: Ptr, r: Rect, s: &str, size: f32, bold: bool, center: bool) {
    let p = pango_cairo_create_layout(c);
    let name = CString::new(format!(
        "Liberation Sans {} {}px",
        if bold { "Bold" } else { "Regular" },
        size
    ))
    .unwrap();
    let font = pango_font_description_from_string(name.as_ptr());
    pango_layout_set_font_description(p, font);
    pango_font_description_free(font);
    let label = CString::new(s.replace('\0', "")).unwrap();
    pango_layout_set_text(p, label.as_ptr(), -1);
    pango_layout_set_width(p, (r.2 * 1024.) as i32);
    pango_layout_set_single_paragraph_mode(p, 1);
    pango_layout_set_ellipsize(p, if s.ends_with('│') { 1 } else { 3 });
    pango_layout_set_alignment(p, if center { 1 } else { 0 });
    let (mut w, mut h) = (0, 0);
    pango_layout_get_pixel_size(p, &mut w, &mut h);
    cairo_move_to(c, r.0.into(), (r.1 + (r.3 - h as f32) / 2.).into());
    pango_cairo_show_layout(c, p);
    g_object_unref(p);
}
unsafe fn scene(c: Ptr, r: Rect, dark: bool) {
    cairo_save(c);
    rect(c, r);
    cairo_clip(c);
    cairo_translate(c, r.0.into(), r.1.into());
    let (w, h) = (r.2 as f64, r.3 as f64);
    let p = cairo_pattern_create_linear(0., 0., 0., h);
    let sky = if dark {
        [0x102137, 0x21395a, 0x635581, 0xd79784]
    } else {
        [0xb4dedf, 0xdaf0e8, 0xfff0cf, 0xffcc9a]
    };
    for (n, k) in [0., 0.31, 0.55, 0.75].into_iter().zip(sky) {
        let (red, g, b) = rgb(k);
        cairo_pattern_add_color_stop_rgb(p, n, red, g, b)
    }
    cairo_set_source(c, p);
    cairo_rectangle(c, 0., 0., w, h);
    cairo_fill(c);
    cairo_pattern_destroy(p);
    color(c, 0xfffbdc);
    let small = w < 740.;
    cairo_arc(
        c,
        w * 0.82,
        h * if small { 0.23 } else { 0.44 },
        (w * 0.05).min(h * 0.117),
        0.,
        6.29,
    );
    cairo_fill(c);
    let colors = if dark {
        [
            0x937eaf, 0x746ba2, 0x534e87, 0x394275, 0x283964, 0x18284c, 0x0c1934,
        ]
    } else {
        [
            0xd0cbb0, 0xadc2ae, 0x83aea0, 0x58998b, 0x357f78, 0x185858, 0x0b343d,
        ]
    };
    landscape::ridges(w as i32, h, |i, pts| {
        color(c, colors[i]);
        cairo_move_to(c, 0., h);
        for &(x, y) in pts {
            cairo_line_to(c, x, y)
        }
        cairo_fill(c);
    });
    cairo_restore(c);
}
pub unsafe fn paint(c: Ptr, f: &Frame) {
    cairo_set_line_cap(c, 1);
    cairo_set_line_join(c, 1);
    for op in &f.ops {
        cairo_new_path(c);
        match op {
            Draw::Box(r, d, v) => {
                color(c, *v);
                if *d == 0. {
                    rect(c, *r)
                } else {
                    let (x, y, w, h, d) =
                        (r.0 as f64, r.1 as f64, r.2 as f64, r.3 as f64, *d as f64);
                    let q = std::f64::consts::FRAC_PI_2;
                    for (a, b, t) in [
                        (x + w - d, y + d, -1.),
                        (x + w - d, y + h - d, 0.),
                        (x + d, y + h - d, 1.),
                        (x + d, y + d, 2.),
                    ] {
                        cairo_arc(c, a, b, d, t * q, (t + 1.) * q)
                    }
                    cairo_close_path(c);
                }
                cairo_fill(c);
            }
            Draw::Text(r, s, size, v, b, center) => {
                cairo_save(c);
                rect(c, *r);
                cairo_clip(c);
                color(c, *v);
                text(c, *r, s, *size, *b, *center);
                cairo_restore(c);
            }
            Draw::Path(pts, v, l) => {
                color(c, *v);
                for (i, &(x, y)) in pts.iter().enumerate() {
                    if i == 0 {
                        cairo_move_to(c, x.into(), y.into())
                    } else {
                        cairo_line_to(c, x.into(), y.into())
                    }
                }
                if *l == 0. {
                    cairo_fill(c)
                } else {
                    cairo_set_line_width(c, (*l).into());
                    cairo_stroke(c)
                }
            }
            Draw::Landscape(r, d) => scene(c, *r, *d),
            // Reference backend: no PNG stream decode; the shipped
            // host painter draws the bundled icon.
            Draw::Image(_, _) => {}
            Draw::Surface(_, r) => {
                color(c, 0xf2f6fc);
                rect(c, *r);
                cairo_fill(c);
                color(c, 0x385686);
                text(
                    c,
                    *r,
                    if r.2 < 600. {
                        "Offline demo · no web engine"
                    } else {
                        "Offline demo · webpage renderer not connected"
                    },
                    if r.2 < 600. { 16. } else { 22. },
                    true,
                    true,
                );
            }
        }
    }
}
pub fn demo() -> Ui {
    let mut ui = Ui::default();
    ui.set_profile(sample_profile());
    for (name, url) in [
        ("Gmail", "https://mail.google.com"),
        ("GitHub", "https://github.com"),
    ] {
        ui.update(
            ui.active(),
            Page {
                title: name.into(),
                url: url.into(),
                bookmarked: true,
                ..Default::default()
            },
        );
        ui.dispatch(Action::New);
    }
    ui
}
/// In-memory sample data only. No external add-ons are installed.
fn sample_profile() -> Profile {
    let extensions = [
        (
            "Reading mode",
            "Simplify article layouts for focused reading.",
            true,
        ),
        (
            "Page translator",
            "Translate selected text on the current page.",
            true,
        ),
        ("Color picker", "Sample colors from a page.", false),
        ("Tab notes", "Keep short notes alongside your tabs.", true),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (n, d, b))| Extension {
        id: i as u64,
        name: n.into(),
        description: d.into(),
        enabled: b,
        pinned: false,
        version: "1.0.0".into(),
        permissions: vec![
            "Read the active tab on click".into(),
            "Store preferences locally".into(),
        ],
    })
    .collect();
    let entries: Vec<_> = [
        ("Gmail", "https://mail.google.com"),
        ("GitHub", "https://github.com"),
        ("Drive", "https://drive.google.com"),
        ("YouTube", "https://youtube.com"),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (n, d))| Record {
        id: i as u64,
        name: n.into(),
        detail: d.into(),
    })
    .collect();
    Profile {
        extensions,
        bookmarks: entries.clone(),
        history: entries,
        downloads: vec![Record {
            id: 1,
            name: "Mithu guide.pdf".into(),
            detail: "Example download  ·  240 KB".into(),
        }],
        search_provider: "Google".into(),
        hardware_acceleration: true,
        language: "English".into(),
        font_size: 16,
        ..Profile::default()
    }
}
#[allow(dead_code)]
pub fn respond(ui: &mut Ui, req: Request) {
    use Request::*;
    let mut p = ui.profile().clone();
    match req {
        Enable(id, b) => {
            if let Some(e) = p.extensions.iter_mut().find(|e| e.id == id) {
                e.enabled = b
            }
        }
        Pin(id, b) => {
            if let Some(e) = p.extensions.iter_mut().find(|e| e.id == id) {
                e.pinned = b
            }
        }
        Uninstall(id) => p.extensions.retain(|e| e.id != id),
        BlockThirdParty(b) => p.block_third_party = b,
        AskDownload(b) => p.ask_download = b,
        SetProvider(s) => p.search_provider = s.into(),
        SetLanguage(s) => p.language = s.into(),
        SetFontSize(n) => p.font_size = n,
        HardwareAcceleration(on) => p.hardware_acceleration = on,
        RestoreSession(on) => p.restore_session = on,
        MakeDefault => p.default_browser = true,
        Zoom(id, _) | SetMuted(id, _) => {
            if let Some(t) = ui.tabs().iter().find(|t| t.id == id) {
                let mut page = t.page.clone();
                if let SetMuted(_, muted) = req {
                    page.muted = muted;
                }
                if let Zoom(_, step) = req {
                    let value = if page.zoom_percent == 0 {
                        100
                    } else {
                        page.zoom_percent
                    };
                    page.zoom_percent = if step == 0 {
                        100
                    } else {
                        (i32::from(value) + i32::from(step) * 10).clamp(25, 500) as u16
                    };
                }
                ui.update(id, page);
            }
            return;
        }
        ClearHistory => p.history.clear(),
        RemoveBookmark(id) => p.bookmarks.retain(|r| r.id != id),
        Forget(id) => p.history.retain(|r| r.id != id),
        _ => return,
    }
    ui.set_profile(p)
}

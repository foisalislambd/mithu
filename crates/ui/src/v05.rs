//! Paints the v0.5 browser chrome (`browser-ui`) into the softbuffer
//! pixel buffer shared by both desktop editions. The v0.5 crate owns
//! layout, hit testing and screens; this module only rasterizes its
//! `Draw` operations with the bundled fonts (Bangla shaping included).

use browser_ui::{Draw, Frame, Rect};
use mithu_text::FontBook;
use resvg::tiny_skia::{PathBuilder, Stroke};

use crate::chrome;

fn fill_mask(pixels: &mut [u32], w: u32, h: u32, path: &resvg::tiny_skia::Path, color: u32) {
    chrome::fill_path(pixels, w, h, path, color, 255);
}

fn stroke_path(pixels: &mut [u32], w: u32, h: u32, pts: &[(f32, f32)], color: u32, width: f32, scale: f32) {
    if pts.len() < 2 {
        return;
    }
    let mut b = PathBuilder::new();
    b.move_to(pts[0].0 * scale, pts[0].1 * scale);
    for &(x, y) in &pts[1..] {
        b.line_to(x * scale, y * scale);
    }
    let Some(path) = b.finish() else { return };
    let stroke = Stroke {
        width: (width * scale).max(1.0),
        line_cap: resvg::tiny_skia::LineCap::Round,
        line_join: resvg::tiny_skia::LineJoin::Round,
        ..Default::default()
    };
    let Some(outlined) = path.stroke(&stroke, 1.0) else { return };
    fill_mask(pixels, w, h, &outlined, color);
}

fn fill_poly(pixels: &mut [u32], w: u32, h: u32, pts: &[(f32, f32)], color: u32, scale: f32, ox: f32, oy: f32) {
    if pts.len() < 3 {
        return;
    }
    let mut b = PathBuilder::new();
    b.move_to(ox + pts[0].0 * scale, oy + pts[0].1 * scale);
    for &(x, y) in &pts[1..] {
        b.line_to(ox + x * scale, oy + y * scale);
    }
    b.close();
    if let Some(path) = b.finish() {
        fill_mask(pixels, w, h, &path, color);
    }
}

fn mix(a: u32, b: u32, t: f32) -> u32 {
    let ch = |s: u32| {
        let (x, y) = (((a >> s) & 255) as f32, ((b >> s) & 255) as f32);
        ((x + (y - x) * t).round() as u32) << s
    };
    ch(16) | ch(8) | ch(0)
}

fn landscape(pixels: &mut [u32], w: u32, h: u32, r: Rect, dark: bool, scale: f32) {
    let (x0, y0) = ((r.0 * scale).round() as i32, (r.1 * scale).round() as i32);
    let (rw, rh) = ((r.2 * scale).round() as i32, (r.3 * scale).round() as i32);
    let sky: [u32; 4] = if dark {
        [0x102137, 0x21395a, 0x635581, 0xd79784]
    } else {
        [0xb4dedf, 0xdaf0e8, 0xfff0cf, 0xffcc9a]
    };
    let stops = [0.0f32, 0.31, 0.55, 0.75];
    for row in 0..rh {
        let t = row as f32 / rh.max(1) as f32;
        let mut color = sky[3];
        for i in 0..3 {
            if t <= stops[i + 1] {
                let f = ((t - stops[i]) / (stops[i + 1] - stops[i])).clamp(0.0, 1.0);
                color = mix(sky[i], sky[i + 1], f);
                break;
            }
        }
        for col in 0..rw {
            let (x, y) = (x0 + col, y0 + row);
            if x >= 0 && y >= 0 && (x as u32) < w && (y as u32) < h {
                pixels[(y as u32 * w + x as u32) as usize] = color;
            }
        }
    }
    // Sun / moon disc, same place as the reference painter.
    let small = r.2 < 740.0;
    let (cx, cy) = (
        (r.0 + r.2 * 0.82) * scale,
        (r.1 + r.3 * if small { 0.23 } else { 0.44 }) * scale,
    );
    let rad = (r.2 * 0.05).min(r.3 * 0.117) * scale;
    let mut b = PathBuilder::new();
    b.push_circle(cx, cy, rad);
    if let Some(p) = b.finish() {
        fill_mask(pixels, w, h, &p, 0xfffbdc);
    }
    let colors: [u32; 7] = if dark {
        [0x937eaf, 0x746ba2, 0x534e87, 0x394275, 0x283964, 0x18284c, 0x0c1934]
    } else {
        [0xd0cbb0, 0xadc2ae, 0x83aea0, 0x58998b, 0x357f78, 0x185858, 0x0b343d]
    };
    browser_ui::landscape::ridges(r.2 as i32, r.3 as f64, |i, pts| {
        let pts: Vec<(f32, f32)> = pts.iter().map(|&(x, y)| (x as f32, y as f32)).collect();
        fill_poly(pixels, w, h, &pts, colors[i], scale, r.0 * scale, r.1 * scale);
    });
}

/// Rasterize one v0.5 frame. Coordinates in the frame are logical
/// pixels; `scale` is the window scale factor. `Draw::Surface` is the
/// web page area: the host composites the webview there, so nothing is
/// painted for it (the caller hides the webview on internal screens,
/// where the frame has no surface).
pub fn paint(pixels: &mut [u32], width: u32, height: u32, fonts: &FontBook, frame: &Frame, scale: f32) {
    let s = if scale > 0.0 { scale } else { 1.0 };
    for op in &frame.ops {
        match op {
            Draw::Box(r, radius, color) => {
                chrome::fill_round(
                    pixels,
                    width,
                    height,
                    r.0 * s,
                    r.1 * s,
                    r.2 * s,
                    r.3 * s,
                    radius * s,
                    *color,
                );
            }
            Draw::Text(r, text, size, color, bold, center) => {
                if text.is_empty() || r.2 <= 0.0 {
                    continue;
                }
                let px_size = size * s;
                // Ellipsize to the rect like the reference painter.
                let mut shown = text.clone();
                if chrome::text_width_weight(fonts, &shown, px_size, *bold) > r.2 * s * 1.18 {
                    while !shown.is_empty()
                        && chrome::text_width_weight(fonts, &format!("{shown}…"), px_size, *bold)
                            > r.2 * s * 1.18
                    {
                        shown.pop();
                    }
                    shown.push('…');
                }
                let tw = chrome::text_width_weight(fonts, &shown, px_size, *bold);
                let x = if *center {
                    r.0 * s + (r.2 * s - tw) / 2.0
                } else {
                    r.0 * s
                };
                let baseline = (r.1 + r.3 / 2.0) * s + px_size * 0.36;
                chrome::draw_text_weight(
                    pixels,
                    width,
                    height,
                    fonts,
                    x,
                    baseline,
                    px_size,
                    *color,
                    &shown,
                    *bold,
                    (r.0 + r.2 * 1.18) * s,
                );
            }
            Draw::Path(pts, color, width_px) => {
                if *width_px == 0.0 {
                    fill_poly(pixels, width, height, pts, *color, s, 0.0, 0.0);
                } else {
                    stroke_path(pixels, width, height, pts, *color, *width_px, s);
                }
            }
            Draw::Landscape(r, dark) => landscape(pixels, width, height, *r, *dark, s),
            Draw::Image(r, png) => {
                // Downloaded original shortcut icon, bundled as PNG.
                // Decode once per icon and cache by byte-slice address.
                use std::collections::HashMap;
                use std::sync::{Mutex, OnceLock};
                static CACHE: OnceLock<Mutex<HashMap<usize, crate::brand::Raster>>> =
                    OnceLock::new();
                let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
                let mut guard = cache.lock().unwrap_or_else(|e| e.into_inner());
                let raster = guard
                    .entry(png.as_ptr() as usize)
                    .or_insert_with(|| crate::brand::raster(png));
                crate::brand::blit(
                    pixels,
                    width,
                    height,
                    r.0 * s,
                    r.1 * s,
                    r.2 * s,
                    r.3 * s,
                    raster,
                );
            }
            Draw::Surface(_, _) => {}
        }
    }
}

/// Real profile snapshot for the v0.5 screens, from stored prefs:
/// history, bookmarks and downloads are the user's own records.
pub fn profile_from_prefs(prefs: &crate::pages::Prefs) -> browser_ui::Profile {
    let rec = |id: usize, name: &str, detail: &str| browser_ui::Record {
        id: id as u64 + 1,
        name: name.to_string(),
        detail: detail.to_string(),
    };
    browser_ui::Profile {
        extensions: Vec::new(),
        bookmarks: prefs
            .bookmarks
            .iter()
            .enumerate()
            .map(|(i, b)| rec(i, &b.title, &b.url))
            .collect(),
        history: prefs
            .history
            .iter()
            .rev()
            .enumerate()
            .map(|(i, v)| rec(i, &v.title, &v.url))
            .collect(),
        downloads: prefs
            .downloads
            .iter()
            .rev()
            .enumerate()
            .map(|(i, d)| rec(i, d.path.rsplit('/').next().unwrap_or(&d.path), &d.state))
            .collect(),
        block_third_party: false,
        ask_download: prefs.ask_where,
        search_provider: if prefs.search.is_empty() {
            "DuckDuckGo".into()
        } else {
            prefs.search.clone()
        },
        restore_session: prefs.startup == "restore",
        default_browser: prefs.prompt_default,
        language: prefs.languages.clone(),
        font_size: prefs.font_px.min(255) as u8,
        hardware_acceleration: prefs.hardware,
    }
}

/// Caption buttons (minimize / maximize / close) for the undecorated
/// desktop window: the v0.5 chrome has none, the host paints them in
/// the tab strip's top-right corner.
pub fn paint_caption(pixels: &mut [u32], width: u32, height: u32, dark: bool, scale: f32) {
    let s = if scale > 0.0 { scale } else { 1.0 };
    let ink = if dark { 0xe8eaed } else { 0x202124 };
    let w = width as f32 / s;
    for (i, kind) in ["min", "max", "close"].iter().enumerate() {
        let cx = w - 138.0 + i as f32 * 46.0 + 23.0;
        let cy = 23.0;
        let pts: Vec<(f32, f32)> = match *kind {
            "min" => vec![(cx - 6.0, cy), (cx + 6.0, cy)],
            "max" => vec![
                (cx - 5.0, cy - 5.0),
                (cx + 5.0, cy - 5.0),
                (cx + 5.0, cy + 5.0),
                (cx - 5.0, cy + 5.0),
                (cx - 5.0, cy - 5.0),
            ],
            _ => vec![(cx - 5.0, cy - 5.0), (cx + 5.0, cy + 5.0)],
        };
        stroke_path(pixels, width, height, &pts, ink, 1.4, s);
        if *kind == "close" {
            stroke_path(
                pixels,
                width,
                height,
                &[(cx + 5.0, cy - 5.0), (cx - 5.0, cy + 5.0)],
                ink,
                1.4,
                s,
            );
        }
    }
}

/// Which caption button a logical point hits, if any.
pub fn caption_hit(x: f32, y: f32, logical_width: f32) -> Option<&'static str> {
    if y >= 46.0 || x < logical_width - 138.0 {
        return None;
    }
    let i = ((x - (logical_width - 138.0)) / 46.0) as usize;
    ["min", "max", "close"].get(i).copied()
}

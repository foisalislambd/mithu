use browser_ui::{
    Action::{self, *},
    Command, Draw, Frame, Page, Profile, Rect, Request, Screen, Ui,
};

fn hit(f: &Frame, action: Action) -> Rect {
    let r = f
        .hits
        .iter()
        .find(|(_, a)| *a == action)
        .unwrap_or_else(|| panic!("missing {action:?}"))
        .0;
    assert_eq!(f.hit(r.0 + r.2 / 2., r.1 + r.3 / 2.), Some(action));
    r
}
fn labels(f: &Frame) -> Vec<&str> {
    f.ops
        .iter()
        .filter_map(|op| {
            if let Draw::Text(_, s, ..) = op {
                Some(s.as_str())
            } else {
                None
            }
        })
        .collect()
}
fn page(url: &str) -> Ui {
    let mut ui = Ui::default();
    ui.update(
        1,
        Page {
            url: url.into(),
            can_back: true,
            can_forward: true,
            ..Page::default()
        },
    );
    ui
}
#[test]
fn menu_order_and_new_window_accelerator() {
    let mut u = Ui::default();
    u.dispatch(Menu);
    let f = u.frame(1250., 900.);
    let key = u.shortcut("Ctrl+N").unwrap();
    assert_eq!(key, Ask(Request::NewWindow));
    let y = hit(&f, key).1;
    assert!(hit(&f, New).1 < y && y < hit(&f, Ask(Request::NewPrivateWindow)).1);
    assert!(labels(&f).contains(&"Ctrl+N"));
    assert_eq!(u.dispatch(key), [Command::Request(Request::NewWindow)]);
    assert_eq!(u.tabs().len(), 1);
}
#[test]
fn zoom_controls_have_distinct_targets_and_use_host_value() {
    for (w, h) in [(1440., 900.), (390., 844.), (280., 800.)] {
        let mut u = Ui::default();
        u.dispatch(Menu);
        assert!(labels(&u.frame(w, h)).contains(&"100%"));
        u.update(
            1,
            Page {
                zoom_percent: 125,
                ..Page::default()
            },
        );
        let mut edge = 0.;
        for req in [
            Request::Zoom(1, -1),
            Request::Zoom(1, 0),
            Request::Zoom(1, 1),
            Request::Fullscreen(1),
        ] {
            let f = u.frame(w, h);
            assert!(labels(&f).contains(&"125%"));
            let r = hit(&f, Ask(req));
            assert!(r.0 >= edge && r.2 >= 44. && r.3 >= 44.);
            edge = r.0 + r.2;
            assert_eq!(u.dispatch(Ask(req)), [Command::Request(req)]);
        }
        assert_eq!(u.shortcut("F11"), Some(Ask(Request::Fullscreen(1))));
    }
}
#[test]
fn scheme_indicators_and_site_settings() {
    for w in [320., 1200.] {
        let f = Ui::default().frame(w, 800.);
        assert!(f.hits.iter().any(|(r, a)| *a == Address && r.1 < 100.));
        assert!(!f
            .hits
            .iter()
            .any(|(_, a)| *a == Ask(Request::SiteSettings(1))));
        for (url, warn) in [("https://example.org", false), ("HTTP://example.org", true)] {
            let mut u = page(url);
            let f = u.frame(w, 800.);
            let req = Request::SiteSettings(1);
            let r = hit(&f, Ask(req));
            assert_eq!(f.hit(r.0 + 38., r.1 + 20.), Some(Ask(req)));
            assert_eq!(
                f.ops
                    .iter()
                    .any(|op| matches!(op, Draw::Path(_, 0xa44308, _))),
                warn
            );
            if !warn {
                assert!(f.ops.iter().any(|op|matches!(op,Draw::Path(pts,_,_) if pts.len()==33&&r.contains(pts[0].0,pts[0].1))))
            }
            assert_eq!(u.dispatch(Ask(req)), [Command::Request(req)]);
        }
    }
}
#[test]
fn loading_spinner_moves_and_close_stays_put() {
    let mut ui = page("https://example.org");
    ui.dark = true;
    let idle = ui.frame(1280., 800.);
    let close = hit(&idle, Close(1));
    let badge = |f: &Frame| {
        f.ops
            .iter()
            .any(|op| matches!(op,Draw::Box(r,_,0xe9edf4) if r.1<46.))
    };
    assert!(badge(&idle));
    assert!(!ui.animation_tick(0));
    let mut p = ui.page().clone();
    p.loading = true;
    p.audible = true;
    ui.update(1, p.clone());
    let start = ui.frame(1280., 800.);
    assert!(!badge(&start));
    assert!(ui.animation_tick(225));
    let next = ui.frame(1280., 800.);
    let point = |f: &Frame| {
        f.ops
            .iter()
            .find_map(|op| match op {
                Draw::Path(pts, _, _) if pts.len() == 33 && pts[0].1 < 46. => Some(pts[0]),
                _ => None,
            })
            .unwrap()
    };
    assert_ne!(point(&start), point(&next));
    assert_eq!(hit(&next, Close(1)), close);
    let mute = Request::SetMuted(1, true);
    let sound = hit(&next, Ask(mute));
    assert!(sound.0 + sound.2 <= close.0);
    assert_eq!(ui.dispatch(Ask(mute)), [Command::Request(mute)]);
    p.loading = false;
    p.audible = false;
    p.muted = true;
    ui.update(1, p);
    let unmute = Ask(Request::SetMuted(1, false));
    hit(&ui.frame(1280., 800.), unmute);
    ui.dispatch(Tabs);
    hit(&ui.frame(390., 844.), unmute);
}
#[test]
fn mobile_bar_bounds_and_tap_routing() {
    for (w, h) in [(280., 160.), (320., 568.), (390., 844.), (739., 520.)] {
        let u = page("https://example.org");
        let f = u.frame(w, h);
        let surface = f.page.unwrap();
        assert_eq!(surface.1 + surface.3, h - 56.);
        for (i, a) in [Back, Forward, New, Tabs, Menu].into_iter().enumerate() {
            let x = w * (i as f32 + 0.5) / 5.;
            assert_eq!(f.hit(x, h - 28.), Some(a));
        }
        assert_eq!(f.hit(24., 30.), Some(Home));
        assert_eq!(f.hit(w - 24., 30.), Some(Menu));
        let start = Ui::default().frame(w, h);
        for (r, a) in start.hits {
            if r.1 < h - 56. {
                assert!(r.1 + r.3 <= h - 56., "{w} {a:?} {r:?}");
            }
        }
    }
    assert_eq!(
        page("https://example.org")
            .frame(740., 600.)
            .page
            .unwrap()
            .3,
        502.
    );
}
#[test]
fn settings_unique_searchable_and_host_controlled() {
    let mut u = Ui::default();
    u.dispatch(Settings);
    let f = u.frame(1440., 960.);
    let names = labels(&f);
    for name in [
        "Privacy and security",
        "Search engine",
        "Extensions",
        "Bookmarks",
        "History",
        "Downloads",
        "On startup",
        "Default browser",
        "Languages",
        "Accessibility",
        "System",
        "Hardware acceleration",
    ] {
        assert_eq!(names.iter().filter(|s| **s == name).count(), 1, "{name}");
    }
    u.dispatch(Filter);
    u.insert("acceleration");
    let f = u.frame(1440., 960.);
    assert!(!labels(&f).contains(&"Dark theme"));
    let req = Request::HardwareAcceleration(true);
    hit(&f, Ask(req));
    assert_eq!(u.dispatch(Ask(req)), [Command::Request(req)]);
    assert!(!u.profile().hardware_acceleration);
    u.set_profile(Profile {
        hardware_acceleration: true,
        ..Profile::default()
    });
    hit(
        &u.frame(1440., 960.),
        Ask(Request::HardwareAcceleration(false)),
    );
    for (s, r) in [
        (Screen::Startup, Request::RestoreSession(true)),
        (Screen::Accessibility, Request::SetFontSize(20)),
        (Screen::Languages, Request::SetLanguage("English")),
    ] {
        u.dispatch(Open(s));
        hit(&u.frame(1280., 900.), Ask(r));
        assert_eq!(u.dispatch(Ask(r)), [Command::Request(r)]);
    }
}
#[test]
fn dark_shortcuts_use_light_discs_without_a_logo_ring() {
    let mut u = Ui::default();
    u.dark = true;
    let f = u.frame(1440., 900.);
    for i in 0..8 {
        let r = hit(&f, Shortcut(i));
        assert!(f.ops.iter().any(
            |op| matches!(op,Draw::Box(b,radius,0xe9edf4) if r.contains(b.0,b.1)&&*radius==25.)
        ));
    }
    assert!(!f
        .ops
        .iter()
        .any(|op| matches!(op, Draw::Box(_, _, 0xe7f3ef))));
}

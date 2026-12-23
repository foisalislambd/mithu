use browser_ui::*;
use Action::*;
fn current(u: &Ui, s: Screen) {
    assert_eq!(u.screen(), Some(s));
}
#[test]
fn filters_and_sections_survive_tab_switches() {
    let mut ui = Ui::default();
    ui.dispatch(Settings);
    ui.dispatch(Filter);
    ui.insert("theme");
    ui.dispatch(Submit);
    ui.dispatch(New);
    assert_eq!(ui.screen(), None);
    ui.dispatch(Extensions);
    ui.dispatch(Select(1));
    current(&ui, Screen::Settings);
    let f = ui.frame(1440., 900.);
    assert!(f.hits.iter().any(|(_, a)| *a == Theme));
    assert!(!f.hits.iter().any(|(_, a)| *a == Scenery));
    ui.dispatch(Select(2));
    current(&ui, Screen::Extensions);
    ui.dispatch(Close(1));
    current(&ui, Screen::Extensions);
}
#[test]
fn a_closed_overlay_does_not_leave_settings() {
    let mut u = Ui::default();
    u.dispatch(Settings);
    u.dispatch(Menu);
    u.dispatch(u.system_back());
    current(&u, Screen::Settings);
    u.dispatch(Address);
    u.insert("draft");
    u.dispatch(Dismiss);
    current(&u, Screen::Settings);
    u.dispatch(Address);
    u.replace("example.org");
    u.dispatch(Submit);
    assert_eq!(u.screen(), None);
    u.dispatch(New);
    u.dispatch(Select(1));
    assert_eq!(u.screen(), None);
}
#[test]
fn suggestions_do_not_steal_a_query() {
    let mut ui = Ui::default();
    ui.dispatch(Address);
    ui.insert("git");
    ui.dispatch(Pick(1));
    let f = ui.frame(390., 844.);
    assert!(f.hits.iter().any(|(_, a)| *a == SubmitTyped));
    assert_eq!(
        ui.dispatch(SubmitTyped),
        vec![Command::Navigate(1, "git".into())]
    );
}
#[test]
fn page_input_and_inactive_buttons() {
    let mut ui = Ui::default();
    let f = ui.frame(1100., 800.);
    assert!(!f
        .hits
        .iter()
        .any(|(_, a)| matches!(a, Back | Forward | Reload)));
    ui.update(
        1,
        Page {
            url: "https://example.org".into(),
            can_back: true,
            ..Default::default()
        },
    );
    ui.dispatch(Menu);
    let f = ui.frame(320., 568.);
    assert!(f.page.is_none());
    assert!(f.hits.iter().any(|(_, a)| *a == Back));
    assert_eq!(ui.dispatch(Back), vec![Command::Back(1)]);
    ui.dispatch(Address);
    assert!(ui.frame(1100., 800.).page.is_none());
}
#[test]
fn card_removal_requires_confirmation() {
    let mut ui = Ui::default();
    let mut data = Profile::default();
    data.extensions.push(Extension {
        id: 5,
        name: "Sample".into(),
        description: "Reader".into(),
        version: "1".into(),
        permissions: vec![],
        enabled: true,
        pinned: false,
    });
    ui.set_profile(data);
    ui.dispatch(Extensions);
    let f = ui.frame(1280., 800.);
    let (r, a) = *f
        .hits
        .iter()
        .find(|(_, a)| *a == Open(Screen::Remove(5)))
        .unwrap();
    assert_eq!(f.hit(r.0 + 10., r.1 + 10.), Some(a));
    assert_eq!(ui.dispatch(a), vec![]);
    ui.dispatch(Dismiss);
    current(&ui, Screen::Extensions);
}
#[test]
fn check_hit_rectangles_across_breakpoints() {
    for w in [280., 320., 360., 390., 739., 740., 809., 810., 960., 1440.] {
        for h in [
            160., 205., 240., 260., 320., 340., 369., 370., 400., 500., 568., 620., 768., 900.,
        ] {
            for a in [
                New,
                Menu,
                Address,
                Tabs,
                Settings,
                History,
                Extensions,
                Open(Screen::Search),
            ] {
                let mut u = Ui::default();
                u.dispatch(a);
                let f = u.frame(w, h);
                for (r, b) in f.hits {
                    assert!(
                        r.0 >= 0.
                            && r.1 >= 0.
                            && r.2 > 0.
                            && r.3 > 0.
                            && r.0 + r.2 <= w + 0.01
                            && r.1 + r.3 <= h + 0.01,
                        "{w} {h} {a:?} {b:?} {r:?}"
                    );
                }
            }
        }
    }
}

use browser_ui::*;
fn extension() -> Extension {
    Extension {
        id: 77,
        name: "Translate".into(),
        description: "Sample".into(),
        version: "1".into(),
        permissions: vec!["Current page".into()],
        enabled: false,
        pinned: false,
    }
}
fn click(ui: &mut Ui, action: Action, w: f32, h: f32) -> Vec<Command> {
    let f = ui.frame(w, h);
    let r = f
        .hits
        .iter()
        .find(|(_, a)| *a == action)
        .unwrap_or_else(|| panic!("missing {action:?}"))
        .0;
    let found = f.hit(r.0 + r.2 / 2., r.1 + r.3 / 2.).unwrap();
    assert_eq!(found, action);
    ui.dispatch(found)
}
#[test]
fn extensions_require_host_ack() {
    for (w, h) in [(390., 844.), (1280., 800.)] {
        let mut ui = Ui::default();
        let mut data = Profile::default();
        data.extensions.push(extension());
        ui.set_profile(data.clone());
        ui.dispatch(Action::Extensions);
        let a = Request::Enable(77, true);
        assert_eq!(
            click(&mut ui, Action::Ask(a), w, h),
            vec![Command::Request(a)]
        );
        assert!(!ui.profile().extensions[0].enabled);
        data.extensions[0].enabled = true;
        ui.set_profile(data);
        click(&mut ui, Action::Open(Screen::Details(77)), w, h);
        assert!(click(&mut ui, Action::Open(Screen::Remove(77)), w, h).is_empty());
        assert!(click(&mut ui, Action::Dismiss, w, h).is_empty());
        assert_eq!(ui.screen(), Some(Screen::Details(77)));
        click(&mut ui, Action::Open(Screen::Remove(77)), w, h);
        let req = Request::Uninstall(77);
        assert_eq!(
            click(&mut ui, Action::Ask(req), w, h),
            vec![Command::Request(req)]
        );
        assert_eq!(ui.profile().extensions.len(), 1);
        ui.set_profile(Profile::default());
        assert_eq!(ui.screen(), Some(Screen::Extensions));
    }
}
#[test]
fn reopen_uses_fresh_id() {
    let mut u = Ui::default();
    u.update(
        1,
        Page {
            url: "https://example.org".into(),
            ..Default::default()
        },
    );
    for k in ["Ctrl+T", "Ctrl+Shift+Tab", "Ctrl+W"] {
        u.dispatch(u.shortcut(k).unwrap());
    }
    assert_eq!(u.active(), 2);
    assert_eq!(
        u.dispatch(u.shortcut("Ctrl+Shift+T").unwrap()).last(),
        Some(&Command::Navigate(3, "https://example.org".into()))
    );
    assert!(!u.update(1, Page::default()));
}
#[test]
fn suggestions_and_escape() {
    let mut u = Ui::default();
    u.dispatch(Action::Address);
    u.insert("git");
    u.dispatch(Action::Pick(1));
    assert_eq!(
        u.dispatch(Action::Submit),
        vec![Command::Navigate(1, "https://github.com".into())]
    );
    u.dispatch(Action::Address);
    u.insert("বাংলা");
    u.dispatch(Action::Dismiss);
    assert!(u.editing().is_none());
}
#[test]
fn mobile_grid_and_menu() {
    let mut u = Ui::default();
    u.dispatch(Action::New);
    click(&mut u, Action::Tabs, 390., 844.);
    click(&mut u, Action::Select(1), 390., 844.);
    assert_eq!(u.active(), 1);
    click(&mut u, Action::Menu, 390., 844.);
    click(&mut u, Action::Settings, 390., 844.);
    click(&mut u, Action::Theme, 390., 844.);
    assert!(u.dark);
    click(&mut u, Action::Open(Screen::Privacy), 390., 844.);
    click(&mut u, Action::Open(Screen::Clear), 390., 844.);
    assert!(click(&mut u, Action::Dismiss, 390., 844.).is_empty());
    assert_eq!(u.screen(), Some(Screen::Privacy));
}
#[test]
fn screen_bounds() {
    for (w, h) in [
        (280., 160.),
        (320., 480.),
        (390., 844.),
        (740., 420.),
        (1024., 768.),
        (1440., 900.),
    ] {
        for a in [
            Action::Dismiss,
            Action::Settings,
            Action::Menu,
            Action::Tabs,
            Action::Extensions,
            Action::Address,
            Action::Open(Screen::Privacy),
        ] {
            let mut u = Ui::default();
            u.dispatch(a);
            for (r, target) in u.frame(w, h).hits {
                assert!(
                    r.0 >= 0. && r.1 >= 0. && r.0 + r.2 <= w + 0.01 && r.1 + r.3 <= h + 0.01,
                    "{w} {h} {target:?} {r:?}"
                );
            }
        }
    }
}

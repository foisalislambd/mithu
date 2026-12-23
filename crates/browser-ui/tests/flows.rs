use browser_ui::*;
use Action::*;
#[test]
fn late_events_and_last_close() {
    let mut ui = Ui::default();
    assert_eq!(
        ui.dispatch(Close(1)),
        vec![Command::Create(2), Command::Activate(2), Command::Close(1)]
    );
    assert!(!ui.update(1, Page::default()));
    assert!(ui.dispatch(Select(1)).is_empty());
    assert_eq!(ui.active(), 2);
}
#[test]
fn text_and_background() {
    let mut ui = Ui::default();
    ui.dispatch(New);
    ui.dispatch(Address);
    ui.insert("বাংলা 🌏");
    ui.backspace();
    ui.update(
        1,
        Page {
            title: "other".into(),
            ..Default::default()
        },
    );
    assert_eq!(
        ui.dispatch(Submit),
        vec![Command::Navigate(2, "বাংলা".into())]
    );
    assert!(ui.page().title.is_empty());
}
#[test]
fn page_and_toolbar() {
    let mut ui = Ui::default();
    ui.update(
        1,
        Page {
            url: "https://example.org".into(),
            loading: true,
            can_back: true,
            ..Page::default()
        },
    );
    for (w, h) in [(320., 568.), (390., 844.), (740., 450.), (1366., 768.)] {
        let f = ui.frame(w, h);
        let r = f.page.unwrap();
        assert!(r.contains(w / 2., h / 2.));
        assert_eq!(f.hit(w / 2., h / 2.), None);
        for (r, _) in f.hits {
            assert!(r.0 >= 0. && r.1 >= 0. && r.0 + r.2 <= w + 0.01 && r.1 + r.3 <= h + 0.01);
        }
    }
    assert_eq!(ui.dispatch(Reload), vec![Command::Stop(1)]);
    assert_eq!(ui.dispatch(Back), vec![Command::Back(1)]);
    assert!(ui.dispatch(Forward).is_empty());
}
#[test]
fn menu_blocks_surface() {
    let mut ui = Ui::default();
    ui.dispatch(Menu);
    let f = ui.frame(390., 844.);
    assert_eq!(f.hit(2., 2.), Some(Dismiss));
    assert!(f.hits.iter().any(|p| p.1 == Settings));
}
#[test]
fn tabs_fit_and_switch() {
    let mut ui = Ui::default();
    for _ in 0..30 {
        ui.dispatch(New);
    }
    for (w, h) in [(280., 360.), (800., 460.), (1440., 900.)] {
        let f = ui.frame(w, h);
        assert!(f.hits.iter().any(|p| p.1 == Tabs));
        ui.dispatch(Tabs);
        let list = ui.frame(w, h);
        let r = list.hits.iter().find(|p| p.1 == Select(1)).unwrap().0;
        assert_eq!(list.hit(r.0 + 10., r.1 + 10.), Some(Select(1)));
        ui.dispatch(Dismiss);
    }
}

#[derive(Default)]
struct Mock {
    cmd: Vec<Command>,
    input: bool,
    taps: Vec<(Id, f32, f32)>,
}
impl host::Host for Mock {
    fn command(&mut self, c: Command) {
        self.cmd.push(c)
    }
    fn present(&mut self, _: &[Draw]) {}
    fn page_tap(&mut self, id: Id, x: f32, y: f32) {
        self.taps.push((id, x, y))
    }
    fn text_input(&mut self, enabled: bool) {
        self.input = enabled
    }
}
#[test]
fn host_flow() {
    let mut w = host::Window::new(Mock::default(), 390., 844.);
    let search = w
        .ui()
        .frame(390., 844.)
        .hits
        .into_iter()
        .find(|(r, a)| *a == Address && r.2 > 180.)
        .unwrap()
        .0;
    w.tap(search.0 + search.2 / 2., search.1 + search.3 / 2.);
    assert!(w.host().input);
    w.replace_text("rust lang");
    w.action(Submit);
    assert_eq!(
        w.host().cmd.last(),
        Some(&Command::Navigate(1, "rust lang".into()))
    );
    assert!(!w.host().input);
    w.update(
        1,
        Page {
            url: "https://example.org".into(),
            ..Page::default()
        },
    );
    w.resize(1280., 800.);
    w.tap(30., 150.);
    w.action(Menu);
    w.tap(30., 150.);
    assert_eq!(w.host().taps, vec![(1, 30., 52.)]);
}

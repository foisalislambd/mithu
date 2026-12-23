use browser_ui::*;
use Action::*;
#[test]
fn extension_and_history_commands_are_guarded() {
    let mut ui = Ui::default();
    assert!(ui.dispatch(Ask(Request::ClearHistory)).is_empty());
    assert!(ui.dispatch(Ask(Request::Uninstall(2))).is_empty());
    ui.dispatch(Open(Screen::Clear));
    assert_eq!(
        ui.dispatch(Ask(Request::ClearHistory)),
        vec![Command::Request(Request::ClearHistory)]
    );
    assert!(ui.dispatch(Ask(Request::ClearHistory)).is_empty());
}
#[test]
fn edit_multibyte_text_in_middle() {
    let mut ui = Ui::default();
    ui.dispatch(Address);
    ui.insert("ঢাকা🌏");
    ui.move_cursor(-1);
    ui.insert(" শহর");
    ui.delete_forward();
    assert_eq!(ui.editing(), Some("ঢাকা শহর"));
    ui.move_cursor(-1);
    ui.backspace();
    assert!(ui.editing().unwrap().is_char_boundary(ui.cursor().unwrap()));
    ui.select_all();
    ui.insert("বাংলা\n");
    assert_eq!(ui.editing(), Some("বাংলা"));
}
#[test]
fn long_history_draws_one_page_and_preserves_matching_record_ids() {
    let mut ui = Ui::default();
    let mut p = Profile::default();
    p.history = (0..10000)
        .map(|id| Record {
            id,
            name: format!("Item {id}"),
            detail: format!("https://example.org/{id}"),
        })
        .collect();
    ui.set_profile(p);
    ui.dispatch(History);
    let f = ui.frame(390., 844.);
    assert!(f.hits.len() < 40);
    ui.dispatch(ui.shortcut("Ctrl+F").unwrap());
    ui.insert("ITEM 9999");
    let f = ui.frame(390., 844.);
    let visits: Vec<_> = f
        .hits
        .iter()
        .filter_map(|(_, a)| {
            if let Visit(id, _) = a {
                Some(*id)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(visits, [9999]);
    ui.dispatch(Submit);
    assert_eq!(
        ui.dispatch(Visit(9999, false)),
        vec![Command::Navigate(1, "https://example.org/9999".into())]
    );
}
#[test]
fn tab_order_and_focus_survive_reflow_safely() {
    let mut ui = Ui::default();
    ui.dispatch(New);
    assert!(ui.move_tab(2, 0));
    assert_eq!(ui.active(), 2);
    assert_eq!(ui.tabs()[0].id, 2);
    assert!(!ui.move_tab(2, 8));
    ui.dispatch(Menu);
    let mut focus = Focus::default();
    let f = ui.frame(1200., 900.);
    let mut found = false;
    for _ in 0..f.hits.len() {
        focus.advance(&f, false);
        found |= focus.target(&f) == Some(Settings)
    }
    assert!(found);
    ui.dispatch(Dismiss);
    assert!(!ui
        .frame(1200., 900.)
        .hits
        .iter()
        .any(|(r, a)| *a == Settings && r.2 > 200.));
}
#[test]
fn settings_back_tracks_the_actual_path() {
    let mut ui = Ui::default();
    ui.dispatch(Settings);
    ui.dispatch(Extensions);
    ui.dispatch(Back);
    assert_eq!(ui.screen(), Some(Screen::Settings));
    ui.dispatch(Back);
    assert_eq!(ui.screen(), None);
}
#[test]
fn no_duplicate_results_or_hidden_page_hits() {
    let mut ui = Ui::default();
    for _ in 0..3 {
        ui.update(
            ui.active(),
            Page {
                title: "GitHub".into(),
                url: "https://github.com".into(),
                ..Page::default()
            },
        );
        ui.dispatch(New);
    }
    ui.dispatch(Address);
    ui.insert("git");
    assert_eq!(ui.suggestions().len(), 1);
    let f = ui.frame(390., 844.);
    assert!(!f.hits.iter().any(|(_, a)| matches!(a, Shortcut(_))));
    ui.dispatch(Back);
    assert!(ui.editing().is_none());
}
#[test]
fn settings_and_menu_icons_keep_their_hit_targets() {
    for (w, h) in [(320., 640.), (390., 844.), (1280., 860.)] {
        for dark in [true, false] {
            let mut ui = Ui::default();
            ui.dark = dark;
            for a in [
                Settings,
                Menu,
                Open(Screen::Privacy),
                Downloads,
                History,
                Bookmarks,
            ] {
                ui.dispatch(a);
                let f = ui.frame(w, h);
                for (r, a) in &f.hits {
                    if *a == Dismiss && r.3 > 60. {
                        continue;
                    }
                    assert!(
                        r.0 >= 0. && r.1 >= 0. && r.0 + r.2 <= w + 0.01 && r.1 + r.3 <= h + 0.01,
                        "{r:?}"
                    );
                    assert_eq!(f.hit(r.0 + r.2 / 2., r.1 + r.3 / 2.), Some(*a));
                }
            }
        }
    }
}

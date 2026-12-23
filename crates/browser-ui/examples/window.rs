//! Optional interactive Linux host. No network access or page engine.
#[allow(dead_code)]
mod common;
use browser_ui::*;
use common::*;
use std::ptr::null_mut;
#[link(name = "libgtk-3.so.0", kind = "dylib", modifiers = "+verbatim")]
extern "C" {
    fn gtk_init_check(argc: Ptr, argv: Ptr) -> i32;
    fn gtk_main();
    fn gtk_main_quit();
    fn gtk_window_new(t: i32) -> Ptr;
    fn gtk_window_set_default_size(w: Ptr, x: i32, y: i32);
    fn gtk_window_set_title(w: Ptr, s: *const i8);
    fn gtk_widget_add_events(w: Ptr, mask: i32);
    fn gtk_widget_queue_draw(w: Ptr);
    fn gtk_widget_get_allocated_width(w: Ptr) -> i32;
    fn gtk_widget_get_allocated_height(w: Ptr) -> i32;
    fn gtk_widget_show_all(w: Ptr);
}
#[link(name = "libgdk-3.so.0", kind = "dylib", modifiers = "+verbatim")]
extern "C" {
    fn gdk_event_get_scroll_direction(e: Ptr, d: *mut i32) -> i32;
    fn gdk_event_get_button(e: Ptr, b: *mut u32) -> i32;
    fn gdk_event_get_coords(e: Ptr, x: *mut f64, y: *mut f64) -> i32;
    fn gdk_event_get_keyval(e: Ptr, v: *mut u32) -> i32;
    fn gdk_event_get_state(e: Ptr, v: *mut u32) -> i32;
    fn gdk_keyval_to_unicode(v: u32) -> u32;
}
#[link(name = "libgobject-2.0.so.0", kind = "dylib", modifiers = "+verbatim")]
extern "C" {
    fn g_signal_connect_data(
        w: Ptr,
        name: *const i8,
        cb: Ptr,
        data: Ptr,
        destroy: Ptr,
        flags: i32,
    ) -> u64;
}
thread_local! {static FOCUS:std::cell::RefCell<Focus>=Default::default();static UI:std::cell::RefCell<Ui>=std::cell::RefCell::new(demo());}
unsafe fn frame(w: Ptr) -> Frame {
    UI.with(|cell| {
        cell.borrow().frame(
            gtk_widget_get_allocated_width(w) as f32,
            gtk_widget_get_allocated_height(w) as f32,
        )
    })
}
unsafe extern "C" fn draw(w: Ptr, c: Ptr, _: Ptr) -> i32 {
    let mut f = frame(w);
    FOCUS.with(|v| v.borrow().paint(&mut f, UI.with(|u| u.borrow().dark)));
    paint(c, &f);
    1
}
unsafe extern "C" fn quit(_: Ptr, _: Ptr) {
    gtk_main_quit()
}
#[derive(Default)]
struct Trail {
    back: Vec<Page>,
    forward: Vec<Page>,
}
thread_local! {static TRAILS:std::cell::RefCell<std::collections::HashMap<Id,Trail>>=Default::default();}
fn send(ui: &mut Ui, a: Action) {
    FOCUS.with(|v| v.borrow_mut().reset());
    for cmd in ui.dispatch(a) {
        match cmd {
            Command::Request(r) => respond(ui, r),
            Command::Close(id) => TRAILS.with(|trails| {
                trails.borrow_mut().remove(&id);
            }),
            Command::Navigate(id, ref input) => TRAILS.with(|trails| {
                let mut map = trails.borrow_mut();
                let t = map.entry(id).or_default();
                if ui.page().url != *input {
                    t.back.push(ui.page().clone());
                    t.forward.clear();
                }
                let mut p = ui.profile().clone();
                let bookmarked = p.bookmarks.iter().any(|r| r.detail == *input);
                if input != "about:blank" {
                    let uid = p.history.iter().map(|r| r.id).max().unwrap_or(0) + 1;
                    p.history.retain(|r| r.detail != *input);
                    p.history.insert(
                        0,
                        Record {
                            id: uid,
                            name: input.clone(),
                            detail: input.clone(),
                        },
                    );
                    p.history.truncate(200);
                    ui.set_profile(p);
                }
                ui.update(
                    id,
                    Page {
                        title: if input == "about:blank" {
                            "New tab".into()
                        } else {
                            input.clone()
                        },
                        url: input.clone(),
                        can_back: !t.back.is_empty(),
                        bookmarked,
                        ..Page::default()
                    },
                );
            }),
            Command::Back(id) | Command::Forward(id) => TRAILS.with(|trails| {
                let mut map = trails.borrow_mut();
                let t = map.entry(id).or_default();
                let (from, to) = if matches!(cmd, Command::Back(_)) {
                    (&mut t.back, &mut t.forward)
                } else {
                    (&mut t.forward, &mut t.back)
                };
                if let Some(mut page) = from.pop() {
                    to.push(ui.page().clone());
                    page.can_back = !t.back.is_empty();
                    page.can_forward = !t.forward.is_empty();
                    page.bookmarked = ui.profile().bookmarks.iter().any(|r| r.detail == page.url);
                    ui.update(id, page);
                }
            }),
            Command::Bookmark(id, b) => {
                let mut page = ui.page().clone();
                page.bookmarked = b;
                let mut p = ui.profile().clone();
                p.bookmarks.retain(|r| r.detail != page.url);
                if b {
                    p.bookmarks.push(Record {
                        id: p.bookmarks.iter().map(|r| r.id).max().unwrap_or(0) + 1,
                        name: page.title.clone(),
                        detail: page.url.clone(),
                    });
                }
                ui.set_profile(p);
                ui.update(id, page);
            }
            _ => {}
        }
    }
}
unsafe extern "C" fn scroll(w: Ptr, e: Ptr, _: Ptr) -> i32 {
    let mut d = 0;
    if gdk_event_get_scroll_direction(e, &mut d) != 0 && d <= 1 {
        let action = frame(w).hits.into_iter().find_map(|(_, a)| match (d, a) {
            (0, Action::Less(_) | Action::Previous) | (1, Action::More(_) | Action::Next) => {
                Some(a)
            }
            _ => None,
        });
        if let Some(a) = action {
            UI.with(|u| send(&mut u.borrow_mut(), a));
            gtk_widget_queue_draw(w);
            return 1;
        }
    }
    0
}
thread_local! {static DRAG:std::cell::Cell<Option<Id>>=const{std::cell::Cell::new(None)};}
unsafe extern "C" fn release(w: Ptr, e: Ptr, _: Ptr) -> i32 {
    if let Some(id) = DRAG.with(|d| d.take()) {
        let (mut x, mut y) = (0., 0.);
        gdk_event_get_coords(e, &mut x, &mut y);
        if y < 46. {
            let f = frame(w);
            if let Some((_, Action::Select(target))) = f
                .hits
                .iter()
                .find(|(r, a)| matches!(a, Action::Select(_)) && r.contains(x as f32, y as f32))
            {
                UI.with(|cell| {
                    let mut ui = cell.borrow_mut();
                    let pos = ui.tabs().iter().position(|t| t.id == *target);
                    if let Some(pos) = pos {
                        ui.move_tab(id, pos);
                    }
                });
                gtk_widget_queue_draw(w);
            }
        }
    }
    1
}
unsafe extern "C" fn click(w: Ptr, e: Ptr, _: Ptr) -> i32 {
    let (mut x, mut y) = (0., 0.);
    gdk_event_get_coords(e, &mut x, &mut y);
    let mut b = 0;
    gdk_event_get_button(e, &mut b);
    let f = frame(w);
    let hit = f.hit(x as f32, y as f32);
    let wide = gtk_widget_get_allocated_width(w) >= 740;
    UI.with(|cell| {
        let mut ui = cell.borrow_mut();
        match (b, hit) {
            (2, Some(Action::Select(id))) if wide && y < 46. => send(&mut ui, Action::Close(id)),
            (1, Some(a)) => {
                if wide && y <= 46. {
                    if let Action::Select(id) = a {
                        DRAG.with(|d| d.set(Some(id)));
                    }
                }
                send(&mut ui, a);
                if wide && a == Action::New {
                    send(&mut ui, Action::Address);
                }
            }
            (1, None) if ui.editing().is_some() => send(&mut ui, Action::Dismiss),
            _ => {}
        }
    });
    gtk_widget_queue_draw(w);
    1
}
unsafe extern "C" fn key(w: Ptr, e: Ptr, _: Ptr) -> i32 {
    let (mut v, mut state) = (0, 0);
    gdk_event_get_keyval(e, &mut v);
    gdk_event_get_state(e, &mut state);
    if (matches!(v, 0xff52 | 0xff54) && UI.with(|cell| cell.borrow().editing().is_none()))
        || (matches!(v, 0xff09 | 0xfe20) && state & 4 == 0)
    {
        let f = frame(w);
        FOCUS.with(|focus| {
            focus
                .borrow_mut()
                .advance(&f, state & 1 != 0 || v == 0xff52)
        });
        gtk_widget_queue_draw(w);
        return 1;
    }
    let focused = if matches!(v, 0xff0d | 0xff8d) {
        let f = frame(w);
        FOCUS.with(|v| v.borrow().target(&f))
    } else {
        None
    };
    UI.with(|cell| {
        let mut ui = cell.borrow_mut();
        let ctrl = state & 4 != 0;
        let shift = state & 1 != 0;
        let alt = state & 8 != 0;
        let letter = char::from_u32(gdk_keyval_to_unicode(v)).unwrap_or_default();
        if ctrl && shift && matches!(v, 0xff55 | 0xff56) {
            let i = ui.tabs().iter().position(|t| t.id == ui.active()).unwrap();
            let id = ui.active();
            if v == 0xff55 {
                ui.move_tab(id, i.saturating_sub(1));
            } else {
                ui.move_tab(id, i + 1);
            }
            return;
        }
        let combo = match v {
            0xff0d | 0xff8d => focused.or(Some(Action::Submit)),
            0xff1b => Some(Action::Dismiss),
            0xff52 if ui.editing().is_some() => Some(Action::Pick(-1)),
            0xff54 if ui.editing().is_some() => Some(Action::Pick(1)),
            0xff51 if alt => Some(Action::Back),
            0xff53 if alt => Some(Action::Forward),
            0xffc2 => Some(Action::Reload),
            0xffc8 => ui.shortcut("F11"),
            0xff09 | 0xfe20 if ctrl => Some(Action::Cycle(if shift { -1 } else { 1 })),
            _ if ctrl || alt => {
                let prefix = if alt {
                    "Alt+"
                } else if shift && letter != '+' {
                    "Ctrl+Shift+"
                } else {
                    "Ctrl+"
                };
                ui.shortcut(&format!("{}{}", prefix, letter.to_ascii_uppercase()))
            }
            _ => None,
        };
        if let Some(a) = combo {
            send(&mut ui, a);
            if a == Action::New {
                send(&mut ui, Action::Address)
            }
        } else if ctrl && letter.eq_ignore_ascii_case(&'a') {
            ui.select_all()
        } else if v == 0xff51 {
            ui.move_cursor(-1)
        } else if v == 0xff53 {
            ui.move_cursor(1)
        } else if v == 0xffff {
            ui.delete_forward()
        } else if v == 0xff08 {
            ui.backspace()
        } else if !ctrl && !alt && !letter.is_control() {
            ui.insert(&letter.to_string())
        }
    });
    gtk_widget_queue_draw(w);
    1
}
fn main() {
    unsafe {
        if gtk_init_check(null_mut(), null_mut()) == 0 {
            eprintln!(
                "A graphical Linux session is required. Run the preview example for PNG output."
            );
            return;
        }
        let w = gtk_window_new(0);
        gtk_window_set_title(w, c"Mithu • UI demo".as_ptr());
        gtk_window_set_default_size(w, 1120, 760);
        gtk_widget_add_events(w, (1 << 8) | (1 << 10) | (1 << 21));
        for (s, cb) in [
            (c"draw", draw as Ptr),
            (c"scroll-event", scroll as Ptr),
            (c"button-press-event", click as Ptr),
            (c"button-release-event", release as Ptr),
            (c"key-press-event", key as Ptr),
            (c"destroy", quit as Ptr),
        ] {
            g_signal_connect_data(w, s.as_ptr(), cb, null_mut(), null_mut(), 0);
        }
        gtk_widget_show_all(w);
        gtk_main();
    }
}

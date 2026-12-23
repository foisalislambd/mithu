mod common;
use browser_ui::*;
use common::*;
fn main() {
    std::fs::create_dir_all("screenshots").expect("create preview folder");
    std::env::set_current_dir("screenshots").expect("use preview folder");
    for (w, h, d, a, name) in [
        (1280, 800, true, Action::Select(2), c"Mithu-Tab-States.png"),
        (390, 844, false, Action::Select(1), c"Mithu-HTTP.png"),
        (390, 844, true, Action::Select(2), c"Mithu-HTTPS.png"),
        (
            1280,
            860,
            false,
            Action::Open(Screen::Startup),
            c"Mithu-Startup.png",
        ),
        (
            1280,
            860,
            false,
            Action::Open(Screen::Languages),
            c"Mithu-Languages.png",
        ),
        (
            1280,
            860,
            false,
            Action::Open(Screen::Accessibility),
            c"Mithu-Accessibility.png",
        ),
        (
            390,
            844,
            true,
            Action::Address,
            c"Mithu-Suggestions-Night.png",
        ),
        (1280, 850, false, Action::Tabs, c"Mithu-TabList.png"),
        (
            1280,
            840,
            true,
            Action::Settings,
            c"Mithu-Settings-Night.png",
        ),
        (390, 844, false, Action::Menu, c"Mithu-Phone-Menu-Light.png"),
        (
            1280,
            850,
            false,
            Action::Open(Screen::Remove(1)),
            c"Mithu-Remove.png",
        ),
        (
            390,
            844,
            false,
            Action::Open(Screen::Clear),
            c"Mithu-Clear.png",
        ),
        (320, 568, false, Action::Settings, c"Mithu-Compact.png"),
        (1200, 860, false, Action::Bookmarks, c"Mithu-Bookmarks.png"),
        (1440, 900, true, Action::Dismiss, c"Mithu-Desktop-Night.png"),
        (
            390,
            844,
            false,
            Action::Extensions,
            c"Mithu-Phone-Extensions.png",
        ),
        (1440, 900, false, Action::Address, c"Mithu-Omnibox.png"),
        (390, 844, false, Action::Tabs, c"Mithu-Grid.png"),
        (
            1200,
            840,
            false,
            Action::Open(Screen::Search),
            c"Mithu-Providers.png",
        ),
        (
            390,
            844,
            false,
            Action::Settings,
            c"Mithu-Phone-Settings.png",
        ),
        (390, 844, true, Action::Menu, c"Mithu-Phone-Menu.png"),
        (390, 844, true, Action::Dismiss, c"Mithu-Night.png"),
        (1200, 800, false, Action::History, c"Mithu-History.png"),
        (1200, 800, false, Action::Downloads, c"Mithu-Downloads.png"),
        (
            390,
            844,
            false,
            Action::Open(Screen::Privacy),
            c"Mithu-Privacy.png",
        ),
        (1440, 900, false, Action::Dismiss, c"Mithu-Desktop.png"),
        (390, 844, false, Action::Dismiss, c"Mithu-Mobile.png"),
        (390, 844, true, Action::Tabs, c"Mithu-Tabs.png"),
        (
            1200,
            760,
            false,
            Action::Extensions,
            c"Mithu-Extensions.png",
        ),
        (1200, 860, false, Action::Settings, c"Mithu-Settings.png"),
        (
            390,
            844,
            true,
            Action::Open(Screen::Details(1)),
            c"Mithu-Details.png",
        ),
        (1200, 760, false, Action::Menu, c"Mithu-Menu.png"),
        (390, 844, false, Action::Address, c"Mithu-Search.png"),
    ] {
        let mut ui = demo();
        ui.dark = d;
        if matches!(a, Action::Select(_)) {
            let mut http = ui.tabs()[0].page.clone();
            http.url = "http://example.org".into();
            http.title = "Example".into();
            http.audible = true;
            http.can_back = true;
            http.bookmarked = false;
            ui.update(1, http);
            let mut https = ui.tabs()[1].page.clone();
            https.muted = true;
            https.audible = true;
            https.can_back = true;
            https.can_forward = true;
            ui.update(2, https);
            ui.update(
                3,
                Page {
                    url: "https://example.org".into(),
                    title: "Loading…".into(),
                    loading: true,
                    ..Page::default()
                },
            );
            ui.animation_tick(270);
        }
        ui.dispatch(a);
        if a == Action::Address {
            ui.insert("g");
            ui.dispatch(Action::Pick(1));
        }
        unsafe {
            let s = cairo_image_surface_create(0, w, h);
            let c = cairo_create(s);
            paint(c, &ui.frame(w as f32, h as f32));
            assert_eq!(cairo_surface_write_to_png(s, name.as_ptr()), 0);
            cairo_destroy(c);
            cairo_surface_destroy(s);
        }
    }
}

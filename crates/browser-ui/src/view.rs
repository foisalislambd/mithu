mod brand;
mod manage;
mod start;
mod status;
mod symbol;
use super::*;
use Action::*;
pub type Color = u32; // 0xRRGGBB
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect(pub f32, pub f32, pub f32, pub f32);
impl Rect {
    pub fn contains(self, x: f32, y: f32) -> bool {
        x >= self.0 && y >= self.1 && x < self.0 + self.2 && y < self.1 + self.3
    }
    fn inset(self, n: f32) -> Rect {
        Rect(self.0 + n, self.1 + n, self.2 - 2. * n, self.3 - 2. * n)
    }
}
#[derive(Debug)]
pub enum Draw {
    Box(Rect, f32, Color),
    Text(Rect, String, f32, Color, bool, bool), // size, color, bold, centered
    Path(Vec<(f32, f32)>, Color, f32),          // 0 width for filled polygon
    Landscape(Rect, bool),                      // cacheable background, dark mode
    Image(Rect, &'static [u8]),                 // bundled PNG icon bytes
    Surface(Id, Rect),
}
#[derive(Debug, Default)]
pub struct Frame {
    pub ops: Vec<Draw>,
    pub hits: Vec<(Rect, Action)>,
    pub page: Option<Rect>,
}
impl Frame {
    pub fn hit(&self, x: f32, y: f32) -> Option<Action> {
        self.hits
            .iter()
            .rev()
            .find(|(r, _)| r.contains(x, y))
            .map(|p| p.1)
    }
    fn fill(&mut self, r: Rect, d: f32, c: Color) {
        self.ops.push(Draw::Box(r, d, c))
    }
    fn text(&mut self, r: Rect, s: &str, size: f32, c: Color, bold: bool, center: bool) {
        self.ops
            .push(Draw::Text(r, s.into(), size, c, bold, center))
    }
    fn path(&mut self, x: f32, y: f32, k: f32, p: &[(f32, f32)], c: Color, l: f32) {
        self.ops.push(Draw::Path(
            p.iter().map(|(a, b)| (x + a * k, y + b * k)).collect(),
            c,
            l,
        ))
    }
    fn icon(&mut self, r: Rect, a: Action, c: Color) {
        self.hits.push((r, a));
        let x = r.0 + r.2 / 2.;
        let y = r.1 + r.3 / 2.;
        let mut line = |p: &[(f32, f32)]| self.path(x, y, 1., p, c, 1.9);
        match a {
            Home => line(&[
                (-9., -1.),
                (0., -9.),
                (9., -1.),
                (9., 9.),
                (3., 9.),
                (3., 2.),
                (-3., 2.),
                (-3., 9.),
                (-9., 9.),
                (-9., -1.),
            ]),
            Extensions => line(&[
                (-8., -7.),
                (-3., -7.),
                (-3., -10.),
                (0., -12.),
                (3., -10.),
                (3., -7.),
                (8., -7.),
                (8., -2.),
                (11., -2.),
                (12., 1.),
                (11., 4.),
                (8., 4.),
                (8., 9.),
                (3., 9.),
                (3., 6.),
                (0., 5.),
                (-3., 6.),
                (-3., 9.),
                (-8., 9.),
                (-8., -7.),
            ]),
            Ask(Request::SiteSettings(_) | Request::SiteControls(_)) => {
                line(&[(-8., -4.), (8., -4.)]);
                line(&[(-8., 4.), (8., 4.)]);
                for i in [-4., 4.] {
                    self.fill(Rect(x + i - 3., y + i - 3., 6., 6.), 3., c)
                }
            }
            New => {
                line(&[(-8., 0.), (8., 0.)]);
                line(&[(0., -8.), (0., 8.)]);
            }
            Back | Forward | Submit => {
                let d = if a == Back { -1. } else { 1. };
                line(&[(-8. * d, 0.), (8. * d, 0.)]);
                line(&[(d, -7.), (8. * d, 0.), (d, 7.)])
            }
            Close(_) | Dismiss => {
                line(&[(-5., -5.), (5., 5.)]);
                line(&[(-5., 5.), (5., -5.)]);
            }
            Menu => {
                for j in [-7., 0., 7.] {
                    self.fill(Rect(x - 2., y + j - 2., 4., 4.), 2., c)
                }
            }
            Reload => {
                let p: Vec<_> = (0..28)
                    .map(|i| {
                        let t = 0.4 + i as f32 * 0.195;
                        (8. * t.cos(), 8. * t.sin())
                    })
                    .collect();
                line(&p);
                line(&[(7., -9.), (7., -3.), (1., -3.)]);
            }
            Bookmark => {
                let p: Vec<_> = (0..=10)
                    .map(|i| {
                        let t = i as f32 * std::f32::consts::PI / 5.;
                        let d = if i % 2 == 0 { 10. } else { 5. };
                        (d * t.sin(), -d * t.cos())
                    })
                    .collect();
                line(&p)
            }
            Address => {
                let p: Vec<_> = (0..=24)
                    .map(|i| {
                        let t = i as f32 * std::f32::consts::PI / 12.;
                        (-2. + 7. * t.cos(), -2. + 7. * t.sin())
                    })
                    .collect();
                line(&p);
                line(&[(3., 3.), (9., 9.)])
            }
            Tabs if r.2 < 44. => line(&[(-5., -2.), (0., 3.), (5., -2.)]),
            Tabs => line(&[
                (-7., -9.),
                (7., -9.),
                (9., -7.),
                (9., 7.),
                (7., 9.),
                (-7., 9.),
                (-9., 7.),
                (-9., -7.),
                (-7., -9.),
            ]),
            _ => {}
        }
    }
}
impl Ui {
    /// Logical pixels after safe area insets. Tiny minimized windows yield no content.
    pub fn frame(&self, w: f32, h: f32) -> Frame {
        let mut f = Frame::default();
        if !w.is_finite() || !h.is_finite() || w < 280. || h < 160. {
            return f;
        }
        let mobile = w < 740.;
        let (bg, strip, ink, sub, field, accent) = if self.dark {
            (0x292a2d, 0x1f2023, 0xe8eaed, 0xbdc1c6, 0x393b40, 0xa8c7fa)
        } else {
            (0xffffff, 0xdbe8fb, 0x202124, 0x535b66, 0xeff3fa, 0x0b57d0)
        };
        let bottom = if mobile { 56. } else { 0. };
        let viewport = h - bottom;
        if let Some(screen) = self
            .screen
            .filter(|_| (mobile || h < 370.) && self.overlay.is_none())
        {
            if mobile && viewport >= 160. {
                self.management(&mut f, screen, w, viewport);
                f.bottom(self, w, h, bottom, bg, ink);
            } else {
                self.management(&mut f, screen, w, h);
            }
            return f;
        }
        let page = self.page();
        let start = page.url.is_empty() || page.url == "about:blank";
        let bookmarks = !mobile && self.bookmarks_bar && h >= 320.;
        let top = if mobile {
            60.
        } else if bookmarks {
            132.
        } else {
            98.
        };
        let content = Rect(0., top, w, viewport - top);
        let line = if self.dark { 0x45474c } else { 0xdee2e7 };
        let primary = if self.dark { 0xa8c7fa } else { 0x0b57d0 };
        let mut bar = if mobile {
            Rect(48., 8., w - 96., 44.)
        } else {
            Rect(138., 52., w - 286., 40.)
        };
        if let Some(s) = self.screen.filter(|_| !mobile && h >= 370.) {
            self.management(&mut f, s, w, content.3);
            for op in &mut f.ops {
                match op {
                    Draw::Box(r, ..)
                    | Draw::Text(r, ..)
                    | Draw::Surface(_, r)
                    | Draw::Image(r, _)
                    | Draw::Landscape(r, _) => r.1 += top,
                    Draw::Path(pts, ..) => {
                        for pt in pts {
                            pt.1 += top
                        }
                    }
                }
            }
            for (hit, _) in &mut f.hits {
                hit.1 += top;
            }
        } else if !start {
            f.ops.push(Draw::Surface(self.current, content));
            f.page = Some(content)
        } else {
            self.start_page(&mut f, content);
        }
        if !mobile {
            f.fill(Rect(0., 0., w, 46.), 0., strip);
            f.fill(Rect(7., 7., 33., 33.), 12., field);
            f.icon(Rect(2., 2., 43., 43.), Tabs, ink);
            let cap = ((w - 108.) / 122.).floor() as usize;
            let idx = self.tabs.iter().position(|t| t.id == self.current).unwrap();
            let first = idx
                .saturating_sub(cap / 2)
                .min(self.tabs.len().saturating_sub(cap));
            let tw = ((w - 108.) / cap.min(self.tabs.len()) as f32).min(244.);
            let mut x = 48.;
            for t in self.tabs.iter().skip(first).take(cap) {
                let r = Rect(x, 6., tw, 40.);
                if t.id == self.current {
                    f.fill(r, 14., bg);
                    f.fill(Rect(x, 28., tw, 18.), 0., bg)
                } else {
                    f.fill(Rect(x + tw - 2., 15., 1., 20.), 0., sub)
                }
                let internal = self.panel_for(t.id);
                if let Some(s) = internal {
                    f.symbol(
                        x + 22.,
                        26.,
                        match s {
                            Screen::Clear => Open(Screen::Privacy),
                            Screen::Details(_) | Screen::Remove(_) => Extensions,
                            _ => Open(s),
                        },
                        accent,
                    )
                } else {
                    f.tab_icon(t, x + 22., 26., 0.69, self)
                }
                f.text(
                    Rect(
                        x + 39.,
                        6.,
                        tw - 78.
                            - if t.page.audible || t.page.muted {
                                28.
                            } else {
                                0.
                            },
                        40.,
                    ),
                    if let Some(s) = internal {
                        s.name()
                    } else {
                        title(t)
                    },
                    13.,
                    ink,
                    false,
                    false,
                );
                f.hits.push((r, Select(t.id)));
                f.sound(t, Rect(x + tw - 66., 6., 28., 40.), ink);
                f.icon(Rect(x + tw - 38., 6., 34., 40.), Close(t.id), ink);
                x += tw;
            }
            f.icon(Rect(x + 3., 1., 44., 44.), New, ink);
            f.fill(Rect(0., 46., w, top - 46.), 0., bg);
            for (i, a) in [Back, Forward, Reload].into_iter().enumerate() {
                let r = Rect(4. + i as f32 * 42., 50., 42., 44.);
                let disabled = if self.screen.is_some() {
                    a != Back
                } else {
                    (a == Back && !page.can_back)
                        || (a == Forward && !page.can_forward)
                        || (a == Reload && start && !page.loading)
                };
                if a == Reload && page.loading && !disabled {
                    f.icon(r, Dismiss, ink);
                    f.hits.last_mut().unwrap().1 = Reload
                } else {
                    f.icon(r, a, if disabled { 0x93979f } else { ink });
                    if disabled {
                        f.hits.pop();
                    }
                }
            }
            for e in self
                .profile
                .extensions
                .iter()
                .filter(|e| e.enabled && e.pinned)
                .take(3)
            {
                bar.2 -= 38.;
                let x = bar.0 + bar.2 + 3.;
                f.fill(Rect(x + 5., 59., 26., 26.), 8., accent);
                f.text(
                    Rect(x, 50., 36., 44.),
                    &e.name.chars().take(1).collect::<String>(),
                    14.,
                    bg,
                    true,
                    true,
                );
                f.hits
                    .push((Rect(x, 50., 36., 44.), Ask(Request::Launch(e.id))));
            }
            f.icon(Rect(w - 141., 50., 44., 44.), Extensions, ink);
            f.fill(Rect(w - 94., 61., 1., 22.), 0., line);
            f.fill(Rect(w - 80., 57., 30., 30.), 15., strip);
            f.bird(w - 65., 72., 0.55);
            f.hits.push((Rect(w - 87., 50., 44., 44.), Settings));
            f.icon(Rect(w - 43., 50., 42., 44.), Menu, ink);
            if bookmarks {
                let mut x = 16.;
                for b in &self.profile.bookmarks {
                    if x + 152. > w - 135. {
                        break;
                    }
                    f.site(&b.name, x + 9., 113., 0.66, self.dark);
                    f.text(
                        Rect(x + 26., 96., 116., 34.),
                        &b.name,
                        13.,
                        ink,
                        false,
                        false,
                    );
                    f.hits.push((Rect(x, 96., 146., 34.), Visit(b.id, true)));
                    x += 148.;
                }
                f.text(
                    Rect(w - 139., 96., 130., 34.),
                    "All bookmarks",
                    13.,
                    sub,
                    false,
                    true,
                );
                f.hits.push((Rect(w - 139., 96., 130., 34.), Bookmarks));
            }
            f.fill(Rect(0., top - 1., w, 1.), 0., line);
        } else {
            f.fill(Rect(0., 0., w, 60.), 0., bg);
            if self.edit.is_some() {
                f.icon(Rect(2., 8., 44., 44.), Back, ink);
                f.hits.last_mut().unwrap().1 = Dismiss;
            } else {
                f.icon(Rect(2., 8., 44., 44.), Home, ink);
            }
            f.icon(Rect(w - 46., 8., 44., 44.), Menu, ink);
        }
        if let Some(s) = self.screen {
            f.fill(bar.inset(2.), 20., field);
            f.bird(bar.0 + 21., bar.1 + 20., 0.42);
            let route = match s {
                Screen::History => "history",
                Screen::Downloads => "downloads",
                Screen::Bookmarks => "bookmarks",
                Screen::Privacy => "settings/privacy",
                Screen::Search => "settings/search",
                Screen::Extensions | Screen::Details(_) | Screen::Remove(_) => "extensions",
                Screen::Startup => "settings/startup",
                Screen::Languages => "settings/languages",
                Screen::Accessibility => "settings/accessibility",
                _ => "settings",
            };
            f.text(
                Rect(bar.0 + 42., bar.1, bar.2 - 52., bar.3),
                &format!("mithu://{route}"),
                14.,
                ink,
                false,
                false,
            );
            f.hits.push((bar, Address));
        } else {
            if self.edit.is_some() {
                f.fill(bar, 22., accent)
            }
            f.fill(bar.inset(2.), 20., field);
            f.hits.push((bar, Address));
            let leading = if start || self.edit.is_some() {
                f.icon(Rect(bar.0, bar.1, 40., bar.3), Address, sub);
                40.
            } else {
                f.site_settings(
                    Rect(bar.0, bar.1, 54., bar.3),
                    self.current,
                    &page.url,
                    sub,
                    self.dark,
                );
                54.
            };
            let narrow = mobile && w < 370. && self.edit.is_none();
            let tr = Rect(
                bar.0 + leading,
                bar.1,
                bar.2 - leading - if narrow { 10. } else { 44. },
                bar.3,
            );
            let val = self.editing().unwrap_or(if start { "" } else { &page.url });
            if self.selected && !val.is_empty() {
                f.fill(tr.inset(4.), 4., strip)
            }
            let label = if self.edit.is_some() {
                self.editor_label()
            } else if start {
                "Search or type a URL".into()
            } else {
                val.into()
            };
            f.text(
                tr,
                &label,
                14.,
                if start && self.edit.is_none() {
                    sub
                } else {
                    ink
                },
                false,
                false,
            );
            if !narrow {
                f.icon(
                    Rect(bar.0 + bar.2 - 44., bar.1, 44., bar.3),
                    if self.edit.is_some() {
                        Submit
                    } else {
                        Bookmark
                    },
                    if page.bookmarked { accent } else { ink },
                );
                if page.bookmarked && !start && self.edit.is_none() {
                    if let Some(Draw::Path(_, _, width)) = f.ops.last_mut() {
                        *width = 0.;
                    }
                }
            }
            if self.edit.is_some() {
                if mobile {
                    f.fill(content, 0., bg);
                    f.hits.retain(|(r, _)| r.1 < top);
                    f.page = None;
                    f.hits.push((content, Dismiss));
                }
                let mut items = self.suggestions();
                let typed = !val.trim().is_empty() && !self.selected;
                if typed {
                    let suffix = if val.contains('.') && !val.contains(' ') {
                        "Open address".to_owned()
                    } else if self.profile.search_provider.is_empty() {
                        "Search".to_owned()
                    } else {
                        format!("{} Search", self.profile.search_provider)
                    };
                    items.insert(0, (format!("{}   ·   {}", val.trim(), suffix), SubmitTyped));
                }
                let highlighted =
                    self.pick
                        .map(|i| i + typed as usize)
                        .or(if typed { Some(0) } else { None });
                if !mobile {
                    f.hits.retain(|(r, _)| r.1 < top);
                    f.hits.push((content, Dismiss));
                    f.page = None;
                }
                let y = bar.1 + bar.3 + 4.;
                let n = items.len().min(((viewport - y - 8.) / 46.) as usize);
                if n > 0 {
                    let x = if mobile { 6. } else { bar.0 };
                    let width = if mobile { w - 12. } else { bar.2 };
                    let r = Rect(x, y, width, n as f32 * 46. + 6.);
                    f.fill(r, 16., line);
                    f.fill(r.inset(1.), 15., bg);
                    f.hits.push((r, Dismiss));
                    let skip = highlighted.map_or(0, |i| (i + 1).saturating_sub(n));
                    for (i, (label, a)) in items.into_iter().skip(skip).take(n).enumerate() {
                        let row = Rect(x + 4., y + 3. + 46. * i as f32, width - 8., 46.);
                        if highlighted == Some(i + skip) {
                            f.fill(row, 12., strip)
                        }
                        match a {
                            Select(id) => {
                                if let Some(tab) = self.tabs.iter().find(|t| t.id == id) {
                                    f.tab_icon(tab, x + 26., row.1 + 23., 0.78, self)
                                }
                            }
                            Visit(id, saved) => {
                                if let Some(r) = (if saved {
                                    &self.profile.bookmarks
                                } else {
                                    &self.profile.history
                                })
                                .iter()
                                .find(|r| r.id == id)
                                {
                                    f.site(&r.name, x + 26., row.1 + 23., 0.78, self.dark)
                                }
                            }
                            Shortcut(n) => {
                                f.site(&self.shortcuts[n].0, x + 26., row.1 + 23., 0.78, self.dark)
                            }
                            _ => f.symbol(x + 26., row.1 + 23., Address, sub),
                        }
                        f.text(
                            Rect(x + 50., row.1, width - 64., 46.),
                            &label,
                            14.,
                            ink,
                            false,
                            false,
                        );
                        f.hits.push((row, a));
                    }
                }
            }
        }
        if mobile {
            f.bottom(self, w, h, bottom, bg, ink);
        }
        if let Some(Overlay::Tabs(offset)) = self.overlay {
            if mobile && h >= 340. {
                f = Frame::default();
                f.fill(Rect(0., 0., w, h), 0., field);
                f.hits.push((Rect(0., 0., w, h), Dismiss));
                f.icon(Rect(12., 10., 44., 44.), New, ink);
                f.text(Rect(56., 10., 96., 44.), "New tab", 16., ink, true, false);
                f.hits.push((Rect(56., 10., 96., 44.), New));
                f.icon(Rect(w - 56., 10., 44., 44.), Dismiss, ink);
                let cols = 2;
                let cw = (w - 42.) / 2.;
                let rows = (((h - 124.) / 206.).floor() as usize).max(1);
                let ch = ((h - 124.) / rows as f32 - 12.).min(240.);
                let count = cols * rows;
                let first = offset.min(self.tabs.len().saturating_sub(count));
                for (i, t) in self.tabs.iter().skip(first).take(count).enumerate() {
                    let x = 14. + (i % cols) as f32 * (cw + 14.);
                    let y = 69. + (i / cols) as f32 * (ch + 12.);
                    let r = Rect(x, y, cw, ch);
                    let on = t.id == self.current;
                    let color = if on { primary } else { bg };
                    let fg = if on {
                        if self.dark {
                            0x102348
                        } else {
                            0xffffff
                        }
                    } else {
                        ink
                    };
                    f.fill(r, 18., color);
                    f.hits.push((r, Select(t.id)));
                    let name = if let Some(s) = self.panel_for(t.id) {
                        s.name()
                    } else {
                        title(t)
                    };
                    f.tab_icon(t, x + 20., y + 22., 0.65, self);
                    f.text(Rect(x + 36., y, cw - 76., 44.), name, 13., fg, true, false);
                    f.icon(Rect(x + cw - 42., y, 42., 44.), Close(t.id), fg);
                    f.fill(
                        Rect(x + 5., y + 44., cw - 10., ch - 49.),
                        14.,
                        if self.dark { 0x363940 } else { 0xf6f8fb },
                    );
                    let cy = y + ch / 2. + 14.;
                    f.sound(t, Rect(x + cw - 48., y + 45., 42., 42.), sub);
                    f.fill(Rect(x + cw / 2. - 26., cy - 26., 52., 52.), 26., 0xffffff);
                    if let Some(s) = self.panel_for(t.id) {
                        f.symbol(x + cw / 2., cy, Open(s), 0x0b57d0)
                    } else {
                        f.tab_icon(t, x + cw / 2., cy, 1.28, self);
                    }
                    f.text(
                        Rect(x + 10., cy + 30., cw - 20., 26.),
                        if self.panel_for(t.id).is_some() || t.page.url.is_empty() {
                            "Mithu"
                        } else {
                            t.page.url.trim_start_matches("https://")
                        },
                        12.,
                        sub,
                        false,
                        true,
                    );
                }
                for (show, x, label, a) in [
                    (first > 0, 10., "Previous", Previous),
                    (first + count < self.tabs.len(), w - 98., "Next", Next),
                ] {
                    if show {
                        let r = Rect(x, h - 49., 88., 44.);
                        f.text(r, label, 14., primary, true, true);
                        f.hits.push((r, a))
                    }
                }
                return f;
            }
        }
        if let Some(overlay) = self.overlay {
            f.hits.clear();
            f.page = None;
            let mut items = vec![];
            match overlay {
                Overlay::Menu | Overlay::MenuPage(_) => {
                    items.extend([
                        ("New tab", New),
                        ("New window", Ask(Request::NewWindow)),
                        (
                            if mobile {
                                "New Incognito tab"
                            } else {
                                "New Incognito window"
                            },
                            Ask(Request::NewPrivateWindow),
                        ),
                        ("Tabs", Tabs),
                        ("History", History),
                        ("Downloads", Downloads),
                        ("Bookmarks", Bookmarks),
                        ("Extensions", Extensions),
                        ("Zoom", Ask(Request::Zoom(self.current, 0))),
                        ("Find in page", Ask(Request::Find(self.current))),
                        ("Print", Ask(Request::Print(self.current))),
                        ("Settings", Settings),
                    ]);
                    if mobile && h < 246. {
                        if page.can_back {
                            items.push(("Back", Back))
                        }
                        if page.can_forward {
                            items.push(("Forward", Forward))
                        }
                        if !start || page.loading {
                            items.push((if page.loading { "Stop" } else { "Reload" }, Reload));
                            items.push(("Bookmark page", Bookmark));
                        }
                    }
                    if mobile {
                        for e in self
                            .profile
                            .extensions
                            .iter()
                            .filter(|e| e.enabled && e.pinned)
                            .take(3)
                        {
                            items.push((&e.name, Ask(Request::Launch(e.id))));
                        }
                    }
                    if !self.closed.is_empty() {
                        items.push(("Reopen closed tab", Reopen))
                    }
                }
                Overlay::Tabs(_) => {
                    for t in &self.tabs {
                        items.push((
                            if let Some(s) = self.panel_for(t.id) {
                                s.name()
                            } else {
                                title(t)
                            },
                            Select(t.id),
                        ))
                    }
                }
            }
            let quick = mobile && !matches!(overlay, Overlay::Tabs(_)) && h >= 246.;
            let pad = if quick { 50. } else { 0. };
            let rows = ((h - 70. - pad) / 44.).floor().max(1.) as usize;
            let offset = if let Overlay::Tabs(n) | Overlay::MenuPage(n) = overlay {
                n.min(items.len().saturating_sub(rows))
            } else {
                0
            };
            let ph = 44. * rows.min(items.len()) as f32 + 56. + pad;
            let pw = (w - 20.).min(330.);
            let x = if matches!(overlay, Overlay::Tabs(_)) && !mobile {
                10.
            } else {
                w - pw - 10.
            };
            let y = (h - ph - 6.).min(if mobile || matches!(overlay, Overlay::Tabs(_)) {
                46.
            } else {
                91.
            });
            f.hits.push((Rect(0., 0., w, h), Dismiss));
            for (sz, color) in [
                (4., if self.dark { 0x1e2023 } else { 0xeceff4 }),
                (2., line),
            ] {
                f.fill(
                    Rect(x - sz, y - sz + 1., pw + 2. * sz, ph + 2. * sz),
                    17. + sz,
                    color,
                );
            }
            f.fill(Rect(x, y, pw, ph), 16., bg);
            f.icon(Rect(x + pw - 46., y, 44., 44.), Dismiss, ink);
            if matches!(overlay, Overlay::Tabs(_)) && items.len() <= rows {
                f.text(
                    Rect(x + 18., y, pw - 130., 44.),
                    "Open tabs",
                    15.,
                    ink,
                    true,
                    false,
                );
                let add = Rect(x + pw - 130., y, 80., 44.);
                f.text(add, "+ New", 14., accent, true, true);
                f.hits.push((add, New));
            } else if items.len() > rows {
                for (i, (s, a)) in [("Previous", Previous), ("Next", Next), ("+ New", New)]
                    .into_iter()
                    .enumerate()
                {
                    if (a == Next && offset + rows >= items.len()) || (a == Previous && offset == 0)
                    {
                        continue;
                    }
                    let r = Rect(x + 6. + i as f32 * 66., y, 66., 44.);
                    f.text(r, s, 13., accent, true, true);
                    f.hits.push((r, a))
                }
            } else {
                f.bird(x + 27., y + 23., 0.54);
                f.text(
                    Rect(x + 50., y, pw - 102., 44.),
                    "Mithu",
                    16.,
                    ink,
                    true,
                    false,
                )
            }
            if quick {
                let step = (pw - 16.) / 5.;
                for (i, a) in [Back, Forward, Bookmark, Downloads, Reload]
                    .into_iter()
                    .enumerate()
                {
                    let disabled = match a {
                        Back => !page.can_back,
                        Forward => !page.can_forward,
                        Reload => start && !page.loading,
                        Bookmark => start,
                        _ => false,
                    };
                    let rect = Rect(x + 8. + i as f32 * step, y + 46., step, 44.);
                    if a == Downloads {
                        f.symbol(rect.0 + step / 2., rect.1 + 22., a, ink);
                        f.hits.push((rect, a));
                    } else {
                        f.icon(
                            rect,
                            if a == Reload && page.loading {
                                Dismiss
                            } else {
                                a
                            },
                            if disabled {
                                0x9299a3
                            } else if a == Bookmark && page.bookmarked {
                                accent
                            } else {
                                ink
                            },
                        );
                    }
                    if a == Bookmark && page.bookmarked && !start {
                        if let Some(Draw::Path(_, _, stroke)) = f.ops.last_mut() {
                            *stroke = 0.;
                        }
                    }
                    if disabled {
                        f.hits.pop();
                    } else {
                        f.hits.last_mut().unwrap().1 = a;
                    }
                }
                f.fill(Rect(x + 14., y + 92., pw - 28., 1.), 0., line);
            }
            for (i, (s, a)) in items.into_iter().skip(offset).take(rows).enumerate() {
                let r = Rect(x + 6., y + 46. + pad + 44. * i as f32, pw - 12., 44.);
                if let Ask(Request::Zoom(id, 0)) = a {
                    f.zoom_row(r, id, page.zoom_percent, ink);
                    continue;
                }
                if a == Select(self.current) {
                    f.fill(r, 10., field)
                }
                f.text(
                    Rect(r.0 + 46., r.1, pw - if mobile { 110. } else { 155. }, 44.),
                    s,
                    14.,
                    ink,
                    false,
                    false,
                );
                if let Select(n) = a {
                    if let Some(t) = self.tabs.iter().find(|t| t.id == n) {
                        f.tab_icon(t, r.0 + 22., r.1 + 22., 0.8, self);
                        f.sound(t, Rect(x + pw - 90., r.1, 38., 44.), ink)
                    }
                } else {
                    f.symbol(r.0 + 22., r.1 + 22., a, sub);
                }
                if matches!(a, History | Extensions | Settings) && i > 0 {
                    f.fill(Rect(r.0 + 12., r.1 - 1., r.2 - 24., 1.), 0., line)
                }
                if !mobile {
                    let hint = match a {
                        New => "Ctrl+T",
                        Ask(Request::NewWindow) => "Ctrl+N",
                        History => "Ctrl+H",
                        Downloads => "Ctrl+J",
                        Bookmarks => "Ctrl+Shift+O",
                        Reopen => "Ctrl+Shift+T",
                        Ask(Request::Print(_)) => "Ctrl+P",
                        Ask(Request::Find(_)) => "Ctrl+F",
                        Ask(Request::NewPrivateWindow) => "Ctrl+Shift+N",
                        _ => "",
                    };
                    f.text(
                        Rect(r.0 + r.2 - 100., r.1, 96., 44.),
                        hint,
                        12.,
                        sub,
                        false,
                        true,
                    );
                }
                f.hits.push((r, a));
                if let Select(id) = a {
                    f.icon(Rect(x + pw - 50., r.1, 44., 44.), Close(id), ink)
                }
            }
        }
        f
    }
}
fn title(t: &Tab) -> &str {
    if !t.page.title.is_empty() {
        &t.page.title
    } else if !t.page.url.is_empty() {
        &t.page.url
    } else {
        "New tab"
    }
}

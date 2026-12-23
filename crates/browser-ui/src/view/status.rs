use super::symbol::arc;
use super::*;
impl Frame {
    pub(super) fn tab_icon(&mut self, t: &Tab, x: f32, y: f32, k: f32, ui: &Ui) {
        if t.page.loading {
            self.path(
                x,
                y,
                k,
                &arc(0., 0., 10., ui.spinner_phase, ui.spinner_phase + 0.73),
                if ui.dark { 0xa8c7fa } else { 0x0b57d0 },
                2.8 * k,
            );
        } else {
            self.site(title(t), x, y, k, ui.dark)
        }
    }
    pub(super) fn sound(&mut self, t: &Tab, r: Rect, c: Color) {
        if !t.page.audible && !t.page.muted {
            return;
        }
        let x = r.0 + r.2 / 2.;
        let y = r.1 + r.3 / 2.;
        self.path(
            x,
            y,
            1.,
            &[
                (-9., -3.),
                (-5., -3.),
                (0., -7.),
                (0., 7.),
                (-5., 3.),
                (-9., 3.),
            ],
            c,
            0.,
        );
        if t.page.muted {
            for d in [-3., 3.] {
                self.path(x, y, 1., &[(3., d), (9., -d)], c, 1.7)
            }
        } else {
            for radius in [5., 9.] {
                self.path(x, y, 1., &arc(0., 0., radius, -0.115, 0.115), c, 1.7)
            }
        }
        self.hits
            .push((r, Ask(Request::SetMuted(t.id, !t.page.muted))));
    }
    pub(super) fn site_settings(&mut self, r: Rect, id: Id, url: &str, ink: Color, dark: bool) {
        let x = r.0 + 38.;
        let y = r.1 + r.3 / 2.;
        self.icon(
            Rect(r.0, r.1, 35., r.3),
            Ask(Request::SiteSettings(id)),
            ink,
        );
        self.hits.last_mut().unwrap().0 = r;
        // Scheme is a visual hint. The host owns certificate status and site permissions.
        if url
            .get(..8)
            .is_some_and(|s| s.eq_ignore_ascii_case("https://"))
        {
            self.path(x, y, 1., &arc(0., -2., 4., 0.5, 1.), ink, 1.7);
            self.path(
                x,
                y,
                1.,
                &[(-5., -2.), (5., -2.), (5., 6.), (-5., 6.), (-5., -2.)],
                ink,
                1.7,
            );
            self.path(x, y, 1., &[(0., 1.), (0., 3.)], ink, 1.7);
        } else if url
            .get(..7)
            .is_some_and(|s| s.eq_ignore_ascii_case("http://"))
        {
            let c = if dark { 0xffbd76 } else { 0xa44308 };
            self.path(
                x,
                y,
                1.,
                &[(0., -7.), (8., 6.), (-8., 6.), (0., -7.)],
                c,
                1.7,
            );
            self.path(x, y, 1., &[(0., -2.), (0., 1.)], c, 1.65);
            self.fill(Rect(x - 1., y + 2.75, 2., 2.), 1., c);
        }
    }
}
impl Frame {
    pub(super) fn bottom(&mut self, ui: &Ui, w: f32, h: f32, height: f32, bg: Color, ink: Color) {
        let y = h - height;
        let step = w / 5.;
        self.fill(Rect(0., y, w, height), 0., bg);
        self.fill(
            Rect(0., y, w, 1.),
            0.,
            if ui.dark { 0x45474c } else { 0xdfe3e9 },
        );
        for (i, a) in [Back, Forward, New, Tabs, Menu].into_iter().enumerate() {
            let r = Rect(step * i as f32, y, step, height);
            let enabled = match a {
                Back => ui.screen.is_some() || ui.edit.is_some() || ui.page().can_back,
                Forward => ui.screen.is_none() && ui.page().can_forward,
                _ => true,
            };
            self.icon(r, a, if enabled { ink } else { 0x93979f });
            if !enabled {
                self.hits.pop();
            }
            if a == Tabs {
                self.text(
                    r,
                    &if ui.tabs.len() > 99 {
                        "∞".into()
                    } else {
                        ui.tabs.len().to_string()
                    },
                    11.,
                    ink,
                    true,
                    true,
                )
            }
        }
    }
    pub(super) fn zoom_row(&mut self, r: Rect, id: Id, percent: u16, ink: Color) {
        let start = r.0 + r.2 - 188.;
        self.text(
            Rect(r.0 + 12., r.1, r.2 - 200., 44.),
            "Zoom",
            14.,
            ink,
            false,
            false,
        );
        for (offset, w, action) in [
            (0., 44., Request::Zoom(id, -1)),
            (44., 56., Request::Zoom(id, 0)),
            (100., 44., Request::Zoom(id, 1)),
            (144., 44., Request::Fullscreen(id)),
        ] {
            let b = Rect(start + offset, r.1, w, 44.);
            let x = b.0 + w / 2.;
            let y = b.1 + 22.;
            self.hits.push((b, Ask(action)));
            match action {
                Request::Zoom(_, 0) => self.text(
                    b,
                    &format!("{}%", if percent == 0 { 100 } else { percent }),
                    14.,
                    ink,
                    false,
                    true,
                ),
                Request::Zoom(_, d) => {
                    self.path(x, y, 1., &[(-6., 0.), (6., 0.)], ink, 1.8);
                    if d > 0 {
                        self.path(x, y, 1., &[(0., -6.), (0., 6.)], ink, 1.8)
                    }
                }
                _ => {
                    for dx in [-1., 1.] {
                        for dy in [-1., 1.] {
                            self.path(
                                x,
                                y,
                                1.,
                                &[(3. * dx, 8. * dy), (8. * dx, 8. * dy), (8. * dx, 3. * dy)],
                                ink,
                                1.9,
                            )
                        }
                    }
                }
            }
        }
    }
}

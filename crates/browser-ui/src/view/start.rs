use super::*;
impl Ui {
    pub(super) fn start_page(&self, f: &mut Frame, r: Rect) {
        let Rect(_, top, w, height) = r;
        let h = top + height;
        let mobile = w < 740.;
        let (bg, ink, muted, card, accent, tint, border) = if self.dark {
            (
                0x292a2d, 0xf1f3f4, 0xbdc1c6, 0x35363a, 0xa8c7fa, 0x304567, 0x474a50,
            )
        } else {
            (
                0xffffff, 0x202124, 0x5f6368, 0xffffff, 0x0b57d0, 0xdbeafe, 0xdfe3e9,
            )
        };
        f.fill(r, 0., bg);
        if height < 60. {
            return;
        }
        let cx = w / 2.;
        let hero = if height < 224. {
            height
        } else if mobile {
            (height * 0.32).clamp(157., 255.)
        } else {
            (height * 0.43).clamp(188., 376.)
        };
        let show = height >= 224.;
        if show && self.scenery {
            f.ops
                .push(Draw::Landscape(Rect(0., top, w, hero), self.dark));
            for (a, b, d) in [
                (0.097, 0.39, 8.),
                (0.134, 0.32, 6.),
                (0.174, 0.37, 5.),
                (0.115, 0.46, 4.),
            ] {
                let y = top + hero * if mobile { b * 0.44 } else { b };
                f.path(
                    w * a,
                    y,
                    if mobile { d * 0.62 } else { d },
                    &[
                        (-1., -0.4),
                        (-0.4, -0.34),
                        (0., 0.),
                        (0.4, -0.47),
                        (1., -0.66),
                    ],
                    ink,
                    1.4,
                )
            }
        }
        if show {
            let k = if mobile {
                0.94
            } else if hero < 240. {
                1.12
            } else {
                1.47
            };
            let cy = top + hero * if self.scenery { 0.385 } else { 0.49 };
            f.bird(cx - 64. * k, cy, 1.21 * k);
            f.text(
                Rect(cx - 31. * k, cy - 32. * k, 126. * k, 64. * k),
                "Mithu",
                45. * k,
                ink,
                true,
                false,
            );
        }
        let sy = if !show {
            top + (height - 56.).clamp(0., 10.)
        } else if self.scenery {
            top + hero - 28.
        } else {
            top + hero * 0.49 + if mobile { 53. } else { 77. }
        };
        let sy = sy.min(h - 60.);
        let sw = (w - 32.).min(690.);
        let sx = cx - sw / 2.;
        let search = Rect(sx, sy, sw, 56.);
        if !mobile && !self.dark {
            for (d, c) in [
                (7., 0xfafbfd),
                (5., 0xf6f7f9),
                (3., 0xeff1f4),
                (2., 0xe6e8ed),
                (1., 0xdfe2e8),
            ] {
                f.fill(
                    Rect(sx - d, sy - d + 2., sw + 2. * d, 56. + 2. * d),
                    28. + d,
                    c,
                )
            }
        }
        f.fill(
            search,
            28.,
            if mobile && !self.dark { 0xedf2fa } else { card },
        );
        f.hits.push((search, Address));
        f.icon(Rect(sx + 7., sy, 44., 56.), Address, muted);
        f.text(
            Rect(sx + 52., sy, sw - 108., 56.),
            "Search or type a URL",
            if w < 350. { 13. } else { 16. },
            muted,
            false,
            false,
        );

        f.icon(Rect(sx + sw - 50., sy + 6., 44., 44.), Submit, accent);
        f.hits.last_mut().unwrap().1 = Address;
        let cols = if mobile { 4 } else { 8 };
        let width = (w - 32.).min(808.);
        let step = width / cols as f32;
        let tiles = sy + if mobile { 82. } else { 94. };
        for (i, (name, _)) in self.shortcuts.iter().take(8).enumerate() {
            let y = tiles + (i / cols) as f32 * 90.;
            if y + 79. > h {
                break;
            }
            let x = cx + ((i % cols) as f32 - (cols as f32 - 1.) / 2.) * step;
            f.fill(
                Rect(x - 25., y, 50., 50.),
                25.,
                if self.dark { 0xe9edf4 } else { 0xf0f3f8 },
            );
            f.site(name, x, y + 25., 1.05, self.dark);
            f.text(
                Rect(x - step / 2., y + 54., step, 23.),
                name,
                13.,
                ink,
                false,
                true,
            );
            f.hits
                .push((Rect(x - step / 2., y, step, 78.), Shortcut(i)));
        }
        let left = cx - width / 2.;
        let y = tiles + if mobile { 207. } else { 128. };
        let visible = self
            .tabs
            .iter()
            .rev()
            .filter(|t| {
                t.id != self.current
                    && self.panel_for(t.id).is_none()
                    && !t.page.url.is_empty()
                    && t.page.url != "about:blank"
            })
            .take(if mobile { 3 } else { 2 })
            .collect::<Vec<_>>();
        if y + 126. <= h && (!visible.is_empty() || !self.profile.bookmarks.is_empty()) {
            let saved = visible.is_empty();
            f.text(
                Rect(left + 2., y, width - 104., 38.),
                if saved {
                    "Bookmarks"
                } else {
                    "Continue browsing"
                },
                if w < 340. { 15. } else { 18. },
                ink,
                true,
                false,
            );
            let all = Rect(left + width - 94., y - 3., 94., 44.);
            f.text(
                all,
                if saved { "View all" } else { "All tabs" },
                14.,
                accent,
                true,
                true,
            );
            f.hits.push((all, if saved { Bookmarks } else { Tabs }));
            let items: Vec<_> = if saved {
                self.profile
                    .bookmarks
                    .iter()
                    .take(2)
                    .map(|b| (b.name.as_str(), b.detail.as_str(), Visit(b.id, true)))
                    .collect()
            } else {
                visible
                    .iter()
                    .map(|t| (title(t), t.page.url.as_str(), Select(t.id)))
                    .collect()
            };
            if items.is_empty() {
                f.text(
                    Rect(left + 2., y + 45., width, 32.),
                    "Use the star in the address bar to save a page.",
                    14.,
                    muted,
                    false,
                    false,
                );
            }
            let cw = if mobile || items.len() == 1 {
                width
            } else {
                (width - 16.) / 2.
            };
            for (i, (name, url, action)) in items.into_iter().enumerate() {
                let x = left + if mobile { 0. } else { i as f32 * (cw + 16.) };
                let y = y + 48. + if mobile { i as f32 * 80. } else { 0. };
                if y + 72. > h - 6. {
                    break;
                }
                let tile = Rect(x, y, cw, 72.);
                f.fill(tile, 18., border);
                f.fill(tile.inset(1.), 17., card);
                f.fill(
                    Rect(x + 14., y + 15., 42., 42.),
                    if self.dark { 21. } else { 14. },
                    if self.dark { 0xe9edf4 } else { 0xf1f4fa },
                );
                f.site(name, x + 35., y + 36., 0.85, self.dark);
                f.text(
                    Rect(x + 69., y + 11., cw - 112., 25.),
                    name,
                    15.,
                    ink,
                    true,
                    false,
                );
                f.text(
                    Rect(x + 69., y + 35., cw - 112., 24.),
                    url.trim_start_matches("https://").trim_end_matches('/'),
                    13.,
                    muted,
                    false,
                    false,
                );
                f.path(
                    x + cw - 25.,
                    y + 36.,
                    1.,
                    &[(-4., 4.), (4., -4.), (-3., -4.), (4., -4.), (4., 3.)],
                    accent,
                    1.7,
                );
                f.hits.push((tile, action));
            }
        }
        if !mobile && h - y > 210. {
            let custom = Rect(w - 188., h - 64., 164., 44.);
            f.fill(custom, 22., tint);
            f.path(
                w - 164.,
                h - 42.,
                1.,
                &[
                    (-7., 7.),
                    (-6., 3.),
                    (4., -7.),
                    (7., -4.),
                    (-3., 6.),
                    (-7., 7.),
                ],
                accent,
                1.6,
            );
            f.text(
                Rect(w - 146., h - 64., 120., 44.),
                "Customize Mithu",
                13.,
                accent,
                true,
                false,
            );
            f.hits.push((custom, Settings));
        }
    }
}

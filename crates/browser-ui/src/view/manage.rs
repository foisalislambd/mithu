use super::*;
struct Row(String, String, Action, Option<(&'static str, Action)>);
fn row(name: &str, detail: &str, act: Action) -> Row {
    Row(name.into(), detail.into(), act, None)
}
fn toggle(v: bool) -> &'static str {
    if v {
        "On"
    } else {
        "Off"
    }
}
impl Ui {
    pub(super) fn management(&self, f: &mut Frame, s: Screen, w: f32, h: f32) {
        let (bg, panel, ink, muted, accent, soft) = if self.dark {
            (0x202124, 0x292a2d, 0xe8eaed, 0xbdc1c6, 0xa8c7fa, 0x304568)
        } else {
            (0xf7f9fc, 0xffffff, 0x202124, 0x5f6368, 0x0b57d0, 0xd3e3fd)
        };
        let wide = w >= 810. && h >= 272.;
        let rail = if wide { 236. } else { 0. };
        f.fill(Rect(0., 0., w, h), 0., bg);
        f.fill(Rect(0., 0., w, 64.), 0., panel);
        if !wide {
            f.icon(Rect(8., 10., 44., 44.), Back, ink);
        }
        if wide {
            f.bird(34., 32., 0.82);
            f.text(Rect(61., 0., 140., 64.), "Mithu", 22., ink, true, false);
        }
        f.text(
            Rect(
                if wide { rail + 8. } else { 56. },
                0.,
                w - if wide { rail + 84. } else { 68. },
                64.,
            ),
            s.name(),
            if wide {
                21.
            } else if w < 345. {
                16.
            } else {
                18.
            },
            ink,
            true,
            false,
        );
        let p = &self.profile;
        let mut rows = vec![];
        let query = if s.searchable() {
            self.editing().unwrap_or(&self.filter)
        } else {
            ""
        };
        let needle = query.trim().to_lowercase();
        let matches = |name: &str, desc: &str| {
            needle.is_empty()
                || name.to_lowercase().contains(&needle)
                || desc.to_lowercase().contains(&needle)
        };
        let width = (w - rail - 28.).min(800.);
        let x = rail + (w - rail - width) / 2.;
        let show_filter = s.searchable() && h >= 260.;
        let top = if wide && show_filter {
            86.
        } else if show_filter {
            134.
        } else if h > 300. {
            126.
        } else {
            68.
        };
        let step = if h < 210. {
            44.
        } else if s == Screen::Settings {
            if wide {
                60.
            } else {
                64.
            }
        } else {
            72.
        };
        let cap = (((h - top - 50.) / step).floor() as usize).max(1);
        let mut virtual_total = None;
        if show_filter {
            let r = if wide {
                let ww = (w - 500.).clamp(240., 552.);
                Rect(w - ww - 26., 9., ww, 46.)
            } else {
                Rect(x, 76., width, 46.)
            };
            f.fill(r, 22., if self.edit.is_some() { accent } else { soft });
            f.fill(
                r.inset(1.5),
                21.,
                if wide && !self.dark { 0xf3f6fc } else { panel },
            );
            f.hits.push((r, Filter));
            f.icon(Rect(r.0 + 4., r.1 + 1., 44., 44.), Address, muted);
            f.hits.pop();
            let hint = if self.edit.is_some() {
                self.editor_label()
            } else if query.is_empty() {
                format!("Search {}", s.name().to_lowercase())
            } else {
                query.into()
            };
            f.text(
                Rect(r.0 + 48., r.1, r.2 - 100., 46.),
                &hint,
                15.,
                if query.is_empty() { muted } else { ink },
                false,
                false,
            );
            if !query.is_empty() || self.edit.is_some() {
                f.icon(Rect(r.0 + r.2 - 47., r.1 + 1., 44., 44.), Dismiss, ink);
                f.hits.last_mut().unwrap().1 = ClearFilter;
            }
        }
        let links = [
            Screen::Settings,
            Screen::Privacy,
            Screen::Search,
            Screen::Extensions,
            Screen::Bookmarks,
            Screen::History,
            Screen::Downloads,
        ];
        if wide {
            let rail_step = ((h - 82.) / links.len() as f32).min(50.);
            for (i, t) in links.iter().enumerate() {
                let r = Rect(
                    14.,
                    (if rail_step < 50. { 74. } else { 86. }) + i as f32 * rail_step,
                    210.,
                    (rail_step - 2.).min(44.),
                );
                if r.1 + r.3 > h {
                    break;
                }
                let on = (s == Screen::Settings && !needle.is_empty() && matches(t.name(), ""))
                    || s == *t
                    || (*t == Screen::Extensions
                        && matches!(s, Screen::Details(_) | Screen::Remove(_)));
                if on {
                    f.fill(r, (r.3 / 2.).min(22.), soft)
                }
                f.text(
                    Rect(r.0 + 48., r.1, 160., r.3),
                    t.name(),
                    15.,
                    if on { accent } else { ink },
                    on,
                    false,
                );
                f.symbol(
                    r.0 + 23.,
                    r.1 + r.3 / 2.,
                    Open(*t),
                    if on { accent } else { muted },
                );
                f.hits.push((r, Open(*t)));
            }
        }
        // Desktop extension manager. Preserve the list layout on compact screens.
        if s == Screen::Extensions && wide && h >= 490. {
            let y = top;
            f.text(
                Rect(x + 2., y, width - 170., 44.),
                "My extensions",
                20.,
                ink,
                true,
                false,
            );
            let add = Rect(x + width - 157., y, 157., 40.);
            f.fill(add, 20., soft);
            f.symbol(add.0 + 23., y + 20., New, accent);
            f.text(
                Rect(add.0 + 41., y, 113., 40.),
                "Add extension",
                14.,
                accent,
                true,
                false,
            );
            f.hits.push((add, Ask(Request::ChooseExtension)));
            let count = ((h - y - 110.) / 170.).floor().max(1.) as usize * 2;
            let list: Vec<_> = p
                .extensions
                .iter()
                .filter(|e| matches(&e.name, &e.description))
                .collect();
            let start = self.offset.min(list.len().saturating_sub(1));
            let cw = (width - 16.) / 2.;
            for (idx, e) in list.iter().skip(start).take(count).enumerate() {
                let xx = x + (idx % 2) as f32 * (cw + 16.);
                let yy = y + 57. + (idx / 2) as f32 * 170.;
                let tile = Rect(xx, yy, cw, 156.);
                f.fill(tile, 17., if self.dark { 0x454951 } else { 0xdce2ea });
                f.fill(tile.inset(1.), 16., panel);
                let c = [0x0b57d0, 0x147b56, 0x8844c6, 0xb33e28][e.id as usize % 4];
                f.fill(Rect(xx + 16., yy + 17., 38., 38.), 12., c);
                f.text(
                    Rect(xx + 16., yy + 17., 38., 38.),
                    &e.name.chars().take(1).collect::<String>(),
                    19.,
                    0xffffff,
                    true,
                    true,
                );
                f.text(
                    Rect(xx + 68., yy + 14., cw - 84., 26.),
                    &e.name,
                    16.,
                    ink,
                    true,
                    false,
                );
                f.text(
                    Rect(xx + 68., yy + 39., cw - 84., 20.),
                    &format!("Version {}", e.version),
                    12.,
                    muted,
                    false,
                    false,
                );
                f.text(
                    Rect(xx + 16., yy + 64., cw - 32., 24.),
                    &e.description,
                    13.,
                    muted,
                    false,
                    false,
                );
                f.hits
                    .push((Rect(xx, yy, cw, 91.), Open(Screen::Details(e.id))));
                for (dx, name, action) in [
                    (16., "Details", Open(Screen::Details(e.id))),
                    (101., "Remove", Open(Screen::Remove(e.id))),
                ] {
                    let r = Rect(xx + dx, yy + 103., 79., 36.);
                    f.fill(r, 18., if self.dark { 0x53606f } else { 0xc7cfdc });
                    f.fill(r.inset(1.), 17., panel);
                    f.text(r, name, 13., accent, true, true);
                    f.hits.push((r, action));
                }
                let toggle = Rect(xx + cw - 66., yy + 99., 60., 44.);
                let bx = toggle.0 + 7.;
                f.fill(
                    Rect(bx, yy + 109., 42., 24.),
                    12.,
                    if e.enabled { 0x0b57d0 } else { 0x757c86 },
                );
                f.fill(
                    Rect(bx + if e.enabled { 21. } else { 3. }, yy + 112., 18., 18.),
                    9.,
                    0xffffff,
                );
                f.hits
                    .push((toggle, Ask(Request::Enable(e.id, !e.enabled))));
            }
            if list.is_empty() {
                f.text(
                    Rect(x, y + 70., width, 56.),
                    if needle.is_empty() {
                        "No extensions installed"
                    } else {
                        "No matching extensions"
                    },
                    15.,
                    muted,
                    false,
                    true,
                );
            }
            for (visible, dx, label, action) in [
                (start > 0, 0., "Previous", Less(count)),
                (start + count < list.len(), 112., "Next", More(count)),
            ] {
                if visible {
                    let r = Rect(x + dx, h - 44., 104., 44.);
                    f.text(r, label, 14., accent, true, true);
                    f.hits.push((r, action));
                }
            }
            return;
        }
        let mut heading = String::new();
        match s {
            Screen::Settings => {
                heading = "Appearance and preferences".into();
                rows.push(row("Dark theme", toggle(self.dark), Theme));
                rows.push(row("Landscape on new tabs", toggle(self.scenery), Scenery));
                rows.push(row(
                    "Show bookmarks bar",
                    toggle(self.bookmarks_bar),
                    BookmarksBar,
                ));
                rows.push(row(
                    "Ask where to save files",
                    toggle(p.ask_download),
                    Ask(Request::AskDownload(!p.ask_download)),
                ));
                // Compact Settings has no navigation rail.
                if !wide {
                    rows.push(row(
                        "Privacy and security",
                        "Cookies and browsing data",
                        Open(Screen::Privacy),
                    ));
                    rows.push(row(
                        "Search engine",
                        &p.search_provider,
                        Open(Screen::Search),
                    ));
                }
                rows.push(row(
                    "On startup",
                    if p.restore_session {
                        "Continue where you left off"
                    } else {
                        "Open the New tab page"
                    },
                    Open(Screen::Startup),
                ));
                rows.push(row(
                    "Default browser",
                    if p.default_browser {
                        "Mithu is your default browser"
                    } else {
                        "Make Mithu the default browser"
                    },
                    if p.default_browser {
                        Open(s)
                    } else {
                        Ask(Request::MakeDefault)
                    },
                ));
                rows.push(row(
                    "Languages",
                    if p.language.is_empty() {
                        "System default"
                    } else {
                        &p.language
                    },
                    Open(Screen::Languages),
                ));
                rows.push(row(
                    "Accessibility",
                    &format!(
                        "Font size · {} px",
                        if p.font_size == 0 { 16 } else { p.font_size }
                    ),
                    Open(Screen::Accessibility),
                ));
                rows.push(row(
                    "System",
                    toggle(p.hardware_acceleration),
                    Ask(Request::HardwareAcceleration(!p.hardware_acceleration)),
                ));
                if !wide {
                    rows.push(row(
                        "Extensions",
                        "Manage add-ons and permissions",
                        Extensions,
                    ));
                    rows.push(row("Downloads", "View downloaded files", Downloads));
                    rows.push(row("Bookmarks", "Manage saved pages", Bookmarks));
                    rows.push(row("History", "Recently visited pages", History));
                }
            }
            Screen::Startup => {
                for (label, value) in [
                    ("Open the New tab page", false),
                    ("Continue where you left off", true),
                ] {
                    rows.push(row(label, "", Ask(Request::RestoreSession(value))));
                }
            }
            Screen::Languages => {
                let langs = [
                    "System default",
                    "English",
                    "বাংলা",
                    "Español",
                    "Français",
                    "Deutsch",
                    "हिन्दी",
                ];
                for lang in langs {
                    rows.push(row(lang, "", Ask(Request::SetLanguage(lang))));
                }
            }
            Screen::Accessibility => {
                heading = "Web page font size".into();
                for (label, size) in [
                    ("Very small", 12),
                    ("Small", 14),
                    ("Medium", 16),
                    ("Large", 20),
                    ("Very large", 24),
                ] {
                    rows.push(row(
                        label,
                        &format!("{size} px"),
                        Ask(Request::SetFontSize(size)),
                    ));
                }
            }
            Screen::Privacy => {
                rows.push(row(
                    "Block third-party cookies",
                    toggle(p.block_third_party),
                    Ask(Request::BlockThirdParty(!p.block_third_party)),
                ));
                rows.push(row(
                    "Clear browsing history",
                    "Review before deleting",
                    Open(Screen::Clear),
                ));
            }
            Screen::Clear => {
                rows.push(row("Cancel", "Keep all history", Dismiss));
                rows.push(row(
                    "Delete all history",
                    "This cannot be undone",
                    Ask(Request::ClearHistory),
                ));
            }
            Screen::Search => {
                for provider in ["Google", "DuckDuckGo", "Bing", "Brave Search"] {
                    rows.push(row(
                        provider,
                        if provider == p.search_provider {
                            "Default"
                        } else {
                            "Set as default"
                        },
                        Ask(Request::SetProvider(provider)),
                    ));
                }
            }
            Screen::Extensions => {
                heading = format!("Installed extensions   ·   {}", p.extensions.len());
                for e in &p.extensions {
                    rows.push(Row(
                        e.name.clone(),
                        e.description.clone(),
                        Open(Screen::Details(e.id)),
                        Some((toggle(e.enabled), Ask(Request::Enable(e.id, !e.enabled)))),
                    ));
                }
                rows.push(row(
                    "Add extension",
                    "Choose a package to review",
                    Ask(Request::ChooseExtension),
                ));
            }
            Screen::Details(id) | Screen::Remove(id) => {
                if let Some(e) = p.extensions.iter().find(|e| e.id == id) {
                    heading = format!("{}   ·   {}", e.name, e.version);
                    if s == Screen::Remove(id) {
                        rows.push(row("Cancel", "Keep this extension", Dismiss));
                        rows.push(row(
                            "Remove",
                            "Delete from this profile",
                            Ask(Request::Uninstall(id)),
                        ));
                    } else {
                        rows.push(row(
                            "Enabled",
                            toggle(e.enabled),
                            Ask(Request::Enable(id, !e.enabled)),
                        ));
                        rows.push(row(
                            "Pin to toolbar",
                            toggle(e.pinned),
                            Ask(Request::Pin(id, !e.pinned)),
                        ));
                        for permission in &e.permissions {
                            rows.push(row(permission, "Requested permission", Open(s)))
                        }
                        rows.push(row(
                            "Remove extension",
                            "Review before removing",
                            Open(Screen::Remove(id)),
                        ));
                    }
                }
            }
            Screen::Bookmarks | Screen::Downloads | Screen::History => {
                let list = match s {
                    Screen::Bookmarks => &p.bookmarks,
                    Screen::History => &p.history,
                    _ => &p.downloads,
                };
                heading = if list.is_empty() {
                    format!("No {} yet", s.name().to_lowercase())
                } else {
                    format!("{} items", list.len())
                };
                let results = || list.iter().filter(|r| matches(&r.name, &r.detail));
                let count = if needle.is_empty() {
                    list.len()
                } else {
                    results().count()
                };
                virtual_total = Some(count);
                let skip = self.offset.min(count.saturating_sub(1));
                let iter: Box<dyn Iterator<Item = &Record> + '_> = if needle.is_empty() {
                    Box::new(list.iter().skip(skip))
                } else {
                    Box::new(results().skip(skip))
                };
                for item in iter.take(cap) {
                    let saved = s == Screen::Bookmarks;
                    if s == Screen::Downloads {
                        rows.push(row(
                            &item.name,
                            &item.detail,
                            Ask(Request::OpenDownload(item.id)),
                        ));
                    } else {
                        rows.push(Row(
                            item.name.clone(),
                            item.detail.clone(),
                            Visit(item.id, saved),
                            Some((
                                "Remove",
                                Ask(if saved {
                                    Request::RemoveBookmark(item.id)
                                } else {
                                    Request::Forget(item.id)
                                }),
                            )),
                        ))
                    }
                }
            }
        }
        if virtual_total.is_none() && !needle.is_empty() {
            rows.retain(|r| {
                matches(&r.0, &r.1)
                    || matches!(r.2, Ask(Request::HardwareAcceleration(_)))
                        && matches("System", "Hardware acceleration")
            });
        }
        let total = virtual_total.unwrap_or(rows.len());
        let off = self.offset.min(total.saturating_sub(1));
        if total == 0 {
            let empty = if needle.is_empty() {
                heading.clone()
            } else {
                if wide && s == Screen::Settings && links[1..].iter().any(|t| matches(t.name(), ""))
                {
                    "Select the highlighted section in the sidebar.".into()
                } else {
                    "No results. Try a different search.".into()
                }
            };
            f.text(Rect(x, top, width, 44.), &empty, 14., muted, false, true);
        } else if !show_filter && top > 100. {
            f.text(
                Rect(x + 8., 72., width - 16., 46.),
                &heading,
                16.,
                ink,
                true,
                false,
            )
        }
        let skip = if virtual_total.is_some() { 0 } else { off };
        for (i, Row(name, detail, a, extra)) in rows.into_iter().skip(skip).take(cap).enumerate() {
            let y = top + i as f32 * step;
            let r = Rect(x, y, width, step - 3.);
            f.fill(r, 12., panel);
            if a != Open(s) {
                f.hits.push((r, a));
            }
            let system = matches!(a, Ask(Request::HardwareAcceleration(_)));
            let toggle_row = system
                || matches!(
                    a,
                    Theme
                        | Scenery
                        | BookmarksBar
                        | Ask(Request::Enable(..)
                            | Request::Pin(..)
                            | Request::BlockThirdParty(_)
                            | Request::AskDownload(_))
                );
            let tx = x + if w < 360. { 44. } else { 60. };
            let sym_x = x + if w < 360. { 23. } else { 31. };
            let sym_y = y + (step - 3.) / 2.;
            if let (Screen::Extensions, Open(Screen::Details(id))) = (s, a) {
                let color = [0x1967d2, 0x13765b, 0x8b53cc, 0xd45327][id as usize % 4];
                f.fill(Rect(sym_x - 17., sym_y - 17., 34., 34.), 10., color);
                f.text(
                    Rect(sym_x - 17., sym_y - 17., 34., 34.),
                    &name.chars().take(1).collect::<String>(),
                    18.,
                    0xffffff,
                    true,
                    true,
                );
            } else {
                let (hue, bg) = match a {
                    Theme | Open(Screen::Search) | Ask(Request::SetProvider(_)) => {
                        (0x365dac, 0xe9effe)
                    }
                    Scenery | Open(Screen::Privacy) | Ask(Request::BlockThirdParty(_)) => {
                        (0x08765d, 0xdef5ed)
                    }
                    BookmarksBar | Bookmarks | Visit(_, true) => (0x91610d, 0xfff1d8),
                    Extensions | Ask(Request::Pin(..) | Request::Enable(..)) => {
                        (0x7745b2, 0xf1e8ff)
                    }
                    Open(Screen::Clear | Screen::Remove(_))
                    | Ask(Request::Uninstall(_) | Request::ClearHistory) => (0xbd3539, 0xffe8e8),
                    _ => (0x226687, 0xe3f2f9),
                };
                f.fill(
                    Rect(sym_x - 17., sym_y - 17., 34., 34.),
                    11.,
                    if self.dark { 0x364355 } else { bg },
                );
                f.symbol(sym_x, sym_y, a, if self.dark { 0xcae1ff } else { hue });
            }
            let tw = width
                - (tx - x)
                - if extra.is_some() {
                    86.
                } else if toggle_row {
                    68.
                } else {
                    44.
                };
            let two = step > 50. && (system || (!toggle_row && !detail.is_empty()));
            let detail = if system {
                "Hardware acceleration".to_owned()
            } else {
                detail
            };
            f.text(
                Rect(
                    tx,
                    y + if two { 9. } else { 0. },
                    tw,
                    if two { 26. } else { step - 3. },
                ),
                if w < 375. {
                    match name.as_str() {
                        "Ask where to save files" => "Ask before saving",
                        "Landscape on new tabs" => "New tab background",
                        "Show bookmarks bar" => "Bookmarks bar",
                        "Block third-party cookies" => "Third-party blocking",
                        "Privacy and security" => "Privacy & security",
                        "Clear browsing history" => "Clear history",
                        _ => &name,
                    }
                } else {
                    &name
                },
                if w < 360. { 13. } else { 15. },
                if matches!(a, Ask(Request::Uninstall(_) | Request::ClearHistory)) {
                    if self.dark {
                        0xffa6aa
                    } else {
                        0xb3261e
                    }
                } else {
                    ink
                },
                true,
                false,
            );
            if two {
                f.text(
                    Rect(tx, y + 34., tw, 24.),
                    &detail,
                    13.,
                    muted,
                    false,
                    false,
                )
            }
            let end = Rect(x + width - 82., y, 78., step - 3.);
            if toggle_row || matches!(extra, Some(("On" | "Off", _))) {
                let on = if system {
                    p.hardware_acceleration
                } else if let Some((val, act)) = extra {
                    f.hits.push((end, act));
                    val == "On"
                } else {
                    detail == "On"
                };
                let xx = x + width - 60.;
                let yy = y + step / 2. - 13.;
                f.fill(
                    Rect(xx, yy, 42., 24.),
                    12.,
                    if on { 0x0b57d0 } else { 0x838993 },
                );
                f.fill(
                    Rect(xx + if on { 21. } else { 3. }, yy + 3., 18., 18.),
                    9.,
                    0xffffff,
                );
            } else if let Some((label, act)) = extra {
                f.text(end, label, 13., accent, true, true);
                f.hits.push((end, act))
            } else if let Ask(
                req @ (Request::SetProvider(_)
                | Request::SetLanguage(_)
                | Request::RestoreSession(_)
                | Request::SetFontSize(_)),
            ) = a
            {
                let selected = match req {
                    Request::SetProvider(v) => v == p.search_provider,
                    Request::SetLanguage(v) => {
                        v == p.language || (v == "System default" && p.language.is_empty())
                    }
                    Request::RestoreSession(v) => v == p.restore_session,
                    Request::SetFontSize(v) => v == if p.font_size == 0 { 16 } else { p.font_size },
                    _ => false,
                };
                let x = x + width - 32.;
                let y = y + step / 2.;
                f.fill(
                    Rect(x - 10., y - 10., 20., 20.),
                    10.,
                    if selected { accent } else { muted },
                );
                f.fill(Rect(x - 8., y - 8., 16., 16.), 8., panel);
                if selected {
                    f.fill(Rect(x - 5., y - 5., 10., 10.), 5., accent);
                }
            } else if a != Open(s) && !matches!(a, Open(Screen::Details(_))) {
                f.path(
                    x + width - 30.,
                    y + step / 2.,
                    1.,
                    &[(-3., -5.), (2., 0.), (-3., 5.)],
                    muted,
                    1.8,
                );
            }
        }
        if total > cap && width > 315. {
            f.text(
                Rect(x + width - 120., h - 44., 120., 44.),
                &format!("{}–{} of {}", off + 1, (off + cap).min(total), total),
                13.,
                muted,
                false,
                true,
            );
        }
        for (shown, dx, text, act) in [
            (off > 0, 0., "Previous", Less(cap)),
            (off + cap < total, 110., "Next", More(cap)),
        ] {
            if shown {
                let r = Rect(x + dx, h - 44., 100., 44.);
                f.text(r, text, 14., accent, true, true);
                f.hits.push((r, act));
            }
        }
    }
}

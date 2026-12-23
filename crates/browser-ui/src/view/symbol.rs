//! Resolution-independent symbols on a 24-unit grid. This layer never registers input.
use super::*;
use std::f32::consts::TAU;
pub(super) fn arc(cx: f32, cy: f32, r: f32, start: f32, end: f32) -> Vec<(f32, f32)> {
    (0..=32)
        .map(|i| {
            let a = TAU * (start + (end - start) * i as f32 / 32.);
            (cx + r * a.cos(), cy + r * a.sin())
        })
        .collect()
}
impl Frame {
    pub(super) fn symbol(&mut self, x: f32, y: f32, a: Action, c: Color) {
        use Request::*;
        let mut line = |points: &[(f32, f32)]| self.path(x, y, 0.91, points, c, 1.75);
        match a {
            Settings | Open(Screen::Settings) => {
                let gear: Vec<_> = (0..=32)
                    .map(|i| {
                        let a = (i as f32 - 0.5) * TAU / 32.;
                        let d = if i % 4 < 2 { 11. } else { 8.5 };
                        (d * a.cos(), d * a.sin())
                    })
                    .collect();
                line(&gear);
                line(&arc(0., 0., 3.6, 0., 1.));
            }
            Open(Screen::Privacy) | Ask(BlockThirdParty(_)) | Open(Screen::Details(_)) => {
                line(&[
                    (0., -11.),
                    (9., -7.),
                    (8., 2.),
                    (6., 6.),
                    (0., 11.),
                    (-6., 6.),
                    (-8., 2.),
                    (-9., -7.),
                    (0., -11.),
                ]);
                line(&[(-4., 0.), (-1., 3.), (4., -3.)]);
            }
            History | Open(Screen::History) | Reopen => {
                line(&arc(0., 0., 9.5, 0.5, 1.4));
                line(&[(-10., -6.), (-10., 0.), (-4., 0.)]);
                line(&[(0., -5.), (0., 0.), (4., 3.)]);
            }
            Bookmarks | Open(Screen::Bookmarks) | Visit(_, true) => {
                line(&[
                    (-7., 10.),
                    (-7., -9.),
                    (7., -9.),
                    (7., 10.),
                    (0., 5.),
                    (-7., 10.),
                ]);
            }
            Visit(_, false) => self.symbol(x, y, History, c),
            Downloads | Open(Screen::Downloads) | Ask(OpenDownload(_)) => {
                line(&[(0., -10.), (0., 4.), (-5., -1.)]);
                line(&[(0., 4.), (5., -1.)]);
                line(&[(-9., 5.), (-9., 9.), (9., 9.), (9., 5.)]);
            }
            Ask(AskDownload(_)) => {
                line(&[
                    (-10., 8.),
                    (-10., -8.),
                    (-3., -8.),
                    (0., -5.),
                    (10., -5.),
                    (10., 8.),
                    (-10., 8.),
                ]);
            }
            Theme => line(&[
                (-2., -10.),
                (-4., -6.),
                (-4., -2.),
                (-2., 2.),
                (2., 4.),
                (6., 4.),
                (10., 2.),
                (8., 6.),
                (5., 9.),
                (0., 10.),
                (-5., 9.),
                (-9., 5.),
                (-10., 0.),
                (-9., -4.),
                (-6., -8.),
                (-2., -10.),
            ]),
            Scenery => {
                line(&[(-10., -8.), (10., -8.), (10., 8.), (-10., 8.), (-10., -8.)]);
                line(&[(-10., 6.), (-4., 0.), (0., 4.), (4., -1.), (10., 5.)]);
                line(&arc(-4., -4., 1.2, 0., 1.));
            }
            BookmarksBar => {
                line(&[(-10., -8.), (10., -8.), (10., 8.), (-10., 8.), (-10., -8.)]);
                line(&[(-10., -3.), (10., -3.)]);
                line(&[(-6., 0.), (-2., 0.)]);
                line(&[(2., 0.), (6., 0.)]);
            }
            Open(Screen::Clear | Screen::Remove(_)) | Ask(Uninstall(_) | ClearHistory) => {
                line(&[(-9., -6.), (9., -6.)]);
                line(&[(-4., -6.), (-3., -9.), (3., -9.), (4., -6.)]);
                line(&[(-7., -6.), (-6., 10.), (6., 10.), (7., -6.)]);
                line(&[(-2., -2.), (-2., 6.)]);
                line(&[(2., -2.), (2., 6.)]);
            }
            Ask(Pin(..)) => {
                line(&[
                    (-6., -9.),
                    (6., -9.),
                    (4., -7.),
                    (4., 0.),
                    (8., 4.),
                    (-8., 4.),
                    (-4., 0.),
                    (-4., -7.),
                    (-6., -9.),
                ]);
                line(&[(0., 4.), (0., 11.)]);
            }
            Ask(Enable(..)) => {
                line(&arc(0., 1., 8.5, -0.15, 0.65));
                line(&[(0., -10.), (0., 0.)]);
            }
            Ask(NewWindow | MakeDefault) => {
                line(&[(-10., 8.), (-10., -8.), (10., -8.), (10., 8.), (-10., 8.)]);
                line(&[(-10., -3.), (10., -3.)])
            }
            Open(Screen::Startup) | Ask(RestoreSession(_)) => {
                line(&arc(0., 1., 8.5, -0.15, 0.65));
                line(&[(0., -10.), (0., 0.)]);
            }
            Open(Screen::Accessibility) | Ask(SetFontSize(_)) => {
                line(&[(-10., -8.), (4., -8.)]);
                line(&[(-3., -8.), (-3., 9.)]);
                line(&[(2., -1.), (11., -1.)]);
                line(&[(6.5, -1.), (6.5, 9.)]);
            }
            Ask(HardwareAcceleration(_)) => {
                line(&[(-10., -8.), (10., -8.), (10., 5.), (-10., 5.), (-10., -8.)]);
                line(&[(0., 5.), (0., 9.)]);
                line(&[(-5., 9.), (5., 9.)]);
            }
            Ask(NewPrivateWindow) => {
                line(&[(-7., -2.), (-4., -9.), (4., -9.), (7., -2.)]);
                line(&[(-11., -2.), (11., -2.)]);
                line(&arc(-5., 5., 3.5, 0., 1.));
                line(&arc(5., 5., 3.5, 0., 1.));
                line(&[(-1.5, 5.), (1.5, 5.)]);
            }
            Ask(Print(_)) => {
                line(&[(-6., -5.), (-6., -10.), (6., -10.), (6., -5.)]);
                line(&[
                    (-6., 5.),
                    (-10., 5.),
                    (-10., -5.),
                    (10., -5.),
                    (10., 5.),
                    (6., 5.),
                ]);
                line(&[(-6., 2.), (6., 2.), (6., 10.), (-6., 10.), (-6., 2.)]);
            }
            Tabs => {
                line(&[(-6., -6.), (9., -6.), (9., 9.), (-6., 9.), (-6., -6.)]);
                line(&[(-10., 5.), (-10., -10.), (5., -10.)]);
            }
            Open(Screen::Languages) | Ask(SetProvider(_) | SetLanguage(_)) => {
                line(&arc(0., 0., 10., 0., 1.));
                line(&[(-10., 0.), (10., 0.)]);
                line(&[
                    (0., -10.),
                    (-4., -5.),
                    (-4., 5.),
                    (0., 10.),
                    (4., 5.),
                    (4., -5.),
                    (0., -10.),
                ]);
            }
            _ => {
                let icon = match a {
                    Ask(Find(_)) | Open(Screen::Search) => Address,
                    Open(Screen::Extensions) | Ask(Launch(_)) => Extensions,
                    Ask(ChooseExtension) => New,
                    Dismiss => Back,
                    _ => a,
                };
                self.icon(Rect(x - 12., y - 12., 24., 24.), icon, c);
                self.hits.pop();
            }
        }
    }
}

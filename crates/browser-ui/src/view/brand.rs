use super::*;
impl Frame {
    pub(super) fn bird(&mut self, x: f32, y: f32, k: f32) {
        let mut dot = |a: f32, b: f32, r: f32, c| {
            self.fill(
                Rect(x + (a - r) * k, y + (b - r) * k, 2. * r * k, 2. * r * k),
                r * k,
                c,
            )
        };
        dot(-2., 0., 18., 0x17263d);
        dot(-5., 5., 13., 0x99604b);
        dot(0., -4., 15., 0x19263b);
        self.path(x, y, k, &[(9., -5.), (24., 0.), (10., 3.)], 0xffb525, 0.);
        self.path(
            x,
            y,
            k,
            &[(-7., -6.), (4., -10.), (11., -6.), (5., 0.), (-2., -1.)],
            0xffc32b,
            0.,
        );
        self.fill(
            Rect(x + 1. * k, y - 8. * k, 6. * k, 6. * k),
            3. * k,
            0x121b2b,
        );
        self.fill(Rect(x + 4. * k, y - 7. * k, 2. * k, 2. * k), k, 0xffffff);
        self.path(
            x,
            y,
            k,
            &[(-19., 0.), (-6., 8.), (-13., 12.), (-18., 8.)],
            0xfff8ec,
            0.,
        );
    }
    // The site label selects an original category symbol, never a downloaded logo.
    pub(super) fn site(&mut self, name: &str, x: f32, y: f32, k: f32, dark: bool) {
        if dark {
            let r = 15. * k;
            self.fill(Rect(x - r, y - r, 2. * r, 2. * r), r, 0xe9edf4);
        }
        let c = match name {
            "YouTube" => 0xb93750,
            "Gmail" => 0xbb4235,
            "Drive" => 0x9d6309,
            "Spotify" => 0x00765c,
            "Figma" => 0x7849ae,
            "Maps" => 0x14718d,
            "Wikipedia" => 0x245fa8,
            _ => 0x25354a,
        };
        let mut line = |pts: &[(f32, f32)]| self.path(x, y, k, pts, c, 2.05 * k);
        match name {
            "YouTube" => {
                line(&[(-6., -10.), (10., 0.), (-6., 10.), (-6., -10.)]);
            }
            "Gmail" => {
                line(&[(-10., -7.), (10., -7.), (10., 7.), (-10., 7.), (-10., -7.)]);
                line(&[(-10., -6.), (0., 1.), (10., -6.)]);
            }
            "Drive" => line(&[
                (-10., 8.),
                (-10., -8.),
                (-3., -8.),
                (0., -5.),
                (10., -5.),
                (10., 8.),
                (-10., 8.),
                (-10., -2.),
                (10., -2.),
            ]),
            "Spotify" => {
                line(&[(-4., 6.), (-4., -7.), (9., -10.), (9., 3.)]);
                for (u, v) in [(-7., 7.), (6., 4.)] {
                    self.fill(
                        Rect(x + (u - 3.5) * k, y + (v - 3.) * k, 7. * k, 6. * k),
                        3. * k,
                        c,
                    );
                }
            }
            "Figma" => {
                line(&[
                    (-10., 10.),
                    (-7., -3.),
                    (3., -7.),
                    (7., -3.),
                    (3., 7.),
                    (-10., 10.),
                    (-2., 2.),
                ]);
                line(&[(2., -8.), (5., -11.), (11., -5.), (8., -2.)]);
                line(&super::symbol::arc(-1., 1., 2., 0., 1.));
            }
            "Maps" => {
                line(&super::symbol::arc(0., -3., 7.5, 0.39, 1.11));
                line(&[(-5.8, 1.8), (0., 10.), (5.8, 1.8)]);
                line(&super::symbol::arc(0., -3., 2.4, 0., 1.));
            }
            "Wikipedia" => {
                line(&super::symbol::arc(0., 0., 10., 0., 1.));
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
            "GitHub" => {
                line(&[(-5., -6.), (-11., 0.), (-5., 6.)]);
                line(&[(5., -6.), (11., 0.), (5., 6.)]);
                line(&[(2., -9.), (-2., 9.)]);
            }
            "New tab" => self.bird(x, y, k * 0.62),
            _ => self.text(
                Rect(x - 12. * k, y - 12. * k, 24. * k, 24. * k),
                &name.chars().take(1).collect::<String>(),
                18. * k,
                c,
                true,
                true,
            ),
        }
    }
}

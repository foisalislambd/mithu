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
    // Original brand mark for a known site, drawn with the frame
    // primitives (nominative use on its own shortcut tile, like a
    // browser favicon). Unknown sites fall back to a letter.
    pub(super) fn site(&mut self, name: &str, x: f32, y: f32, k: f32, dark: bool) {
        if dark {
            let r = 15. * k;
            self.fill(Rect(x - r, y - r, 2. * r, 2. * r), r, 0xe9edf4);
        }
        macro_rules! disc {
            ($cx:expr, $cy:expr, $r:expr, $c:expr $(,)?) => {
                self.fill(
                    Rect(x + ($cx - $r) * k, y + ($cy - $r) * k, 2. * $r * k, 2. * $r * k),
                    $r * k,
                    $c,
                )
            };
        }
        macro_rules! poly {
            ($pts:expr, $c:expr $(,)?) => {
                self.path(x, y, k, $pts, $c, 0.)
            };
        }
        match name {
            "YouTube" => {
                self.fill(Rect(x - 12.5 * k, y - 8.5 * k, 25. * k, 17. * k), 5. * k, 0xff0000);
                poly!(&[(-3.5, -4.5), (-3.5, 4.5), (5., 0.)], 0xffffff);
            }
            "GitHub" => {
                disc!(0., 0., 12., 0x181717);
                poly!(&[(-6., -3.), (-7., -8.5), (-2.5, -5.5)], 0xffffff);
                poly!(&[(6., -3.), (7., -8.5), (2.5, -5.5)], 0xffffff);
                disc!(0., 0.5, 6.5, 0xffffff);
                poly!(&[(-4.5, 4.), (4.5, 4.), (3.5, 10.5), (-3.5, 10.5)], 0xffffff);
                disc!(-2.8, 0., 1.1, 0x181717);
                disc!(2.8, 0., 1.1, 0x181717);
            }
            "Gmail" => {
                self.fill(Rect(x - 11. * k, y - 7. * k, 4. * k, 15. * k), 0., 0x4285f4);
                self.fill(Rect(x + 7. * k, y - 7. * k, 4. * k, 6.5 * k), 0., 0xfbbc04);
                self.fill(Rect(x + 7. * k, y - 0.5 * k, 4. * k, 8.5 * k), 0., 0x34a853);
                poly!(
                    &[(-11., -8.), (0., 0.), (11., -8.), (11., -4.), (0., 4.), (-11., -4.)],
                    0xea4335,
                );
            }
            "Drive" => {
                poly!(&[(-4.5, -11.), (-11., 4.), (-7., 11.), (-0.5, -4.)], 0x34a853);
                poly!(&[(4.5, -11.), (11., 4.), (7., 11.), (0.5, -4.)], 0xfbbc04);
                poly!(&[(-7., 11.), (7., 11.), (11., 4.), (-3., 4.)], 0x4285f4);
            }
            "Spotify" => {
                disc!(0., 0., 12., 0x1db954);
                for (half, top, sag) in [(7.5, -5.5, 2.6), (6.5, -1.5, 2.2), (5.5, 2.5, 1.8)] {
                    let pts: Vec<(f32, f32)> = (0..=16)
                        .map(|i| {
                            let u = -1. + i as f32 / 8.;
                            (u * half, top + sag * u * u)
                        })
                        .collect();
                    self.path(x, y, k, &pts, 0x191414, 2.2 * k);
                }
            }
            "Figma" => {
                self.fill(Rect(x - 6.5 * k, y - 12. * k, 6.5 * k, 8. * k), 4. * k, 0xf24e1e);
                self.fill(Rect(x, y - 12. * k, 6.5 * k, 8. * k), 4. * k, 0xff7262);
                self.fill(Rect(x - 6.5 * k, y - 4. * k, 6.5 * k, 8. * k), 4. * k, 0xa259ff);
                disc!(3.25, 0., 4., 0x1abcfe);
                disc!(-2.5, 8., 4., 0x0fa958);
                self.fill(Rect(x - 6.5 * k, y + 4. * k, 6.5 * k, 4. * k), 0., 0x0fa958);
            }
            "Maps" => {
                let mut pin = super::symbol::arc(0., -3., 9.5, 0.5, 1.0);
                pin.push((0., 12.5));
                pin.extend(super::symbol::arc(0., -3., 9.5, 0.0, 0.5));
                poly!(&pin, 0xea4335);
                poly!(&[(-8.5, 1.), (-4.5, 9.), (-1.5, 3.5)], 0xfbbc04);
                poly!(&[(8.5, 1.), (4.5, 9.), (1.5, 3.5)], 0x34a853);
                disc!(0., -3., 4.8, 0xffffff);
                disc!(0., -3., 2.4, 0x4285f4);
            }
            "Wikipedia" => {
                disc!(0., 0., 12., 0xffffff);
                self.text(
                    Rect(x - 12. * k, y - 12. * k, 24. * k, 24. * k),
                    "W",
                    17. * k,
                    0x000000,
                    true,
                    true,
                );
            }
            "New tab" => self.bird(x, y, k * 0.62),
            _ => self.text(
                Rect(x - 12. * k, y - 12. * k, 24. * k, 24. * k),
                &name.chars().take(1).collect::<String>(),
                18. * k,
                0x25354a,
                true,
                true,
            ),
        }
    }
}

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
    // Original icon for a known site: the site's own icon file,
    // downloaded from its official domain and bundled in
    // `assets/shortcuts/` (nominative use on its own shortcut tile,
    // like a browser favicon). Unknown sites fall back to a letter.
    pub(super) fn site(&mut self, name: &str, x: f32, y: f32, k: f32, dark: bool) {
        if dark {
            let r = 15. * k;
            self.fill(Rect(x - r, y - r, 2. * r, 2. * r), r, 0xe9edf4);
        }
        let png: Option<&'static [u8]> = match name {
            "YouTube" => Some(include_bytes!("../../../../assets/shortcuts/youtube.png")),
            "GitHub" => Some(include_bytes!("../../../../assets/shortcuts/github.png")),
            "Gmail" => Some(include_bytes!("../../../../assets/shortcuts/gmail.png")),
            "Drive" => Some(include_bytes!("../../../../assets/shortcuts/drive.png")),
            "Spotify" => Some(include_bytes!("../../../../assets/shortcuts/spotify.png")),
            "Figma" => Some(include_bytes!("../../../../assets/shortcuts/figma.png")),
            "Maps" => Some(include_bytes!("../../../../assets/shortcuts/maps.png")),
            "Wikipedia" => Some(include_bytes!("../../../../assets/shortcuts/wikipedia.png")),
            _ => None,
        };
        if let Some(png) = png {
            let r = 13. * k;
            self.ops.push(Draw::Image(Rect(x - r, y - r, 2. * r, 2. * r), png));
        } else if name == "New tab" {
            self.bird(x, y, k * 0.62);
        } else {
            self.text(
                Rect(x - 12. * k, y - 12. * k, 24. * k, 24. * k),
                &name.chars().take(1).collect::<String>(),
                18. * k,
                0x25354a,
                true,
                true,
            );
        }
    }
}

//! Optional wallpaper geometry. Cache the painted result until resize or theme change.
pub fn ridges(w: i32, h: f64, mut emit: impl FnMut(usize, &[(f64, f64)])) {
    if w <= 0 || h <= 0. {
        return;
    }

    let mut seed = 37u32;
    let mut rand = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        seed as f64 / 4294967296.
    };
    let ridges = [
        [47, 52, 48, 56, 59, 64, 61, 65, 58, 52, 54, 43, 49],
        [55, 58, 62, 59, 66, 68, 67, 70, 63, 61, 55, 59, 52],
        [60, 64, 66, 70, 69, 73, 75, 72, 69, 67, 66, 61, 60],
        [66, 69, 73, 74, 77, 79, 78, 76, 74, 70, 71, 66, 62],
        [69, 72, 76, 79, 80, 82, 82, 81, 79, 77, 74, 72, 68],
        [76, 80, 83, 86, 87, 90, 90, 90, 84, 81, 80, 77, 74],
        [84, 88, 94, 98, 104, 110, 111, 110, 103, 97, 89, 86, 80],
    ];
    for (i, row) in ridges.iter().enumerate() {
        let mut noise = 0.;
        let mut points = vec![(0., h)];
        let mut line = |x, y| points.push((x, y));
        for x in 0..=w {
            let t = x as f64 * 12. / w as f64;
            let j = (t as usize).min(11);
            noise = noise * 0.958 + (rand() - 0.5) * if i < 3 { 2.7 } else { 1.1 };
            let y =
                (row[j] as f64 + (row[j + 1] - row[j]) as f64 * (t - j as f64)) * h / 100. + noise;
            let y = if w < 740 {
                h * 0.73 + (y - h * 0.68) * 0.78
            } else {
                y
            };
            let y = y + noise * (-0.55);
            let x = x as f64;
            line(x, y);
            if i >= 3 && x as usize % 3 == 0 {
                let height = (rand() * 0.85 + 0.15)
                    * [0., 0., 0., 5., 11., 28., 85.][i]
                    * (h / 540.).min(1.);
                line(x - 0.14 * height, y);
                for k in (1..=5).rev() {
                    let d = k as f64 * height / 5.;
                    line(x - 0.15 * d, y - height + d);
                    line(x - 0.06 * d, y - height + d * 0.85);
                }
                line(x, y - height);
                for k in 1..=5 {
                    let d = k as f64 * height / 5.;
                    line(x + 0.06 * d, y - height + d * 0.85);
                    line(x + 0.15 * d, y - height + d);
                }
                line(x, y);
            }
        }
        line(w as f64, h);
        emit(i, &points);
    }
}

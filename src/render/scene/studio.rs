//! Resolution-independent backgrounds. Each colour field is sampled in canvas
//! coordinates so previews, portrait layouts and full-size exports stay aligned.
use crate::config::Wallpaper;
use image::{Rgba, RgbaImage};

type Rgb = [f32; 3];

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0., 1.);
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

fn soft(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn glow(x: f32, y: f32) -> f32 {
    soft(1. - (x * x + y * y))
}

fn paper(x: f32, y: f32, aspect: f32, edge: f32) -> Rgb {
    let mut c = mix([253., 246., 226.], [236., 211., 179.], x * y);
    let sun = ((x - 0.762) * aspect.max(1.)).hypot((y - 0.375) / aspect.min(1.));
    c = mix(
        c,
        mix([222., 91., 51.], [251., 167., 99.], (y - 0.2) * 3.),
        0.5 + (0.18 - sun) / edge,
    );
    for (i, tint) in [
        [227., 188., 151.],
        [202., 142., 104.],
        [173., 101., 70.],
        [119., 75., 59.],
    ]
    .into_iter()
    .enumerate()
    {
        let f = i as f32;
        let ridge = 0.8 + 0.113 * f - 0.24 * x
            + 0.065 * (x * 7. + f * 1.96).sin()
            + 0.018 * (x * 15. + f * 2.9).cos();
        c = mix(
            c,
            tint,
            (0.5 + (y - ridge) / edge).clamp(0., 1.) * soft((x + 0.55 * y - 0.68) * 2.),
        );
    }
    c
}

fn mint(x: f32, y: f32) -> Rgb {
    let mut c = mix([234., 249., 220.], [174., 224., 210.], 0.5 * x + 0.45 * y);
    c = mix(c, [252., 239., 176.], glow((x - 0.17) * 2.2, y * 1.7));
    for (i, tint) in [[122., 204., 172.], [68., 171., 162.], [34., 122., 123.]]
        .into_iter()
        .enumerate()
    {
        let f = i as f32;
        let arc = (y - 0.9 - f * 0.1 + 0.21 * (x * 4.3 + 0.8 * f + 0.6).cos()) * 7.;
        c = mix(c, tint, soft(arc + 0.45) * 0.75);
    }
    c
}

fn indigo(x: f32, y: f32, edge: f32) -> Rgb {
    let mut c = mix(
        [15., 22., 63.],
        [62., 45., 150.],
        (0.5 + x - y * 0.78).clamp(0., 1.),
    );
    c = mix(
        c,
        [92., 104., 255.],
        glow((x - 0.77) * 1.8, (y - 0.48) * 1.5),
    );
    for (i, tint) in [[142., 143., 255.], [48., 183., 248.], [152., 92., 242.]]
        .into_iter()
        .enumerate()
    {
        let f = i as f32;
        let arc = y - 0.64 - 0.12 * f + 0.58 * (x * 3.1 - 1.84 + 0.27 * f).sin();
        let edge_light = (0.5 + arc / edge).clamp(0., 1.);
        let shine = glow(arc * 4.7, 0.35 * x) * 0.65 + 0.28 * glow(arc * 27., 0.);
        c = mix(c, [13., 23., 78.], edge_light * 0.73);
        c = mix(c, tint, shine * edge_light);
    }
    c
}

fn dawn(x: f32, y: f32) -> Rgb {
    let mut c = mix([168., 202., 250.], [245., 220., 249.], y);
    c = mix(
        c,
        [255., 239., 201.],
        glow((x - 0.29) * 1.52, (y - 0.31) * 1.5),
    );
    c = mix(
        c,
        [255., 166., 145.],
        glow((x - 0.59) * 2.4, (y - 0.99) * 1.84),
    );
    mix(
        c,
        [142., 127., 232.],
        glow((x - 1.06) * 2., (y - 0.82) * 1.68),
    )
}

pub(super) fn paint(kind: &Wallpaper, width: u32, height: u32) -> RgbaImage {
    let aspect = width as f32 / height as f32;
    let edge = 1. / width.min(height) as f32;
    RgbaImage::from_fn(width, height, |i, j| {
        let x = (i as f32 + 0.5) / width as f32;
        let y = (j as f32 + 0.5) / height as f32;
        let color = match kind {
            Wallpaper::Paper => paper(x, y, aspect, edge),
            Wallpaper::Mint => mint(x, y),
            Wallpaper::Indigo => indigo(x, y, edge),
            Wallpaper::Dawn => dawn(x, y),
            _ => unreachable!(),
        };
        // Subtle dithering keeps long gradients smooth on an 8-bit desktop.
        let n = i.wrapping_mul(1664525) ^ j.wrapping_mul(1013904223);
        let noise = ((n ^ (n >> 16)).wrapping_mul(2246822519) >> 24) as f32 / 85. - 1.;
        let [r, g, b] = color.map(|value| (value + noise) as u8);
        Rgba([r, g, b, 255])
    })
}

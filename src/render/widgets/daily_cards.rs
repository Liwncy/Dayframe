use super::{Card, Ink, WHITE};
use crate::data::{
    daily::DailyText,
    weather::{Conditions, Report},
};
use tiny_skia::{FillRule, Paint, PathBuilder, PixmapMut, Transform};

impl Card<'_> {
    fn disc(&mut self, x: f32, y: f32, r: f32, ink: Ink) {
        self.shape([x - r, y - r, 2. * r, 2. * r], r, ink, None);
    }

    fn moon(&mut self, x: f32, y: f32, r: f32) {
        let mut path = PathBuilder::new();
        path.move_to(x + r * 0.16, y - r);
        path.cubic_to(
            x - r * 1.38,
            y - r * 1.06,
            x - r * 1.32,
            y + r * 1.23,
            x + r * 0.22,
            y + r,
        );
        path.quad_to(x + r * 0.89, y + r * 0.91, x + r * 1.04, y + r * 0.24);
        path.cubic_to(
            x + r * 0.22,
            y + r * 0.66,
            x - r * 0.36,
            y - r * 0.34,
            x + r * 0.16,
            y - r,
        );
        path.close();
        let (w, h) = self.canvas.dimensions();
        if let (Some(mut pix), Some(path)) = (
            PixmapMut::from_bytes(self.canvas.as_mut(), w, h),
            path.finish(),
        ) {
            let mut paint = Paint::default();
            paint.set_color_rgba8(255, 222, 159, 255);
            pix.fill_path(
                &path,
                &paint,
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
        self.disc(x + r * 0.56, y - r * 0.42, r * 0.14, WHITE);
        self.disc(x + r, y - r * 0.83, r * 0.08, WHITE);
    }

    fn weather_icon(&mut self, x: f32, y: f32, r: f32, v: &Conditions) {
        if v.code < 3 {
            let offset = if v.code == 0 { 0. } else { r * 0.32 };
            let r = if v.code == 0 { r } else { r * 0.7 };
            let (x, y) = (x + offset, y - offset);
            if v.daytime {
                let sun = [255, 204, 106, 255];
                self.disc(x, y, r * 0.64, sun);
                for i in 0..8 {
                    let (s, c) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                    self.disc(x + c * r * 0.98, y + s * r * 0.98, r * 0.105, sun);
                }
            } else {
                self.moon(x, y, r);
            }
        }
        if v.code > 0 {
            let y = y + if v.code <= 2 { r * 0.38 } else { -r * 0.12 };
            let cloud = [220, 232, 255, 255];
            self.disc(x - r * 0.45, y, r * 0.46, cloud);
            self.disc(x + r * 0.51, y, r * 0.48, cloud);
            self.disc(x, y - r * 0.34, r * 0.59, cloud);
            self.shape(
                [x - r * 0.52, y - r * 0.18, r * 1.15, r * 0.64],
                r * 0.2,
                cloud,
                None,
            );
            if v.code >= 51 {
                let snow = matches!(v.code, 71..=77 | 85 | 86);
                for i in -1..=1 {
                    let x = x + r * i as f32 * 0.48;
                    if snow {
                        self.disc(x, y + r * 0.84, r * 0.115, WHITE);
                    } else {
                        self.shape(
                            [x - r * 0.08, y + r * 0.67, r * 0.16, r * 0.38],
                            r * 0.08,
                            [124, 202, 255, 255],
                            None,
                        );
                    }
                }
            }
        }
    }

    pub(super) fn weather(&mut self, name: &str, report: Option<&Report>) {
        let (w, h) = (self.w, self.h);
        let u = (w / 2.6).min(h);
        let x = w * 0.075;
        let Some(Report::Ready(v)) = report else {
            self.label(name, x, h * 0.28, u * 0.19, w * 0.85, self.muted);
            self.fit_label(
                if matches!(report, Some(Report::OnApply)) {
                    "应用后更新天气"
                } else if report.is_none() {
                    "正在更新天气…"
                } else {
                    "天气暂不可用"
                },
                x,
                h * 0.67,
                u * 0.24,
                w * 0.86,
                self.text,
            );
            return;
        };
        self.weather_icon(w * 0.825, h * 0.39, u * 0.203, v);
        let heading = format!("{name} · {}", v.summary());
        // Keep long city names legible. Only the name may be abbreviated.
        let size = self.fit_size(&heading, u * 0.19, w * 0.65).max(u * 0.14);
        let suffix = format!(" · {}", v.summary());
        let city_width = self
            .measure(name, size)
            .min(w * 0.65 - self.measure(&suffix, size));
        self.label(name, x, h * 0.22, size, city_width, self.text);
        self.label(
            &suffix,
            x + city_width,
            h * 0.22,
            size,
            w * 0.65 - city_width + 1.,
            self.text,
        );
        let degrees = format!("{}°", v.temperature);
        let size = self.fit_size(&degrees, u * 0.425, w * 0.31);
        self.label(&degrees, x, h * 0.56, size, w * 0.31, self.text);
        let after = x + self.measure(&degrees, size) + u * 0.07;
        self.fit_label(
            &format!("{}° / {}°", v.low, v.high),
            after,
            h * 0.6,
            u * 0.18,
            w * 0.73 - after,
            self.accent,
        );
        let time = if v.stale {
            format!("缓存  {}", v.time.format("%m-%d %H:%M"))
        } else {
            format!("{} 更新", v.time.format("%H:%M"))
        };
        let source = "Open-Meteo";
        let source_size = self.fit_size(source, u * 0.14, w * 0.37);
        let source_width = self.measure(source, source_size);
        let source_x = w * 0.95 - source_width;
        self.fit_label(
            &time,
            x,
            h * 0.852,
            u * 0.147,
            source_x - x - w * 0.03,
            if v.stale {
                [255, 201, 128, 255]
            } else {
                self.muted
            },
        );
        self.label(
            source,
            source_x,
            h * 0.852,
            source_size,
            source_width,
            self.muted,
        );
    }

    pub(super) fn almanac(&mut self, info: DailyText, moon: bool) {
        let (w, h) = (self.w, self.h);
        let u = (w / 2.65).min(h);
        let x = w * 0.075;
        let heading = info.heading.replace("   ·   ", " · ");
        self.fit_label(&heading, x, h * 0.278, u * 0.181, w * 0.69, self.muted);
        let size = if moon { u * 0.315 } else { u * 0.277 };
        self.fit_label(&info.value, x, h * 0.658, size, w * 0.69, self.text);
        let (cx, cy, r) = (w * 0.845, h * 0.58, u * 0.17);
        if moon {
            self.moon(cx, cy, r);
        } else {
            let ink = [255, 164, 141, 255];
            self.shape(
                [cx - r * 0.92, cy - r * 0.83, r * 1.84, r * 1.7],
                r * 0.27,
                [0; 4],
                Some((ink, r * 0.128)),
            );
            self.shape(
                [cx - r * 0.92, cy - r * 0.38, r * 1.84, r * 0.129],
                0.,
                ink,
                None,
            );
            for i in [-1., 1.] {
                self.shape(
                    [
                        cx + i * r * 0.5 - r * 0.072,
                        cy - r * 1.13,
                        r * 0.144,
                        r * 0.59,
                    ],
                    r * 0.07,
                    ink,
                    None,
                );
            }
            for i in [-1., 0., 1.] {
                self.disc(cx + i * r * 0.45, cy + r * 0.24, r * 0.106, ink);
            }
        }
    }

    pub(super) fn quote(&mut self, title: &str, text: &str) {
        let (w, h) = (self.w, self.h);
        let u = (w / 4.).min(h);
        let x = w * 0.058;
        let max = w - 2. * x;
        // Keep the decorative mark clear of the heading at large text sizes.
        let mark_size = u * 0.52 / self.scale.max(1.);
        self.label(
            "“",
            x - u * 0.11,
            h * 0.34,
            mark_size,
            u * 0.62,
            self.accent,
        );
        self.label(
            title,
            x + u * 0.33,
            h * 0.26,
            u * 0.176,
            max - u * 0.33,
            self.accent,
        );
        let size = u * 0.244;
        let text: String = text.chars().take(256).collect();
        let width = self.measure(&text, size);
        if width <= max * 1.14 {
            self.label(
                &text,
                x,
                h * 0.647,
                size * (max / width.max(1.)).min(1.),
                max,
                self.text,
            );
        } else {
            let size = size * 0.81 / self.scale.clamp(1., 1.2);
            let mut split = 0;
            for (end, _) in text.char_indices().skip(1) {
                if self.measure(&text[..end], size) > max {
                    break;
                }
                split = end;
            }
            self.label(&text[..split], x, h * 0.514, size, max, self.text);
            self.label(&text[split..], x, h * 0.777, size, max, self.text);
        }
    }
}

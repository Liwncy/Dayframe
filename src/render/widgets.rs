mod custom;
mod daily_cards;
#[cfg(test)]
mod tests;
use super::fonts::Faces;
use ab_glyph::FontArc;
use chrono::{Datelike, NaiveDate};
use image::RgbaImage;
use tiny_skia::{FillRule, Paint, PathBuilder, PixmapMut, Stroke, Transform};

use super::model::RenderArea;
use crate::config::{Appearance, CardStyle, SourceKind, WidgetSettings};
use crate::data::daily;

type Ink = [u8; 4];
const WHITE: Ink = [255, 255, 255, 255];

const DARK: Ink = [20, 25, 44, 255];

struct Card<'a> {
    canvas: &'a mut RgbaImage,
    font: Faces<'a>,
    scale: f32,
    text: Ink,
    muted: Ink,
    on_accent: Ink,
    accent: Ink,
    w: f32,
    h: f32,
}

fn opaque([r, g, b]: [u8; 3]) -> Ink {
    [r, g, b, 255]
}

fn contrast([r, g, b]: [u8; 3]) -> Ink {
    if 299 * r as u32 + 587 * g as u32 + 114 * b as u32 > 150000 {
        DARK
    } else {
        WHITE
    }
}

/// The nominal line height of the main text at 100%, in output pixels.
pub(crate) fn base_size(kind: SourceKind, settings: &WidgetSettings, w: f32, h: f32) -> f32 {
    match kind {
        SourceKind::Custom => settings.custom.as_deref().map_or(16., |def| {
            let scale = (w / def.width.max(1) as f32).min(h / def.height.max(1) as f32);
            def.elements
                .iter()
                .filter(|e| {
                    matches!(
                        e.kind,
                        crate::config::custom::Kind::Text | crate::config::custom::Kind::List
                    )
                })
                .map(|e| e.size)
                .max()
                .unwrap_or(36) as f32
                * scale
        }),
        SourceKind::Date => (w / 2.65).min(h) * 0.99,
        SourceKind::Calendar => w.min(h) * 0.074,
        SourceKind::Checklist => {
            let n = settings
                .text
                .lines()
                .filter(|s| !s.trim().is_empty())
                .take(8)
                .count()
                .max(1);
            (w.min(h * 1.66) * 0.073).min(h * 0.66 / n as f32 * 0.84)
        }
        SourceKind::Countdown => (w * 0.124).min(h * 0.39),
        SourceKind::Progress => (w * 0.085).min(h * 0.24),
        SourceKind::Weather => (w / 2.6).min(h) * 0.425,
        SourceKind::Lunar => (w / 2.65).min(h) * 0.315,
        SourceKind::Holiday => (w / 2.65).min(h) * 0.277,
        SourceKind::DailyQuote => (w / 4.).min(h) * 0.244,
        _ => {
            let n = if kind == SourceKind::FixedText {
                settings.text.lines().take(8).count().max(1)
            } else {
                1
            };
            (w * 0.099).min(h * 0.8 / (n as f32) * 0.85)
        }
    }
}

pub(crate) fn scale_limit(kind: SourceKind, settings: &WidgetSettings, h: f32, base: f32) -> f32 {
    match kind {
        SourceKind::Date => h * 1.065 / base,
        SourceKind::Weather => 1.16,
        SourceKind::Calendar => 1.27,
        SourceKind::Countdown
        | SourceKind::DailyQuote
        | SourceKind::Lunar
        | SourceKind::Holiday => 1.35,
        SourceKind::Checklist | SourceKind::Progress => 1.5,
        _ => h * 0.86 / (settings.text.lines().take(8).count().max(1) as f32 * base),
    }
}

fn rounded_path(rect: [f32; 4], r: f32) -> Option<tiny_skia::Path> {
    let [x, y, w, h] = rect;
    if w <= 0. || h <= 0. {
        return None;
    }
    let r = r.min(w * 0.5).min(h * 0.5);
    let mut p = PathBuilder::new();
    let b = y + h;
    let a = x + w;
    p.move_to(x + r, y);
    p.line_to(a - r, y);
    p.quad_to(a, y, a, y + r);
    p.line_to(a, b - r);
    p.quad_to(a, b, a - r, b);
    p.line_to(x + r, b);
    p.quad_to(x, b, x, b - r);
    p.line_to(x, y + r);
    p.quad_to(x, y, x + r, y);
    p.close();

    p.finish()
}

impl Card<'_> {
    fn panel(&mut self, style: &CardStyle, scale: f32) {
        let (w, h) = (self.w, self.h);
        let border = (w.min(h) * 0.005).max(1.);
        let rect = [border, border, w - 2. * border, h - 2. * border];
        let radius = (w * 0.07).min(h * 0.2);
        let [r, g, b] = style.panel_color;
        let alpha = (style.opacity as f32 * 2.55).round() as u8;
        if style.glass {
            // Only the background inside this card is filtered. Mask the blur
            // with the exact same rounded path that will receive the tint.
            let (width, height) = self.canvas.dimensions();
            if let (Some(path), Some(mut mask)) = (
                rounded_path(rect, radius),
                tiny_skia::Mask::new(width, height),
            ) {
                mask.fill_path(&path, FillRule::Winding, true, Transform::identity());
                let sigma = (style.blur_px as f32 * scale).clamp(1., w.min(h) * 0.35);
                let blur = image::imageops::fast_blur(self.canvas, sigma);
                for (i, ((pixel, soft), &coverage)) in self
                    .canvas
                    .pixels_mut()
                    .zip(blur.pixels())
                    .zip(mask.data())
                    .enumerate()
                {
                    if coverage == 0 {
                        continue;
                    }
                    let weight = coverage as u32;
                    let sheen = 20 * (height - i as u32 / width) / height;
                    for channel in 0..3 {
                        let light = (soft[channel] as u32 * (255 - sheen) + 255 * sheen) / 255;
                        pixel[channel] =
                            ((pixel[channel] as u32 * (255 - weight) + light * weight + 127) / 255)
                                as u8;
                    }
                }
            }
        }
        if alpha > 0 || style.glass {
            let edge = if style.glass { 78 } else { alpha / 4 };
            self.shape(
                rect,
                radius,
                [r, g, b, alpha],
                Some(([255, 255, 255, edge], border)),
            );
        }
    }
    fn shape(&mut self, rect: [f32; 4], r: f32, color: Ink, border: Option<(Ink, f32)>) {
        let Some(path) = rounded_path(rect, r) else {
            return;
        };
        let (width, height) = self.canvas.dimensions();
        let Some(mut pixmap) = PixmapMut::from_bytes(self.canvas.as_mut(), width, height) else {
            return;
        };
        let mut paint = Paint::default();
        paint.set_color_rgba8(color[0], color[1], color[2], color[3]);
        pixmap.fill_path(
            &path,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
        if let Some(([r, g, b, a], width)) = border {
            paint.set_color_rgba8(r, g, b, a);
            pixmap.stroke_path(
                &path,
                &paint,
                &Stroke {
                    width,
                    ..Stroke::default()
                },
                Transform::identity(),
                None,
            );
        }
    }

    // Align by the middle of a line box, and truncate at a character boundary.
    fn label(&mut self, s: &str, x: f32, y: f32, size: f32, max: f32, color: Ink) {
        let size = size * self.scale;
        if size < 2. || max < 2. {
            return;
        }
        let mut value: String = s.chars().take(256).collect();
        let width = |text: &str| self.font.width(text, size);
        if width(&value) > max {
            let room = max - width("…");
            let mut low = 0;
            let mut high = value.chars().count();
            while low < high {
                let mid = (low + high).div_ceil(2);
                if width(&value.chars().take(mid).collect::<String>()) <= room {
                    low = mid;
                } else {
                    high = mid - 1;
                }
            }
            value = value.chars().take(low).chain(['…']).collect();
        }
        self.font.paint(self.canvas, &value, [x, y], size, color);
    }

    fn measure(&self, text: &str, size: f32) -> f32 {
        self.font.width(text, size * self.scale)
    }

    // Fixed, short details such as a date or attribution must stay complete.
    // Measure the same mixed-font runs we paint. Their integer widths can make
    // a single proportional estimate overshoot, especially with fallback glyphs.
    fn fit_size(&self, text: &str, size: f32, max: f32) -> f32 {
        if self.measure(text, size) <= max {
            return size;
        }
        let (mut lo, mut hi) = (0., size);
        for _ in 0..10 {
            let mid = (lo + hi) * 0.5;
            if self.measure(text, mid) <= max {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        lo
    }

    fn fit_label(&mut self, text: &str, x: f32, y: f32, size: f32, max: f32, ink: Ink) {
        self.label(text, x, y, self.fit_size(text, size, max), max, ink);
    }

    fn center(&mut self, text: &str, x: f32, y: f32, size: f32, color: Ink) {
        let w = self.measure(text, size);
        self.label(text, x - w / 2., y, size, w + 2., color);
    }

    fn date(&mut self, today: NaiveDate) {
        let (w, h) = (self.w, self.h);
        let u = (w / 2.65).min(h);
        let weekday = [
            "星期一",
            "星期二",
            "星期三",
            "星期四",
            "星期五",
            "星期六",
            "星期日",
        ][today.weekday().num_days_from_monday() as usize];
        let line = format!(
            "{}    /    {}    /    {}",
            today.format("%B").to_string().to_uppercase(),
            today.year(),
            weekday
        );
        self.label(
            &today.format("%m.%d").to_string(),
            0.,
            h * 0.41,
            u * 0.99,
            w,
            self.text,
        );
        self.fit_label(
            &line,
            u * 0.045,
            h * 0.41 + u * 0.49,
            u * 0.148,
            w - u * 0.045,
            self.text,
        );
    }

    fn calendar(&mut self, today: NaiveDate, holidays: bool) {
        let (w, h) = (self.w, self.h);
        let unit = w.min(h);
        let dx = w * 0.88 / 7.;
        let first = today.with_day(1).unwrap().weekday().num_days_from_monday();
        let last = (28..=31)
            .rev()
            .find(|&d| today.with_day(d).is_some())
            .unwrap();
        let dy = h * 0.66 / (first + last).div_ceil(7) as f32;
        self.label(
            &format!("{} 年 {} 月", today.year(), today.month()),
            w * 0.077,
            h * 0.103,
            unit * 0.092,
            w * 0.88,
            self.text,
        );
        for (i, s) in ["一", "二", "三", "四", "五", "六", "日"]
            .iter()
            .enumerate()
        {
            self.center(
                s,
                w * 0.06 + dx * (i as f32 + 0.5),
                h * 0.225,
                unit * 0.063,
                if i < 5 { self.muted } else { self.accent },
            );
        }
        for day in 1..=last {
            let index = first + day - 1;
            let x = w * 0.06 + dx * ((index % 7) as f32 + 0.5);
            let y = h * 0.282 + dy * ((index / 7) as f32 + 0.5);
            let mut color = self.text;
            if day == today.day() {
                let r = dx.min(dy) * 0.49;
                self.shape([x - r, y - r, r * 2., r * 2.], r, self.accent, None);
                color = self.on_accent;
            }
            self.center(&day.to_string(), x, y, unit * 0.074, color);
            if holidays {
                let dot = match daily::status(today.with_day(day).unwrap()) {
                    daily::DayStatus::Off(_) => [104, 235, 184, 255],
                    daily::DayStatus::Makeup => [255, 165, 94, 255],
                    _ => continue,
                };
                let radius = unit * 0.010;
                self.shape(
                    [x + dx * 0.23, y - dy * 0.34, 2. * radius, 2. * radius],
                    radius,
                    dot,
                    Some((self.on_accent, radius * 0.25)),
                );
            }
        }
    }

    fn checklist(&mut self, title: &str, text: &str) {
        let (w, h) = (self.w, self.h);
        let u = w.min(h * 1.66);
        let lines: Vec<_> = text
            .lines()
            .filter(|s| !s.trim().is_empty())
            .take(8)
            .collect();
        let done = lines.iter().filter(|s| s.starts_with("[x]")).count();
        self.label(title, w * 0.075, h * 0.176, u * 0.086, w * 0.6, self.text);
        self.center(
            &format!("{done} / {}", lines.len()),
            w * 0.84,
            h * 0.176,
            u * 0.071,
            self.accent,
        );
        let step = h * 0.66 / lines.len().max(1) as f32;
        let size = (u * 0.073).min(step * 0.84 / self.scale.max(1.));
        for (i, line) in lines.iter().enumerate() {
            let y = h * 0.29 + step * (i as f32 + 0.5);
            let checked = line.starts_with("[x]");
            let x = w * 0.08;
            let r = size * self.scale * 0.32;
            self.shape(
                [x, y - r, r * 2., r * 2.],
                r * 0.5,
                if checked { self.accent } else { [0; 4] },
                Some((if checked { self.accent } else { self.muted }, size * 0.068)),
            );
            if checked {
                for (a, b) in [((0.36, 1.), (0.85, 1.5)), ((0.85, 1.5), (1.7, 0.52))] {
                    for n in 0..=(size as i32) {
                        let t = n as f32 / size;
                        let px = x + (a.0 + (b.0 - a.0) * t) * r;
                        let py = y - r + (a.1 + (b.1 - a.1) * t) * r;
                        let d = r * 0.14;
                        self.shape([px - d, py - d, d * 2., d * 2.], d, self.on_accent, None);
                    }
                }
            }
            let left = x + r * 3.7;
            self.label(
                line.trim_start_matches("[x]").trim(),
                left,
                y,
                size,
                w * 0.93 - left,
                if checked { self.muted } else { self.text },
            );
        }
    }

    fn progress(&mut self, title: &str, ratio: f32) {
        let (w, h) = (self.w, self.h);
        let size = (w * 0.085).min(h * 0.24);
        let percent = format!("{:.0}%", ratio * 100.);
        let width = self.measure(&percent, size);
        self.label(
            title,
            w * 0.075,
            h * 0.36,
            size,
            w * 0.79 - width,
            self.text,
        );
        self.label(
            &percent,
            w * 0.925 - width,
            h * 0.36,
            size,
            width + 1.,
            self.accent,
        );
        let bar = (w * 0.034).min(h * 0.1);
        for (fraction, color) in [(1., [255, 255, 255, 51]), (ratio, self.accent)] {
            self.shape(
                [w * 0.075, h * 0.68, w * 0.85 * fraction, bar],
                bar * 0.5,
                color,
                None,
            );
        }
    }
}

pub(super) fn draw(
    canvas: &mut RgbaImage,
    area: &RenderArea,
    kind: SourceKind,
    settings: &WidgetSettings,
    font: &FontArc,
    appearance: &Appearance,
    model: &super::model::RenderModel,
) {
    let today = model.today;
    let rect = area.rect;
    let (x, y) = (rect.x.round() as u32, rect.y.round() as u32);
    let width = (rect.width.round() as u32).min(canvas.width().saturating_sub(x));
    let height = (rect.height.round() as u32).min(canvas.height().saturating_sub(y));
    if width < 4 || height < 4 {
        return;
    }
    // A local surface clips all glyphs to this area, including tiny and narrow layouts.
    let mut surface = image::imageops::crop_imm(canvas, x, y, width, height).to_image();
    let (w, h) = (width as f32, height as f32);
    let style = settings.style.as_deref().unwrap_or(&appearance.style);
    let font = Faces::new(style.font.as_deref(), font);
    let base = base_size(kind, settings, w, h).max(1.);
    let desired = settings
        .font_px
        .map(|px| px as f32 * model.pixel_scale / base)
        .unwrap_or(style.font_scale as f32 / 100.);
    // Respect line spacing and reserve room for secondary labels and icons.
    let mut limit = scale_limit(kind, settings, h, base);
    if kind == SourceKind::Date {
        let digits = today.format("%m.%d").to_string();
        limit = limit.min(w * 0.99 / font.width(&digits, base).max(1.));
    }
    let text = opaque(style.text_color);
    let mut muted = text;
    for i in 0..3 {
        muted[i] = ((text[i] as u16 * 81 + style.panel_color[i] as u16 * 19) / 100) as u8;
    }
    let mut card = Card {
        canvas: &mut surface,
        font,
        scale: desired.min(limit),
        text,
        muted,
        accent: opaque(style.accent),
        on_accent: contrast(style.accent),
        w,
        h,
    };
    if settings.panel {
        card.panel(style, model.pixel_scale);
    }
    let title = &area.title;
    match kind {
        SourceKind::Custom => {
            if let Some(def) = settings.custom.as_deref() {
                let data = if def.api.is_some() {
                    model
                        .api
                        .primary
                        .get(&area.id)
                        .map(|v| v.as_ref())
                        .unwrap_or(&serde_json::Value::Null)
                } else {
                    &def.sample
                };
                let linked = if def.linked_api.is_some() {
                    model.api.linked.get(&area.id)
                } else {
                    model.api.primary.get(&def.linked_area)
                }
                .map(|v| v.as_ref());
                let fields = crate::data::fields::project(data, def.merge.as_ref(), linked, today);
                card.custom(def, &fields);
            }
        }
        SourceKind::Date => card.date(today),
        SourceKind::Calendar => card.calendar(today, settings.show_holidays),
        SourceKind::Lunar => card.almanac(daily::lunar(today, settings.show_zodiac), true),
        SourceKind::Holiday => card.almanac(daily::holiday(today), false),
        SourceKind::DailyQuote => card.quote(
            title,
            daily::quote(today, &settings.text, settings.quote_offset),
        ),
        SourceKind::Weather => {
            let place = settings.location.clone().unwrap_or_default();
            card.weather(&place.name, model.weather.get(&place));
        }
        SourceKind::Checklist => card.checklist(title, &settings.text),
        SourceKind::Progress => {
            let ratio = if settings.year_progress {
                today.ordinal() as f32
                    / today
                        .with_month(12)
                        .unwrap()
                        .with_day(31)
                        .unwrap()
                        .ordinal() as f32
            } else {
                settings.percent as f32 / 100.
            };
            card.progress(title, ratio.clamp(0., 1.));
        }
        SourceKind::Countdown => {
            let text = match settings
                .target_date
                .parse::<NaiveDate>()
                .map(|d| (d - today).num_days())
            {
                Ok(0) => "就是今天".to_owned(),
                Ok(days) if days < 0 => format!("已过 {} 天", -days),
                Ok(days) => format!("还有 {days} 天"),
                Err(_) => "请填写日期".to_owned(),
            };
            card.label(
                title,
                w * 0.08,
                h * 0.28,
                (w * 0.086).min(h * 0.25),
                w * 0.84,
                card.muted,
            );
            card.label(
                &text,
                w * 0.08,
                h * 0.65,
                (w * 0.124).min(h * 0.39),
                w * 0.84,
                card.accent,
            );
        }
        _ => {
            let text = if kind == SourceKind::FixedText && !settings.text.trim().is_empty() {
                &settings.text
            } else {
                title
            };
            let lines: Vec<_> = text.lines().take(8).collect();
            let step = h * 0.8 / lines.len().max(1) as f32;
            for (i, line) in lines.iter().enumerate() {
                card.label(
                    line,
                    0.075 * w,
                    h * 0.1 + step * (i as f32 + 0.5),
                    (w * 0.099).min(step * 0.85),
                    w * 0.85,
                    card.text,
                );
            }
        }
    }
    image::imageops::replace(canvas, &surface, x as i64, y as i64);
}

use super::{opaque, Card};
use crate::config::custom::{Definition, Kind};
use crate::layout::grid::PixelRect;
use crate::render::{fonts::local_path, image::draw_image, ImageFit};
use image::{ImageReader, RgbaImage};
use std::path::Path;

fn read_image(path: &Path) -> Option<RgbaImage> {
    if !local_path(path) {
        return None;
    }
    let meta = path.metadata().ok()?;
    if !meta.is_file() || meta.len() > 64 * 1024 * 1024 {
        return None;
    }
    let (w, h) = image::image_dimensions(path).ok()?;
    if w == 0 || h == 0 || w > 16384 || h > 16384 || u64::from(w) * u64::from(h) > 48_000_000 {
        return None;
    }
    let mut reader = ImageReader::open(path).ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(w);
    limits.max_image_height = Some(h);
    limits.max_alloc = Some(256 * 1024 * 1024);
    reader.limits(limits);
    Some(reader.decode().ok()?.into_rgba8())
}

impl Card<'_> {
    pub(super) fn custom(&mut self, def: &Definition, data: &serde_json::Value) {
        let factor = (self.w / def.width.max(1) as f32).min(self.h / def.height.max(1) as f32);
        let left = (self.w - def.width as f32 * factor) * 0.5;
        let top = (self.h - def.height as f32 * factor) * 0.5;
        for e in &def.elements {
            let r = e.rect;
            let x = left + r.x as f32 * factor;
            let y = top + r.y as f32 * factor;
            let w = r.w as f32 * factor;
            let h = r.h as f32 * factor;
            let color = e.color.map(opaque);
            match e.kind {
                Kind::Text | Kind::List => {
                    let lines = e.lines(data);
                    let line = h / lines.len().max(1) as f32;
                    let size = (e.size as f32 * factor).min(line / self.scale.max(0.01));
                    for (row, value) in lines.iter().enumerate() {
                        let center = y + (row as f32 + 0.5) * line;
                        let ink = color.unwrap_or(self.text);
                        if e.kind == Kind::List {
                            let dot = (line * 0.12).min(w * 0.08);
                            self.shape([x, center - dot * 0.5, dot, dot], dot, self.accent, None);
                            self.label(value, x + 2. * dot, center, size, w - 2. * dot, ink);
                        } else {
                            // Shrink short metrics before ellipsizing. Long titles
                            // stay legible even when the binding returns a paragraph.
                            let fitted = if value.chars().take(33).count() <= 32 {
                                self.fit_size(value, size, w).max(size * 0.75)
                            } else {
                                size
                            };
                            self.label(value, x, center, fitted, w, ink);
                        }
                    }
                }
                Kind::Progress => {
                    if let Some(ratio) = e.progress(data) {
                        let mut track = self.text;
                        track[3] = 48;
                        self.shape([x, y, w, h], h * 0.5, track, None);
                        if ratio > 0. {
                            self.shape(
                                [x, y, w * ratio, h],
                                h * 0.5,
                                color.unwrap_or(self.accent),
                                None,
                            );
                        }
                    }
                }
                Kind::Image => {
                    let remote = def
                        .api
                        .as_ref()
                        .filter(|_| {
                            crate::data::fields::resolve(data, &e.path)
                                .is_some_and(|v| v.is_string())
                        })
                        .and_then(|b| crate::data::api::image_path(b, &e.path))
                        .and_then(|path| read_image(&path));
                    if let Some(img) = remote.or_else(|| e.image.as_deref().and_then(read_image)) {
                        draw_image(
                            self.canvas,
                            &img,
                            PixelRect {
                                x,
                                y,
                                width: w,
                                height: h,
                            },
                            ImageFit::Fit,
                        );
                    } else {
                        self.fit_label("图片不可用", x, y + h * 0.5, h * 0.25, w, self.muted);
                    }
                }
            }
        }
    }
}

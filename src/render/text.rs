use std::fs;
use std::path::PathBuf;

use ab_glyph::{FontArc, PxScale};
use image::RgbaImage;
use imageproc::drawing::{draw_text_mut, text_size};

use crate::layout::grid::PixelRect;

use super::model::{FieldGroupComponent, ListComponent, TextAlign, TextComponent};

#[derive(Default)]
pub struct FontBook {
    pub(super) font: Option<FontArc>,
}

impl FontBook {
    pub fn system_default() -> Self {
        static FONT: std::sync::OnceLock<Option<FontArc>> = std::sync::OnceLock::new();
        let font = FONT
            .get_or_init(|| {
                font_candidates().into_iter().find_map(|path| {
                    fs::read(path)
                        .ok()
                        .and_then(|bytes| FontArc::try_from_vec(bytes).ok())
                })
            })
            .clone();
        Self { font }
    }

    pub fn draw_text(&self, canvas: &mut RgbaImage, rect: PixelRect, component: &TextComponent) {
        let Some(font) = &self.font else {
            return;
        };
        let scale = PxScale::from(component.font_size.max(1.0));
        let max_chars = (rect.width / component.font_size.max(8.0) * 1.7)
            .floor()
            .max(1.0) as usize;
        for (line_index, line) in wrap_text(&component.text, max_chars, component.max_lines.max(1))
            .iter()
            .enumerate()
        {
            let (text_width, _) = text_size(scale, font, line);
            let x = match component.align {
                TextAlign::Left => rect.x,
                TextAlign::Center => rect.x + (rect.width - text_width as f32) / 2.0,
                TextAlign::Right => rect.x + rect.width - text_width as f32,
            };
            draw_text_mut(
                canvas,
                component.color.to_rgba(),
                x.round() as i32,
                (rect.y + line_index as f32 * component.font_size * 1.35).round() as i32,
                scale,
                font,
                line,
            );
        }
    }

    pub fn draw_list(&self, canvas: &mut RgbaImage, rect: PixelRect, component: &ListComponent) {
        let items = component.items.iter().take(component.max_items.max(1));
        for (index, item) in items.enumerate() {
            let prefix = if component.bullet {
                format!("• {}", item)
            } else {
                item.clone()
            };
            self.draw_text(
                canvas,
                PixelRect {
                    y: rect.y + index as f32 * component.font_size * 1.4,
                    height: component.font_size * 1.4,
                    ..rect
                },
                &TextComponent {
                    text: prefix,
                    font_size: component.font_size,
                    color: component.color,
                    align: TextAlign::Left,
                    max_lines: 1,
                },
            );
        }
    }

    pub fn draw_field_group(
        &self,
        canvas: &mut RgbaImage,
        rect: PixelRect,
        component: &FieldGroupComponent,
    ) {
        for (index, field) in component.fields.iter().enumerate() {
            let y = rect.y + index as f32 * component.font_size * 1.5;
            self.draw_text(
                canvas,
                PixelRect {
                    y,
                    height: component.font_size * 1.5,
                    ..rect
                },
                &TextComponent {
                    text: format!("{}  {}", field.label, field.value),
                    font_size: component.font_size,
                    color: component.value_color,
                    align: TextAlign::Left,
                    max_lines: 1,
                },
            );
        }
    }
}

fn wrap_text(text: &str, max_chars: usize, max_lines: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    for character in text.chars() {
        current.push(character);
        if current.chars().count() >= max_chars {
            lines.push(std::mem::take(&mut current));
            if lines.len() == max_lines {
                return lines;
            }
        }
    }
    if !current.is_empty() && lines.len() < max_lines {
        lines.push(current);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

fn font_candidates() -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(windows_directory) = std::env::var("WINDIR") {
        let directory = PathBuf::from(windows_directory).join("Fonts");
        candidates.push(directory.join("msyh.ttc"));
        candidates.push(directory.join("Deng.ttf"));
        candidates.push(directory.join("simsun.ttc"));
        candidates.push(directory.join("segoeui.ttf"));
        candidates.push(directory.join("arial.ttf"));
    }
    candidates.push(PathBuf::from(
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ));
    candidates.push(PathBuf::from(
        "/usr/share/fonts/truetype/liberation2/LiberationSans-Regular.ttf",
    ));
    candidates
}

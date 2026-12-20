use image::RgbaImage;
use tiny_skia::{Color, Paint, Pixmap, Rect, Transform};

use crate::layout::grid::PixelRect;

use super::model::{RenderColor, RenderStyle};
use super::RenderError;

pub fn draw_panel(
    canvas: &mut RgbaImage,
    rect: PixelRect,
    style: &RenderStyle,
) -> Result<(), RenderError> {
    if rect.width <= 2.0 || rect.height <= 2.0 {
        return Ok(());
    }
    let width = canvas.width();
    let height = canvas.height();
    let mut pixmap = Pixmap::new(width, height).ok_or(RenderError::InvalidGeometry)?;
    pixmap.data_mut().copy_from_slice(canvas.as_raw());

    let shadow = Rect::from_xywh(rect.x + 6.0, rect.y + 8.0, rect.width, rect.height)
        .ok_or(RenderError::InvalidGeometry)?;
    fill_rect(&mut pixmap, shadow, RenderColor::new(0, 0, 0, 90), 1.0);

    let outer = Rect::from_xywh(rect.x, rect.y, rect.width, rect.height)
        .ok_or(RenderError::InvalidGeometry)?;
    fill_rect(&mut pixmap, outer, style.panel_border, 1.0);
    let inner = Rect::from_xywh(
        rect.x + 1.0,
        rect.y + 1.0,
        (rect.width - 2.0).max(1.0),
        (rect.height - 2.0).max(1.0),
    )
    .ok_or(RenderError::InvalidGeometry)?;
    fill_rect(&mut pixmap, inner, style.panel, style.panel_alpha);

    canvas.as_mut().copy_from_slice(pixmap.data());
    Ok(())
}

fn fill_rect(pixmap: &mut Pixmap, rect: Rect, color: RenderColor, alpha_multiplier: f32) {
    let alpha = (f32::from(color.alpha) * alpha_multiplier)
        .round()
        .clamp(0.0, 255.0) as u8;
    let mut paint = Paint::default();
    paint.set_color(Color::from_rgba8(color.red, color.green, color.blue, alpha));
    pixmap.fill_rect(rect, &paint, Transform::identity(), None);
}

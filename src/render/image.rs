use image::imageops::{self, FilterType};
use image::RgbaImage;

use crate::layout::grid::PixelRect;

use super::model::{Background, ImageComponent, ImageFit, RenderColor};

pub fn draw_background(canvas: &mut RgbaImage, background: &Background, fallback: RenderColor) {
    *canvas = RgbaImage::from_pixel(canvas.width(), canvas.height(), fallback.to_rgba());
    if let Background::Image { image, fit } = background {
        let rect = full_rect(canvas);
        draw_image(canvas, image, rect, *fit);
    }
}

pub fn draw_image_component(canvas: &mut RgbaImage, rect: PixelRect, component: &ImageComponent) {
    draw_image(canvas, &component.image, rect, component.fit);
}

pub fn draw_image(canvas: &mut RgbaImage, image: &RgbaImage, rect: PixelRect, fit: ImageFit) {
    if image.width() == 0 || image.height() == 0 || rect.width <= 0.0 || rect.height <= 0.0 {
        return;
    }
    let target_width = rect.width.round().max(1.0) as u32;
    let target_height = rect.height.round().max(1.0) as u32;
    let left = rect.x.round() as i64;
    let top = rect.y.round() as i64;

    match fit {
        ImageFit::Stretch => {
            let resized =
                imageops::resize(image, target_width, target_height, FilterType::Lanczos3);
            imageops::overlay(canvas, &resized, left, top);
        }
        ImageFit::Fit | ImageFit::Fill => {
            let scale_x = target_width as f32 / image.width() as f32;
            let scale_y = target_height as f32 / image.height() as f32;
            let scale = if fit == ImageFit::Fit {
                scale_x.min(scale_y)
            } else {
                scale_x.max(scale_y)
            };
            let width = (image.width() as f32 * scale).round().max(1.0) as u32;
            let height = (image.height() as f32 * scale).round().max(1.0) as u32;
            let resized = imageops::resize(image, width, height, FilterType::Lanczos3);
            if fit == ImageFit::Fit {
                let x = left + i64::from(target_width.saturating_sub(width)) / 2;
                let y = top + i64::from(target_height.saturating_sub(height)) / 2;
                imageops::overlay(canvas, &resized, x, y);
            } else {
                let crop_x = width.saturating_sub(target_width) / 2;
                let crop_y = height.saturating_sub(target_height) / 2;
                let cropped =
                    imageops::crop_imm(&resized, crop_x, crop_y, target_width, target_height)
                        .to_image();
                imageops::overlay(canvas, &cropped, left, top);
            }
        }
        ImageFit::Center => {
            let x = left + i64::from(target_width.saturating_sub(image.width())) / 2;
            let y = top + i64::from(target_height.saturating_sub(image.height())) / 2;
            imageops::overlay(canvas, image, x, y);
        }
        ImageFit::Tile => {
            let mut y = top;
            while y < top + i64::from(target_height) {
                let mut x = left;
                while x < left + i64::from(target_width) {
                    imageops::overlay(canvas, image, x, y);
                    x += i64::from(image.width());
                }
                y += i64::from(image.height());
            }
        }
    }
}

fn full_rect(canvas: &RgbaImage) -> PixelRect {
    PixelRect {
        x: 0.0,
        y: 0.0,
        width: canvas.width() as f32,
        height: canvas.height() as f32,
    }
}

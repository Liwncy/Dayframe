use super::RenderError;
use crate::config::{Resolution, Wallpaper};
use image::{imageops::FilterType, Rgba, RgbaImage};
mod studio;

/// Crop before resizing, so even a portrait photo on an ultrawide screen
/// only needs one output-sized allocation.
pub fn background(wallpaper: &Wallpaper, size: Resolution) -> Result<RgbaImage, RenderError> {
    let Resolution { width, height } = size;
    if width == 0 || height == 0 {
        return Err(RenderError::InvalidGeometry);
    }
    let source = match wallpaper {
        Wallpaper::Paper | Wallpaper::Mint | Wallpaper::Indigo | Wallpaper::Dawn => {
            return Ok(studio::paint(wallpaper, width, height))
        }
        Wallpaper::Solid => {
            return Ok(RgbaImage::from_pixel(
                width,
                height,
                Rgba([17, 21, 34, 255]),
            ))
        }
        Wallpaper::Lake => {
            image::load_from_memory(include_bytes!("../../assets/wallpapers/lake.png"))?
        }
        Wallpaper::Forest => {
            image::load_from_memory(include_bytes!("../../assets/wallpapers/forest.png"))?
        }
        Wallpaper::Dunes => {
            image::load_from_memory(include_bytes!("../../assets/wallpapers/dunes.png"))?
        }
        Wallpaper::File(path) => image::open(path)?,
    };
    let (w, h) = (source.width(), source.height());
    let scale = (w as f64 / width as f64).min(h as f64 / height as f64);
    let cw = ((width as f64 * scale).round() as u32).clamp(1, w);
    let ch = ((height as f64 * scale).round() as u32).clamp(1, h);
    let cropped = source.crop_imm((w - cw) / 2, (h - ch) / 2, cw, ch);
    let mut image = cropped
        .resize_exact(width, height, FilterType::Triangle)
        .into_rgba8();
    if let Wallpaper::File(_) = wallpaper {
        for p in image.pixels_mut() {
            if p[3] < 255 {
                let alpha = p[3] as u16;
                for c in &mut p.0[..3] {
                    *c = (*c as u16 * alpha / 255) as u8;
                }
                p[3] = 255;
            }
        }
    }
    Ok(image)
}

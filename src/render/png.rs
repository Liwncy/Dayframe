use std::fs;
use std::path::{Path, PathBuf};

use image::RgbaImage;
use imageproc::drawing::draw_filled_rect_mut;
use imageproc::rect::Rect;

use crate::layout::grid::PixelRect;

use super::image::{draw_background, draw_image_component};
use super::layout::component_rects;
use super::model::{ProgressComponent, RenderComponent, RenderModel, TextAlign, TextComponent};
use super::panel::draw_panel;
use super::text::FontBook;
use super::RenderError;
use crate::paths::app_data_dir;

pub fn render_to_image(model: &RenderModel) -> Result<RgbaImage, RenderError> {
    let canvas = if let Some(appearance) = &model.appearance {
        super::scene::background(&appearance.wallpaper, model.resolution)?
    } else {
        let mut canvas = RgbaImage::new(model.resolution.width, model.resolution.height);
        draw_background(&mut canvas, &model.background, model.style.background);
        canvas
    };
    render_over(model, canvas)
}

pub(crate) fn render_over(
    model: &RenderModel,
    mut canvas: RgbaImage,
) -> Result<RgbaImage, RenderError> {
    let appearance = model.appearance.clone().unwrap_or_default();
    if appearance.dim > 0 {
        let brightness = 100u16.saturating_sub(appearance.dim as u16);
        for p in canvas.pixels_mut() {
            for c in &mut p.0[..3] {
                *c = (*c as u16 * brightness / 100) as u8;
            }
        }
    }
    let fonts = FontBook::system_default();

    for area in model.enabled_areas() {
        if !area
            .components
            .iter()
            .any(|component| matches!(component, RenderComponent::Widget(..)))
        {
            draw_panel(&mut canvas, area.rect, &model.style)?;
        }
        let rects = component_rects(
            area.rect,
            &area.components,
            model.style.padding,
            model.style.gap,
        );
        for (component, rect) in area.components.iter().zip(rects) {
            match component {
                RenderComponent::Widget(kind, settings) => {
                    if let Some(font) = &fonts.font {
                        super::widgets::draw(
                            &mut canvas,
                            area,
                            *kind,
                            settings,
                            font,
                            &appearance,
                            model,
                        );
                    }
                }
                RenderComponent::Text(component) => fonts.draw_text(&mut canvas, rect, component),
                RenderComponent::List(component) => fonts.draw_list(&mut canvas, rect, component),
                RenderComponent::FieldGroup(component) => {
                    fonts.draw_field_group(&mut canvas, rect, component)
                }
                RenderComponent::Progress(component) => {
                    draw_progress(&mut canvas, rect, component, &fonts)
                }
                RenderComponent::Image(component) => {
                    draw_image_component(&mut canvas, rect, component)
                }
            }
        }
    }

    Ok(canvas)
}

pub fn render_to_path(model: &RenderModel, path: impl AsRef<Path>) -> Result<PathBuf, RenderError> {
    let path = path.as_ref();
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|source| RenderError::Io {
        path: parent.to_path_buf(),
        source,
    })?;
    let image = render_to_image(model)?;
    let temporary = path.with_file_name(format!(
        ".{}.{}.tmp.png",
        path.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("wallpaper"),
        std::process::id()
    ));
    image.save_with_format(&temporary, image::ImageFormat::Png)?;
    if let Err(source) = fs::rename(&temporary, path) {
        let _ = fs::remove_file(path);
        fs::rename(&temporary, path).map_err(|_| RenderError::Io {
            path: path.to_path_buf(),
            source,
        })?;
    }
    Ok(path.to_path_buf())
}

pub fn default_output_path() -> PathBuf {
    app_data_dir().join("output").join("today.png")
}

fn draw_progress(
    canvas: &mut RgbaImage,
    rect: PixelRect,
    component: &ProgressComponent,
    fonts: &FontBook,
) {
    let ratio = if component.maximum > 0.0 {
        (component.current / component.maximum).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let track = Rect::at(
        rect.x.round() as i32,
        (rect.y + rect.height * 0.35).round() as i32,
    )
    .of_size(
        rect.width.round().max(1.0) as u32,
        (rect.height * 0.3).round().max(1.0) as u32,
    );
    draw_filled_rect_mut(canvas, track, component.track_color.to_rgba());
    let width = (track.width() as f32 * ratio).round() as u32;
    if width > 0 {
        let fill = Rect::at(track.left(), track.top()).of_size(width, track.height());
        draw_filled_rect_mut(canvas, fill, component.color.to_rgba());
    }
    let label = if component.show_percent {
        format!("{} {:.0}%", component.label, ratio * 100.0)
    } else {
        component.label.clone()
    };
    fonts.draw_text(
        canvas,
        PixelRect {
            y: rect.y,
            height: rect.height * 0.35,
            ..rect
        },
        &TextComponent {
            text: label,
            font_size: (rect.height * 0.28).max(10.0),
            color: component.color,
            align: TextAlign::Left,
            max_lines: 1,
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AppConfig;
    use crate::render::model::RenderModel;

    #[test]
    fn renders_default_model_at_configured_resolution() {
        let model = RenderModel::from_config(&AppConfig::default());
        let image = render_to_image(&model).expect("default model should render");
        assert_eq!(image.width(), 2_560);
        assert_eq!(image.height(), 1_440);
    }
}

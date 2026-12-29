use super::super::preview::texture;
use super::Entry;
use crate::config::{AppConfig, Resolution};
use crate::data::weather::{locations, Report, Reports};
use crate::render::{render_to_image, RenderModel};
use eframe::egui::{Context, TextureHandle};
use std::sync::mpsc::{self, Receiver};
use std::thread;

// Browsing a template must neither issue a request nor expose cached responses.
pub(super) fn offline_design(config: &AppConfig) -> std::borrow::Cow<'_, AppConfig> {
    if crate::data::api::bindings(config).next().is_none() {
        return std::borrow::Cow::Borrowed(config);
    }
    let mut copy = config.clone();
    for area in &mut copy.areas {
        if let Some(custom) = &mut area.source.widget.custom {
            custom.offline();
        }
    }
    std::borrow::Cow::Owned(copy)
}

pub(super) fn preview_weather(config: &AppConfig, current: &Reports) -> Reports {
    locations(config)
        .into_iter()
        .map(|city| {
            let value = current.get(&city).cloned().unwrap_or(Report::OnApply);
            (city, value)
        })
        .collect()
}

fn thumbnail_model(config: &AppConfig, current: &Reports) -> RenderModel {
    let res = config.resolution;
    let scale = (720. / res.width as f32)
        .min(420. / res.height as f32)
        .min(1.);
    let size = Resolution {
        width: (res.width as f32 * scale).round() as u32,
        height: (res.height as f32 * scale).round() as u32,
    };
    let mut model = RenderModel::at_size(&offline_design(config), size);
    model.weather = preview_weather(config, current);
    model
}

type Thumbnail = Result<TextureHandle, String>;
pub(super) struct Thumbnails {
    images: Vec<Option<Thumbnail>>,
    results: Receiver<(usize, Thumbnail)>,
}

impl Thumbnails {
    // One worker per open catalog, never a thread per template. Replacing the
    // catalog also drops the channel so stale results cannot change another card.
    pub fn new(ctx: &Context, items: &[Entry], reports: &Reports) -> Self {
        let (send, results) = mpsc::channel();
        let configs: Vec<_> = items.iter().map(|entry| entry.design.clone()).collect();
        let ctx = ctx.clone();
        let reports = reports.clone();
        thread::spawn(move || {
            for (i, config) in configs.into_iter().enumerate() {
                let image = render_to_image(&thumbnail_model(&config, &reports))
                    .map(|img| texture(&ctx, "template", &img))
                    .map_err(|err| err.to_string());
                if send.send((i, image)).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
        });
        Self {
            images: vec![None; items.len()],
            results,
        }
    }

    pub fn poll(&mut self) {
        for (i, image) in self.results.try_iter() {
            self.images[i] = Some(image);
        }
    }

    pub fn get(&self, i: usize) -> Option<&Thumbnail> {
        self.images[i].as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::templates::{apply, BUILTINS};

    #[test]
    fn gallery_renders_every_design_locally_at_canvas_aspect() {
        let mut cfg = AppConfig {
            resolution: Resolution {
                width: 1920,
                height: 1080,
            },
            ..Default::default()
        };
        let mut has_weather = false;
        for (name, _, preset) in BUILTINS {
            apply(&mut cfg, preset);
            let model = thumbnail_model(&cfg, &Reports::new());
            for report in model.weather.values() {
                assert_eq!(report, &Report::OnApply);
                has_weather = true;
            }
            let image = render_to_image(&model).unwrap();
            assert_eq!(image.dimensions(), (720, 405), "{name}");
        }
        assert!(has_weather);
    }
}

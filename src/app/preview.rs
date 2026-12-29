use chrono::{Local, NaiveDate};
use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};
use image::RgbaImage;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use crate::config::{AppConfig, Resolution, Wallpaper};
use crate::data::api::Snapshots;
use crate::data::weather::Reports;
use crate::render::{png::render_over, scene::background, RenderError, RenderModel};

pub fn texture(ctx: &Context, name: &str, image: &RgbaImage) -> TextureHandle {
    ctx.load_texture(
        name,
        ColorImage::from_rgba_unmultiplied(
            [image.width() as usize, image.height() as usize],
            image.as_raw(),
        ),
        TextureOptions::LINEAR,
    )
}

#[derive(Default)]
struct BackgroundCache {
    entry: Option<(Wallpaper, Resolution, RgbaImage)>,
}

impl BackgroundCache {
    #[cfg(test)]
    fn frame(
        &mut self,
        config: &AppConfig,
        today: NaiveDate,
        weather: Reports,
    ) -> Result<RgbaImage, RenderError> {
        self.frame_with(config, today, weather, Snapshots::default())
    }
    fn frame_with(
        &mut self,
        config: &AppConfig,
        today: NaiveDate,
        weather: Reports,
        api: Snapshots,
    ) -> Result<RgbaImage, RenderError> {
        let design = config.resolution;
        let scale = (1600. / design.width as f32)
            .min(1200. / design.height as f32)
            .min(1.);
        let size = Resolution {
            width: (design.width as f32 * scale).round() as u32,
            height: (design.height as f32 * scale).round() as u32,
        };
        let wallpaper = &config.appearance.wallpaper;
        if !matches!(&self.entry,Some((wall,res,_)) if wall==wallpaper && *res==size) {
            let image = background(wallpaper, size)?;
            self.entry = Some((wallpaper.clone(), size, image));
        }
        let mut model = RenderModel::at_size(config, size);
        model.today = today;
        model.weather = weather;
        model.api = api;
        render_over(&model, self.entry.as_ref().unwrap().2.clone())
    }
}

type Request = (AppConfig, NaiveDate, Reports, Snapshots, bool);
type Reply = Result<TextureHandle, String>;

pub struct Preview {
    send: Sender<Request>,
    receive: Receiver<Reply>,
    last: Option<(AppConfig, NaiveDate, Reports, Snapshots)>,
    busy: bool,
    reload: bool,
    pub image: Option<TextureHandle>,
    pub error: Option<String>,
}

impl Preview {
    pub fn new(ctx: &Context) -> Self {
        let (send, requests) = mpsc::channel::<Request>();
        let (results, receive) = mpsc::channel();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let mut cache = BackgroundCache::default();
            while let Ok((config, date, weather, api, reset)) = requests.recv() {
                if reset {
                    cache.entry = None;
                }
                let image = cache
                    .frame_with(&config, date, weather, api)
                    .map(|image| texture(&ctx, "preview", &image))
                    .map_err(|e| e.to_string());
                if results.send(image).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
        });
        Self {
            send,
            receive,
            last: None,
            busy: false,
            reload: false,
            image: None,
            error: None,
        }
    }

    pub fn reload(&mut self) {
        self.reload = true;
    }

    // Only the most recent edit is submitted when a frame finishes.
    pub fn refresh(&mut self, config: &AppConfig, weather: &Reports) {
        self.refresh_with(config, weather, Snapshots::default());
    }

    pub fn refresh_with(&mut self, config: &AppConfig, weather: &Reports, api: Snapshots) {
        if let Ok(result) = self.receive.try_recv() {
            self.busy = false;
            match result {
                Ok(image) => {
                    self.error = None;
                    self.image = Some(image);
                }
                Err(error) => {
                    self.error = Some(error);
                    self.image = None;
                }
            }
        }
        let date = Local::now().date_naive();
        if !self.busy
            && (self.reload
                || !matches!(&self.last,Some((last,d,prev,values)) if last==config && *d==date && prev==weather && values==&api))
        {
            self.busy = self
                .send
                .send((
                    config.clone(),
                    date,
                    weather.clone(),
                    api.clone(),
                    self.reload,
                ))
                .is_ok();
            self.last = Some((config.clone(), date, weather.clone(), api));
            self.reload = false;
            if !self.busy {
                self.error = Some("预览线程已退出".into());
            }
        }
    }
}

#[cfg(windows)]
pub fn choose_image() -> Option<std::path::PathBuf> {
    choose_file("图片文件\0*.jpg;*.jpeg;*.png;*.webp;*.gif\0\0")
}

#[cfg(windows)]
fn choose_file(pattern: &str) -> Option<std::path::PathBuf> {
    file_dialog(pattern, None, "").ok().flatten()
}

#[cfg(windows)]
pub fn package_dialog(suggested: Option<&str>) -> Result<Option<std::path::PathBuf>, String> {
    file_dialog(
        "Dayframe 模板包 (*.dayframe)\0*.dayframe\0\0",
        suggested,
        "dayframe",
    )
}

#[cfg(windows)]
pub fn widget_dialog(suggested: Option<&str>) -> Result<Option<std::path::PathBuf>, String> {
    file_dialog(
        "Dayframe 组件包 (*.dfwidget)\0*.dfwidget\0\0",
        suggested,
        "dfwidget",
    )
}

#[cfg(windows)]
fn file_dialog(
    pattern: &str,
    suggested: Option<&str>,
    extension: &str,
) -> Result<Option<std::path::PathBuf>, String> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt};
    use windows_sys::Win32::UI::{Controls::Dialogs::*, Input::KeyboardAndMouse::GetActiveWindow};
    let filter: Vec<u16> = pattern.encode_utf16().collect();
    let mut name = vec![0u16; 32768];
    let extension: Vec<u16> = extension.encode_utf16().chain([0]).collect();
    if let Some(suggested) = suggested {
        for (slot, unit) in name[..32767].iter_mut().zip(suggested.encode_utf16()) {
            *slot = unit;
        }
    }
    // The filter, extension, and filename buffers outlive the native dialog.
    let mut options = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: unsafe { GetActiveWindow() },
        lpstrFile: name.as_mut_ptr(),
        nMaxFile: name.len() as u32,
        lpstrFilter: filter.as_ptr(),
        lpstrDefExt: if suggested.is_some() {
            extension.as_ptr()
        } else {
            std::ptr::null()
        },
        Flags: OFN_NOCHANGEDIR
            | OFN_EXPLORER
            | OFN_PATHMUSTEXIST
            | if suggested.is_some() {
                OFN_OVERWRITEPROMPT
            } else {
                OFN_FILEMUSTEXIST
            },
        ..unsafe { std::mem::zeroed() }
    };
    let result = unsafe {
        if suggested.is_some() {
            GetSaveFileNameW(&mut options)
        } else {
            GetOpenFileNameW(&mut options)
        }
    };
    if result == 0 {
        let code = unsafe { CommDlgExtendedError() };
        if code == 0 {
            return Ok(None);
        }
        return Err(format!("无法打开文件选择窗口（{code}）"));
    }
    let length = name.iter().position(|&x| x == 0).ok_or("文件名过长")?;
    Ok(Some(OsString::from_wide(&name[..length]).into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::templates::{apply, widget, Preset, KINDS};
    use crate::config::SourceKind;

    #[test]
    fn api_preview_and_export_use_snapshots_without_leaking_sample_values() {
        let mut cfg = AppConfig {
            resolution: Resolution {
                width: 1024,
                height: 600,
            },
            ..Default::default()
        };
        let mut area = widget(SourceKind::Custom);
        area.id = "selected".into();
        area.rect.col_span = 8;
        area.rect.row_span = 4;
        cfg.areas = vec![area];
        let sample = RenderModel::from_config(&cfg);
        let mut cache = BackgroundCache::default();
        cfg.areas[0].source.widget.custom.as_mut().unwrap().api =
            Some(crate::config::api::Binding {
                url: "https://example.com/data".into(),
                ..Default::default()
            });
        let mut model = RenderModel::from_config(&cfg);
        let missing = crate::render::render_to_image(&model).unwrap();
        assert!(missing != crate::render::render_to_image(&sample).unwrap());
        model.api.primary.insert(
            "selected".into(),
            serde_json::json!({"name":"Live","stargazers_count":460,"forks_count":10}).into(),
        );
        let rendered = crate::render::render_to_image(&model).unwrap();
        assert!(rendered != missing);
        let preview = cache
            .frame_with(&cfg, model.today, model.weather.clone(), model.api.clone())
            .unwrap();
        assert!(preview == rendered);
        let root = tempfile::tempdir().unwrap();
        let file = crate::render::render_to_path(&model, root.path().join("test.png")).unwrap();
        assert!(image::open(file).unwrap().to_rgba8() == preview);
    }

    #[test]
    fn custom_preview_matches_export_and_keeps_every_pixel_inside_the_area() {
        use crate::config::custom::{Definition, Element, Kind};
        let mut cfg = AppConfig::default();
        cfg.appearance.style.font_scale = 150;
        let mut area = widget(SourceKind::Custom);
        area.id = "custom".into();
        let mut d = Definition::example();
        d.sample["name"] = "极长的中文标题".repeat(100).into();
        let mut list = Element::new(5, Kind::List);
        list.path = "items".into();
        d.sample["items"] = serde_json::json!([0, "列表示例", false]);
        d.elements.push(list);
        area.source.widget.custom = Some(Box::new(d));
        cfg.areas = vec![area];
        let mut cache = BackgroundCache::default();
        for (w, h, span) in [(1920, 1080, 4), (2560, 1440, 1)] {
            cfg.resolution = Resolution {
                width: w,
                height: h,
            };
            cfg.areas[0].rect.col_span = span;
            let model = RenderModel::from_config(&cfg);
            let output = crate::render::render_to_image(&model).unwrap();
            let bounds = model.areas[0].rect;
            let mut count = 0;
            for (x, y, p) in output.enumerate_pixels() {
                if p.0 != [17, 21, 34, 255] {
                    assert!(x >= bounds.x.round() as u32 && y >= bounds.y.round() as u32);
                    assert!(x < (bounds.x.round() + bounds.width.round()) as u32);
                    assert!(y < (bounds.y.round() + bounds.height.round()) as u32);
                    if p.0[..3] == cfg.appearance.style.accent {
                        count += 1;
                    }
                }
            }
            assert!(count > 0);
            let preview = cache
                .frame(&cfg, model.today, model.weather.clone())
                .unwrap();
            assert_eq!(preview.width(), 1600);
            let size = Resolution {
                width: preview.width(),
                height: preview.height(),
            };
            let reference =
                crate::render::render_to_image(&RenderModel::at_size(&cfg, size)).unwrap();
            assert!(preview == reference);
        }
    }

    #[test]
    fn preview_matches_export_on_leap_day() {
        let mut cfg = AppConfig {
            resolution: Resolution {
                width: 1024,
                height: 600,
            },
            ..AppConfig::default()
        };
        apply(&mut cfg, Preset::Plan);
        let mut cache = BackgroundCache::default();
        let mut model = RenderModel::from_config(&cfg);
        model.today = NaiveDate::from_ymd_opt(2024, 2, 29).unwrap();
        let preview = cache
            .frame(&cfg, model.today, model.weather.clone())
            .unwrap();
        let output = crate::render::render_to_image(&model).unwrap();
        assert!(preview == output);
        #[cfg(windows)]
        assert!(
            preview
                != cache
                    .frame(&cfg, model.today.succ_opt().unwrap(), model.weather.clone())
                    .unwrap()
        );
    }

    #[test]
    fn todays_widgets_render_the_same_in_preview_and_export() {
        use crate::data::weather::{Conditions, Report};
        let mut cfg = AppConfig {
            resolution: Resolution {
                width: 1024,
                height: 600,
            },
            ..AppConfig::default()
        };
        apply(&mut cfg, Preset::Today);
        cfg.appearance.wallpaper = Wallpaper::Solid;
        let mut cache = BackgroundCache::default();
        let mut model = RenderModel::from_config(&cfg);
        model.today = NaiveDate::from_ymd_opt(2026, 12, 28).unwrap();
        let mut observation = Conditions {
            temperature: 8,
            low: -1,
            high: 10,
            code: 0,
            daytime: true,
            time: model.today.and_hms_opt(11, 0, 0).unwrap(),
            stale: false,
        };
        model
            .weather
            .insert(Default::default(), Report::Ready(observation.clone()));
        let preview = cache
            .frame(&cfg, model.today, model.weather.clone())
            .unwrap();
        assert!(preview == crate::render::render_to_image(&model).unwrap());
        observation.stale = true;
        model
            .weather
            .insert(Default::default(), Report::Ready(observation));
        let stale = cache
            .frame(&cfg, model.today, model.weather.clone())
            .unwrap();
        #[cfg(windows)]
        assert!(preview != stale);
        assert!(stale == crate::render::render_to_image(&model).unwrap());
        model
            .weather
            .insert(Default::default(), Report::Unavailable);
        assert!(crate::render::render_to_image(&model).is_ok());
    }

    #[test]
    fn narrow_widgets_and_zero_progress_render_without_panics() {
        let mut cfg = AppConfig {
            resolution: Resolution {
                width: 800,
                height: 600,
            },
            ..AppConfig::default()
        };
        cfg.areas = KINDS
            .into_iter()
            .enumerate()
            .map(|(column, kind)| {
                let mut area = widget(kind);
                area.id = column.to_string();
                area.rect.col = column as u32;
                area.rect.col_span = 1;
                area.rect.row_span = 1;
                if kind == SourceKind::Progress {
                    area.source.widget.year_progress = false;
                    area.source.widget.percent = 0;
                }
                area
            })
            .collect();
        crate::config::validate_config(&cfg).unwrap();
        let output = crate::render::render_to_image(&RenderModel::from_config(&cfg)).unwrap();
        assert_eq!(output.dimensions(), (800, 600));
    }
}

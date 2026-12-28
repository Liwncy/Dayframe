use chrono::{Local, NaiveDate};
use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};
use image::RgbaImage;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use crate::config::{AppConfig, Resolution, Wallpaper};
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
    fn frame(
        &mut self,
        config: &AppConfig,
        today: NaiveDate,
        weather: Reports,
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
        render_over(&model, self.entry.as_ref().unwrap().2.clone())
    }
}

type Request = (AppConfig, NaiveDate, Reports, bool);
type Reply = Result<TextureHandle, String>;

pub struct Preview {
    send: Sender<Request>,
    receive: Receiver<Reply>,
    last: Option<(AppConfig, NaiveDate, Reports)>,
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
            while let Ok((config, date, weather, reset)) = requests.recv() {
                if reset {
                    cache.entry = None;
                }
                let image = cache
                    .frame(&config, date, weather)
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
                || !matches!(&self.last,Some((last,d,prev)) if last==config && *d==date && prev==weather))
        {
            self.busy = self
                .send
                .send((config.clone(), date, weather.clone(), self.reload))
                .is_ok();
            self.last = Some((config.clone(), date, weather.clone()));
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
pub fn choose_font() -> Option<std::path::PathBuf> {
    choose_file("字体文件\0*.ttf;*.otf;*.ttc\0\0")
}

#[cfg(windows)]
fn choose_file(pattern: &str) -> Option<std::path::PathBuf> {
    file_dialog(pattern, None).ok().flatten()
}

#[cfg(windows)]
pub fn package_dialog(suggested: Option<&str>) -> Result<Option<std::path::PathBuf>, String> {
    file_dialog("Dayframe 模板包 (*.dayframe)\0*.dayframe\0\0", suggested)
}

#[cfg(windows)]
fn file_dialog(
    pattern: &str,
    suggested: Option<&str>,
) -> Result<Option<std::path::PathBuf>, String> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt};
    use windows_sys::Win32::UI::{Controls::Dialogs::*, Input::KeyboardAndMouse::GetActiveWindow};
    let filter: Vec<u16> = pattern.encode_utf16().collect();
    let mut name = vec![0u16; 32768];
    let extension: Vec<u16> = "dayframe\0".encode_utf16().collect();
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

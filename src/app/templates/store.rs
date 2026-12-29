use super::{apply, Theme, BUILTINS};
use crate::config::{
    load_from_path, save_to_path, validate_config, AppConfig, Resolution, Wallpaper,
};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
};

/// Only the editable design is installed on the target profile. Names,
/// output dimensions and automation settings belong to the current project.
#[derive(Clone)]
pub(crate) struct Entry {
    pub theme: Theme,
    pub design: AppConfig,
    path: Option<PathBuf>,
}

impl Entry {
    pub fn name(&self) -> &str {
        &self.design.profile_name
    }

    pub fn saved_path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn install(&self, target: &mut AppConfig) -> Result<(), String> {
        check_background(&self.design)?;
        validate_config(&self.design).map_err(|e| e.to_string())?;
        target.appearance = self.design.appearance.clone();
        target.grid = self.design.grid;
        target.areas.clone_from(&self.design.areas);
        Ok(())
    }

    pub fn remove(&self) -> Result<(), String> {
        let path = self.path.as_ref().ok_or("内置模板不能删除")?;
        fs::remove_file(path).map_err(|e| format!("删除失败，{e}"))
    }
}

fn check_background(cfg: &AppConfig) -> Result<(), String> {
    if let Wallpaper::File(path) = &cfg.appearance.wallpaper {
        if !path.is_file() || image::image_dimensions(path).is_err() {
            return Err(format!("找不到可用的背景图，请检查 {}", path.display()));
        }
    }
    Ok(())
}

pub(super) fn available_name(root: &Path, requested: &str) -> String {
    if !location(root, requested).exists() {
        return requested.to_owned();
    }
    for number in 2.. {
        let suffix = format!(" ({number})");
        let prefix: String = requested.chars().take(40 - suffix.len()).collect();
        let candidate = format!("{}{suffix}", prefix.trim_end());
        if !location(root, &candidate).exists() {
            return candidate;
        }
    }
    unreachable!()
}

fn location(root: &Path, name: &str) -> PathBuf {
    // A display name is not a filesystem path, even when pasted from elsewhere.
    let id = Sha256::digest(name.trim().to_lowercase().as_bytes());
    root.join(format!("{id:x}.json"))
}

pub(super) fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.trim() == name
        && name.chars().count() <= 40
        && !name.chars().any(char::is_control)
}

pub(crate) fn save(root: &Path, name: &str, profile: &AppConfig) -> Result<Entry, String> {
    let name = name.trim();
    if !valid_name(name) {
        return Err("请输入 1 至 40 个字符的模板名称".into());
    }
    let path = location(root, name);
    if path.exists() {
        return Err("我的模板中已有同名模板，请换一个名称".into());
    }
    check_background(profile)?;
    let mut design = profile.clone();
    design.profile_name = name.into();
    design.schedule = Default::default();
    save_to_path(&design, &path).map_err(|e| format!("保存模板失败，{e}"))?;
    Ok(Entry {
        theme: Theme::Mine,
        design,
        path: Some(path),
    })
}

/// Keep grid cells fixed, but scale the spacing when a design crosses
/// resolutions. Explicit font sizes keep their documented output-pixel units.
fn fit(cfg: &mut AppConfig, target: Resolution) {
    let original = cfg.resolution;
    if original == target {
        return;
    }
    let scale = (target.width as f64 / original.width as f64)
        .min(target.height as f64 / original.height as f64);
    cfg.grid.gap = ((cfg.grid.gap as f64 * scale).floor() as u32).min(512);
    cfg.grid.margin = ((cfg.grid.margin as f64 * scale).floor() as u32).min(1024);
    cfg.resolution = target;
}

pub(crate) fn load(root: &Path, profile: &AppConfig) -> (Vec<Entry>, Option<String>) {
    let mut items = Vec::new();
    for (name, theme, preset) in BUILTINS {
        let mut design = profile.clone();
        apply(&mut design, preset);
        design.profile_name = name.into();
        design.schedule = Default::default();
        items.push(Entry {
            theme,
            design,
            path: None,
        });
    }
    let files = match fs::read_dir(root) {
        Ok(files) => files,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (items, None),
        Err(e) => return (items, Some(format!("无法读取我的模板，{e}"))),
    };
    let mut skipped = 0;
    for entry in files {
        let Ok(file) = entry else {
            skipped += 1;
            continue;
        };
        let path = file.path();
        if path.extension().and_then(|s| s.to_str()) != Some("json")
            || !file.file_type().is_ok_and(|t| t.is_file())
        {
            continue;
        }
        match load_from_path(&path) {
            Ok(mut design) if location(root, &design.profile_name) == path => {
                fit(&mut design, profile.resolution);
                items.push(Entry {
                    theme: Theme::Mine,
                    design,
                    path: Some(path),
                });
            }
            _ => skipped += 1,
        }
    }
    items[BUILTINS.len()..].sort_by(|a, b| a.name().cmp(b.name()));
    (
        items,
        (skipped > 0).then(|| format!("已跳过 {skipped} 个无法读取的模板文件")),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::templates::Preset;
    use crate::config::SourceKind;

    #[test]
    fn saved_template_reopens_and_preserves_profile_and_custom_styles() {
        let dir = std::env::temp_dir().join(format!(
            "dayframe-templates-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_micros()
        ));
        let mut cfg = AppConfig::default();
        apply(&mut cfg, Preset::Focus);
        cfg.schedule.enabled = true;
        cfg.areas[1].source.widget.font_px = Some(56);
        cfg.areas[1].source.widget.style = Some(Box::new(cfg.appearance.style.clone()));
        let original = cfg.clone();
        assert!(save(&dir, "   ", &cfg).is_err());
        let saved = save(&dir, "  效率 / Work  ", &cfg).unwrap();
        assert_eq!(saved.name(), "效率 / Work");
        assert_eq!(cfg, original);
        assert!(!saved.design.schedule.enabled);
        assert!(save(&dir, "效率 / work", &cfg).is_err());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        fs::write(dir.join("broken.json"), b"{invalid").unwrap();
        let mut target = AppConfig {
            resolution: Resolution {
                width: 1280,
                height: 720,
            },
            profile_name: "保留名称".into(),
            ..Default::default()
        };
        target.schedule.time = "17:15".into();
        let (items, warning) = load(&dir, &target);
        assert!(warning.is_some());
        assert_eq!(items.len(), BUILTINS.len() + 1);
        let item = items.last().unwrap();
        item.install(&mut target).unwrap();
        assert_eq!(target.profile_name, "保留名称");
        assert_eq!(target.schedule.time, "17:15");
        assert!(!target.schedule.enabled);
        assert_eq!(target.resolution.width, 1280);
        assert_eq!(target.areas, cfg.areas);
        assert_eq!(target.appearance, cfg.appearance);
        assert_eq!(target.grid.margin, cfg.grid.margin / 2);
        validate_config(&target).unwrap();
        assert!(items[0].remove().is_err());
        item.remove().unwrap();
        assert_eq!(load(&dir, &target).0.len(), BUILTINS.len());
        fs::remove_file(dir.join("broken.json")).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn missing_background_does_not_replace_the_editor_design() {
        let mut target = AppConfig::default();
        apply(&mut target, Preset::Today);
        let original = target.clone();
        let mut design = AppConfig::default();
        design.appearance.wallpaper = Wallpaper::File(PathBuf::new());
        let entry = Entry {
            theme: Theme::Mine,
            design,
            path: None,
        };
        assert!(entry.install(&mut target).is_err());
        assert_eq!(target, original);
    }

    #[test]
    fn all_themes_fit_desktop_and_portrait_resolutions_and_reuse_weather_city() {
        for (width, height) in [(800, 600), (1080, 1920), (3440, 1440), (7680, 4320)] {
            let mut profile = AppConfig {
                resolution: Resolution { width, height },
                ..Default::default()
            };
            apply(&mut profile, Preset::Today);
            let city = profile
                .areas
                .iter_mut()
                .find(|a| a.source.kind == SourceKind::Weather)
                .unwrap()
                .source
                .widget
                .location
                .as_mut()
                .unwrap();
            city.name = "自选城市".into();
            for (theme, count) in [(Theme::Nature, 3), (Theme::Office, 3), (Theme::Minimal, 3)] {
                assert_eq!(
                    BUILTINS.iter().filter(|(_, t, _)| *t == theme).count(),
                    count
                );
            }
            for (_, _, preset) in BUILTINS {
                let mut cfg = profile.clone();
                apply(&mut cfg, preset);
                validate_config(&cfg).unwrap();
                if let Some(weather) = cfg
                    .areas
                    .iter()
                    .find(|a| a.source.kind == SourceKind::Weather)
                {
                    assert_eq!(
                        weather.source.widget.location.as_ref().unwrap().name,
                        "自选城市"
                    );
                }
            }
        }
    }
}

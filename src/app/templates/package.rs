//! Wallpaper-specific manifest and privacy policy for .dayframe archives.
use super::store;
pub(crate) use crate::app::archive::is_managed_asset;
use crate::app::archive::{self, Bundle, Kind};
use crate::app::sharing::shareable;
use crate::config::api::Binding;
use crate::config::{load_from_path, validate_config, AppConfig, SourceKind, Wallpaper};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize)]
struct Manifest {
    format: String,
    version: u32,
    design: AppConfig,
}

impl Bundle for Manifest {
    fn prepare_import(&mut self) -> Result<()> {
        ensure!(
            self.format == "dayframe" && matches!(self.version, 1 | 2),
            "此版本不支持该模板包格式"
        );
        if self.design.version == 1 {
            self.design.version = crate::config::CURRENT_CONFIG_VERSION;
        }
        prepare(&mut self.design, true, self.version == 2)
    }

    fn visit_paths(&mut self, visit: impl FnMut(&mut PathBuf, Kind) -> Result<()>) -> Result<()> {
        visit_paths(&mut self.design, visit)
    }
}

// Keep both directions on the same list of path-bearing fields, including
// hidden components. None means system default and needs no font file.
fn visit_paths(
    cfg: &mut AppConfig,
    mut visit: impl FnMut(&mut PathBuf, Kind) -> Result<()>,
) -> Result<()> {
    if let Wallpaper::File(path) = &mut cfg.appearance.wallpaper {
        visit(path, Kind::Background)?;
    }
    if let Some(path) = &mut cfg.appearance.style.font {
        visit(path, Kind::Font)?;
    }
    for area in &mut cfg.areas {
        if let Some(def) = area.source.widget.custom.as_mut() {
            for item in &mut def.elements {
                if let Some(path) = item.image.as_mut() {
                    visit(path, Kind::Background)?;
                }
            }
        }
        if let Some(path) = area
            .source
            .widget
            .style
            .as_mut()
            .and_then(|s| s.font.as_mut())
        {
            visit(path, Kind::Font)?;
        }
    }
    Ok(())
}

// Include hidden layers in review. The runtime iterator skips those until enabled.
pub(crate) fn connections(cfg: &AppConfig) -> impl Iterator<Item = &Binding> {
    cfg.areas
        .iter()
        .filter_map(|area| area.source.widget.custom.as_ref())
        .flat_map(|def| def.connections())
}

fn prepare(cfg: &mut AppConfig, fonts: bool, online: bool) -> Result<()> {
    ensure!(store::valid_name(&cfg.profile_name), "模板名称无效");
    ensure!(
        cfg.areas.len() <= 256 && cfg.areas.iter().all(|a| a.id.len() <= 256),
        "模板的组件数量或 ID 超出限制"
    );
    cfg.schedule = Default::default();
    if !fonts {
        cfg.appearance.style.font = None;
    }
    for area in &mut cfg.areas {
        let src = &mut area.source;
        if let Some(def) = src.widget.custom.as_mut() {
            if online && src.kind == SourceKind::Custom {
                for api in def.connections() {
                    shareable(api)?;
                }
            } else {
                def.offline();
            }
        }
        src.url.clear();
        src.headers.clear();
        src.query.clear();
        if matches!(
            src.kind,
            SourceKind::HttpText | SourceKind::HttpImage | SourceKind::HttpJson
        ) {
            src.kind = SourceKind::Empty;
        }
        if !fonts {
            if let Some(style) = src.widget.style.as_mut() {
                style.font = None;
            }
        }
    }
    validate_config(cfg)?;
    Ok(())
}

pub(crate) fn is_package(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("dayframe"))
}

/// Always read the original saved size, not the preview fitted to this screen.
pub(crate) fn export(
    source: &Path,
    destination: &Path,
    embed_fonts: bool,
    reviewed: &[Binding],
) -> Result<usize> {
    ensure!(is_package(destination), "请使用 .dayframe 文件扩展名");
    let mut design = load_from_path(source).context("无法读取原模板")?;
    let online = !reviewed.is_empty();
    if online {
        ensure!(
            connections(&design).eq(reviewed.iter()),
            "接口已变更，请重新打开模板并核对"
        );
    }
    prepare(&mut design, embed_fonts, online)?;

    archive::write(
        Manifest {
            format: "dayframe".into(),
            version: if online { 2 } else { 1 },
            design,
        },
        destination,
    )
}

pub(crate) fn import(root: &Path, source: &Path) -> Result<String> {
    ensure!(is_package(source), "请选择 .dayframe 模板包");
    let cfg = archive::read::<Manifest>(root, source)?.design;
    let name = store::available_name(root, &cfg.profile_name);
    store::save(root, &name, &cfg).map_err(anyhow::Error::msg)?;
    Ok(name)
}

#[cfg(test)]
mod tests;

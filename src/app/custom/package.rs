//! Standalone cards use v1 for offline designs and v2 for reviewed public bindings.
use super::store::Look;
use crate::app::archive::{self, Bundle, Kind};
use crate::app::sharing::shareable;
use crate::config::custom::Definition;
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const FORMAT: &str = "dayframe-widget";

#[derive(Serialize, Deserialize)]
pub(super) struct Manifest {
    format: String,
    version: u32,
    pub widget: Definition,
    pub look: Look,
}

impl Manifest {
    fn prepare(&mut self) -> Result<()> {
        // IDs refer to the sender's library and layout, never the recipient's.
        self.widget.id = "shared".into();
        self.widget.linked_area.clear();
        if self.version == 1 {
            self.widget.offline();
        } else {
            ensure!(
                self.widget.connections().next().is_some(),
                "联网组件缺少 API 绑定"
            );
            self.widget.connections().try_for_each(shareable)?;
        }
        self.widget.validate().map_err(anyhow::Error::msg)?;
        self.look.validate().map_err(anyhow::Error::msg)?;
        Ok(())
    }
}

impl Bundle for Manifest {
    fn prepare_import(&mut self) -> Result<()> {
        ensure!(
            self.format == FORMAT && matches!(self.version, 1 | 2),
            "不支持此组件包格式或版本"
        );
        self.prepare()
    }

    fn visit_paths(
        &mut self,
        mut visit: impl FnMut(&mut PathBuf, Kind) -> Result<()>,
    ) -> Result<()> {
        for element in &mut self.widget.elements {
            if let Some(image) = &mut element.image {
                visit(image, Kind::Background)?;
            }
        }
        if let Some(font) = &mut self.look.style.font {
            visit(font, Kind::Font)?;
        }
        Ok(())
    }
}

pub(in crate::app) fn is_package(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("dfwidget"))
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Options {
    pub fonts: bool,
    pub online: bool,
}

/// Resolve a single linked response explicitly, without exporting its layout,
/// credentials, other linked layers or an unnecessary companion image request.
pub(super) fn portable(
    widget: &Definition,
    profile: &crate::config::AppConfig,
) -> Result<Definition> {
    let mut copy = widget.clone();
    if !copy.linked_area.is_empty() {
        let mut binding = crate::data::api::linked_source(profile, &copy.linked_area)
            .ok_or_else(|| anyhow::anyhow!("找不到已启用的关联接口，请重新选择关联卡片或离线导出"))?
            .clone();
        binding.image = None;
        copy.linked_api = Some(binding);
        copy.linked_area.clear();
    }
    copy.connections().try_for_each(shareable)?;
    Ok(copy)
}

pub(super) fn export(
    widget: Definition,
    mut look: Look,
    destination: &Path,
    options: Options,
) -> Result<usize> {
    ensure!(is_package(destination), "请使用 .dfwidget 文件扩展名");
    if !options.fonts {
        look.style.font = None;
    }
    ensure!(
        !options.online || widget.linked_area.is_empty(),
        "请先核对关联卡片的接口"
    );
    let mut manifest = Manifest {
        format: FORMAT.into(),
        version: if options.online { 2 } else { 1 },
        widget,
        look,
    };
    manifest.prepare()?;
    archive::write(manifest, destination)
}

pub(super) fn import(root: &Path, source: &Path) -> Result<Manifest> {
    ensure!(is_package(source), "请选择 .dfwidget 组件包");
    archive::read(root, source)
}

#[cfg(test)]
mod tests;

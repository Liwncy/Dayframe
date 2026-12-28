//! A standalone .dfwidget carries one offline design and its effective card style.
use super::store::Look;
use crate::app::archive::{self, Bundle, Kind};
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
        // A shared ID is never a library key. Ignore injected network settings as well.
        self.widget.id = "shared".into();
        self.widget.api = None;
        self.widget.validate().map_err(anyhow::Error::msg)?;
        self.look.validate().map_err(anyhow::Error::msg)?;
        Ok(())
    }
}

impl Bundle for Manifest {
    fn prepare_import(&mut self) -> Result<()> {
        ensure!(
            self.format == FORMAT && self.version == 1,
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

pub(super) fn export(
    widget: Definition,
    mut look: Look,
    destination: &Path,
    fonts: bool,
) -> Result<usize> {
    ensure!(is_package(destination), "请使用 .dfwidget 文件扩展名");
    if !fonts {
        look.style.font = None;
    }
    let mut manifest = Manifest {
        format: FORMAT.into(),
        version: 1,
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

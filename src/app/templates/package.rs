//! A .dayframe file is a ZIP containing one versioned manifest and only
//! the local assets referenced by that design. Archive names are never used
//! as filesystem paths. Imported assets have stable content-derived names.
use super::store;
use crate::config::{load_from_path, validate_config, AppConfig, SourceKind, Wallpaper};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    fs::{self, File},
    io::{BufReader, Cursor, Read, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;
use zip::{write::SimpleFileOptions, CompressionMethod, ZipArchive, ZipWriter};

const MANIFEST: &str = "manifest.json";
const MB: u64 = 1024 * 1024;
const MAX_ITEM: u64 = 64 * MB;
const MAX_TOTAL: u64 = 192 * MB;
const MAX_MANIFEST: u64 = 2 * MB;
const MAX_ASSETS: usize = 64;

#[derive(Serialize, Deserialize)]
struct Manifest {
    format: String,
    version: u32,
    design: AppConfig,
}

#[derive(Clone, Copy, Eq, PartialEq, Hash)]
enum Kind {
    Background,
    Font,
}

impl Kind {
    fn allowed(self, ext: &str) -> bool {
        match self {
            Self::Background => matches!(ext, "jpg" | "png" | "webp" | "gif"),
            Self::Font => matches!(ext, "ttf" | "otf" | "ttc"),
        }
    }

    fn validate(self, bytes: &[u8], ext: &str) -> Result<()> {
        ensure!(self.allowed(ext), "模板素材的文件类型无效");
        match self {
            Self::Font => {
                ab_glyph::FontRef::try_from_slice(bytes).context("字体文件无法读取")?;
            }
            Self::Background => {
                let format = image::guess_format(bytes).context("无法识别背景图片")?;
                ensure!(
                    Some(format) == image::ImageFormat::from_extension(ext),
                    "背景图片格式与扩展名不符"
                );
                let (w, h) = image::ImageReader::with_format(Cursor::new(bytes), format)
                    .into_dimensions()?;
                ensure!(
                    w > 0
                        && h > 0
                        && w <= 16384
                        && h <= 16384
                        && u64::from(w) * u64::from(h) <= 48_000_000,
                    "背景图片尺寸过大或无效"
                );
                image::load_from_memory_with_format(bytes, format).context("背景图片已损坏")?;
            }
        }
        Ok(())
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

fn prepare(cfg: &mut AppConfig, fonts: bool) -> Result<()> {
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

fn limited(reader: impl Read, max: u64) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    reader.take(max + 1).read_to_end(&mut bytes)?;
    ensure!(
        !bytes.is_empty() && bytes.len() as u64 <= max,
        "文件为空或超出大小限制"
    );
    Ok(bytes)
}

fn filename(data: &[u8], ext: &str) -> String {
    format!("{:x}.{ext}", Sha256::digest(data))
}

fn options() -> SimpleFileOptions {
    SimpleFileOptions::default().compression_method(CompressionMethod::Deflated)
}

pub(crate) fn is_managed_asset(path: &Path) -> bool {
    path.parent()
        .and_then(Path::file_name)
        .is_some_and(|p| p == "assets")
        && path
            .file_stem()
            .and_then(|s| s.to_str())
            .is_some_and(|stem| stem.len() == 64 && stem.bytes().all(|b| b.is_ascii_hexdigit()))
}

pub(crate) fn is_package(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("dayframe"))
}

/// Always read the original saved size, not the preview fitted to this screen.
pub(crate) fn export(source: &Path, destination: &Path, embed_fonts: bool) -> Result<usize> {
    ensure!(is_package(destination), "请使用 .dayframe 文件扩展名");
    let mut design = load_from_path(source).context("无法读取原模板")?;
    prepare(&mut design, embed_fonts)?;
    let mut temp = NamedTempFile::new_in(destination.parent().context("导出目录无效")?)?;
    let mut zip = ZipWriter::new(temp.as_file_mut());
    let mut paths = HashMap::<(PathBuf, Kind), PathBuf>::new();
    let mut written = HashSet::new();
    let mut total = 0;
    visit_paths(&mut design, |path, kind| {
        let key = (path.clone(), kind);
        if let Some(relative) = paths.get(&key) {
            *path = relative.clone();
            return Ok(());
        }
        let file = File::open(&*path)
            .with_context(|| format!("找不到或无法读取素材 {}", path.display()))?;
        let meta = file.metadata()?;
        ensure!(
            meta.is_file() && meta.len() <= MAX_ITEM,
            "素材须为不超过 64 MiB 的文件"
        );
        let bytes = limited(file, MAX_ITEM)?;
        let ext = path
            .extension()
            .and_then(|x| x.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        let ext = if ext == "jpeg" { "jpg" } else { &ext };
        kind.validate(&bytes, ext)
            .with_context(|| format!("素材不可用 {}", path.display()))?;
        let relative = format!("assets/{}", filename(&bytes, ext));
        if written.insert(relative.clone()) {
            total += bytes.len() as u64;
            ensure!(
                total <= MAX_TOTAL && written.len() <= MAX_ASSETS,
                "模板最多包含 64 个素材，总计 192 MiB"
            );
            zip.start_file(&relative, options())?;
            zip.write_all(&bytes)?;
        }
        *path = relative.into();
        paths.insert(key, path.clone());
        Ok(())
    })?;
    let json = serde_json::to_vec_pretty(&Manifest {
        format: "dayframe".into(),
        version: 1,
        design,
    })?;
    ensure!(json.len() as u64 <= MAX_MANIFEST, "模板配置超过 2 MiB");
    zip.start_file(MANIFEST, options())?;
    zip.write_all(&json)?;
    zip.finish()?.sync_all()?;
    temp.persist(destination).context("无法保存模板包")?;
    Ok(written.len())
}

type Package = ZipArchive<BufReader<File>>;

fn read_entry(zip: &mut Package, name: &str, max: u64) -> Result<Vec<u8>> {
    let entry = zip.by_name(name).context("模板包缺少配置或素材")?;
    ensure!(
        entry.name_raw() == name.as_bytes()
            && entry.is_file()
            && !entry.is_symlink()
            && !entry.encrypted(),
        "不支持加密文件、链接或特殊条目"
    );
    let size = entry.size();
    ensure!(size <= max, "模板包文件超出大小限制");
    let bytes = limited(entry, size)?;
    ensure!(bytes.len() as u64 == size, "模板包文件长度不符");
    Ok(bytes)
}

fn asset_name(relative: &Path, kind: Kind) -> Result<&str> {
    let path = relative.to_str().context("无效的素材路径")?;
    let (hash, ext) = path
        .strip_prefix("assets/")
        .and_then(|s| s.split_once('.'))
        .context("素材必须来自模板包内部")?;
    ensure!(
        hash.len() == 64 && hash.bytes().all(|c| c.is_ascii_hexdigit()) && kind.allowed(ext),
        "模板包含非法素材路径"
    );
    Ok(path)
}

pub(crate) fn import(root: &Path, source: &Path) -> Result<String> {
    ensure!(is_package(source), "请选择 .dayframe 模板包");
    let file = File::open(source).context("无法打开模板包")?;
    let metadata = file.metadata()?;
    ensure!(
        metadata.is_file() && metadata.len() <= 200 * MB,
        "模板包须为不超过 200 MiB 的文件"
    );
    let mut zip =
        ZipArchive::new(BufReader::new(file)).context("无法识别模板包，文件可能已损坏")?;
    ensure!(
        zip.len() <= MAX_ASSETS + 1
            && !zip.has_duplicate_names()
            && !zip.has_overlapping_files()?,
        "模板包包含过多、重复或重叠的文件"
    );
    let json = read_entry(&mut zip, MANIFEST, MAX_MANIFEST)?;
    let manifest: Manifest = serde_json::from_slice(&json).context("模板包配置无效")?;
    ensure!(
        manifest.format == "dayframe" && manifest.version == 1,
        "此版本不支持该模板包格式"
    );
    let mut cfg = manifest.design;
    prepare(&mut cfg, true)?;

    let mut references = HashMap::new();
    visit_paths(&mut cfg, |path, kind| {
        references.insert(asset_name(path, kind)?.to_owned(), kind);
        Ok(())
    })?;
    ensure!(
        zip.len() == references.len() + 1,
        "模板包的素材清单与文件不一致"
    );
    let directory = std::path::absolute(root)?.join("assets");
    if !references.is_empty() {
        fs::create_dir_all(&directory)?;
        ensure!(
            fs::canonicalize(&directory)?.parent() == Some(fs::canonicalize(root)?.as_path()),
            "模板素材目录无效"
        );
    }

    // Stage and validate all data before publishing any files. Never extract
    // arbitrary archive paths, or install packaged fonts into the OS.
    let mut pending = Vec::new();
    let mut resolved = HashMap::new();
    let mut remaining = MAX_TOTAL;
    for (name, kind) in references {
        let bytes = read_entry(&mut zip, &name, MAX_ITEM.min(remaining))?;
        remaining -= bytes.len() as u64;
        let (_, ext) = name.split_once('.').context("素材类型无效")?;
        let local = filename(&bytes, ext);
        ensure!(name == format!("assets/{local}"), "模板包的素材校验失败");
        kind.validate(&bytes, ext)?;
        let target = directory.join(local);
        if target.try_exists()? {
            ensure!(
                fs::symlink_metadata(&target)?.is_file()
                    && limited(File::open(&target)?, MAX_ITEM)? == bytes,
                "本机同名素材已损坏，请检查模板素材目录"
            );
        } else {
            let mut temp = NamedTempFile::new_in(&directory)?;
            temp.write_all(&bytes)?;
            temp.as_file().sync_all()?;
            pending.push((temp, target.clone()));
        }
        resolved.insert(name, target);
    }
    visit_paths(&mut cfg, |path, _| {
        *path = resolved
            .get(path.to_str().context("无效的素材路径")?)
            .context("模板缺少素材")?
            .clone();
        Ok(())
    })?;
    for (temp, target) in pending {
        temp.persist_noclobber(target).context("无法写入模板素材")?;
    }
    let name = store::available_name(root, &cfg.profile_name);
    store::save(root, &name, &cfg).map_err(anyhow::Error::msg)?;
    Ok(name)
}

#[cfg(test)]
mod tests;

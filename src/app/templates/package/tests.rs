use super::*;
use crate::app::archive::{filename, options, read_entry, MANIFEST, MAX_MANIFEST};
use crate::app::templates::{apply, Preset, Theme};
use crate::config::{CardStyle, Resolution};
use crate::render::{render_to_image, RenderModel};
use std::{
    fs::{self, File},
    io::{BufReader, Write},
};
use tempfile::tempdir;
use zip::{ZipArchive, ZipWriter};

fn config() -> AppConfig {
    let mut cfg = AppConfig {
        resolution: Resolution {
            width: 800,
            height: 600,
        },
        ..Default::default()
    };
    apply(&mut cfg, Preset::Focus);
    cfg
}

fn background(root: &Path, cfg: &mut AppConfig) {
    let picture = root.join("私人照片.PNG");
    image::RgbaImage::from_fn(90, 60, |x, y| image::Rgba([x as u8, y as u8, 100, 255]))
        .save(&picture)
        .unwrap();
    cfg.appearance.wallpaper = Wallpaper::File(picture);
}

#[test]
fn custom_api_settings_are_never_shared_or_activated_by_import() {
    let folder = tempdir().unwrap();
    let mut cfg = config();
    let mut d = crate::config::custom::Definition::example();
    let mut api = crate::config::api::Binding {
        url: "https://example.com/secret-endpoint".into(),
        ..Default::default()
    };
    api.headers.insert("X-Auth".into(), "private-header".into());
    api.query.insert("q".into(), "private-query".into());
    d.api = Some(api);
    cfg.areas[0].source.kind = SourceKind::Custom;
    cfg.areas[0].source.widget.custom = Some(Box::new(d));
    let saved = store::save(folder.path(), "私有组件", &cfg).unwrap();
    let bundle = folder.path().join("export.dayframe");
    export(saved.saved_path().unwrap(), &bundle, true).unwrap();
    let mut zip = ZipArchive::new(BufReader::new(File::open(&bundle).unwrap())).unwrap();
    let json = String::from_utf8(read_entry(&mut zip, MANIFEST, MAX_MANIFEST).unwrap()).unwrap();
    for secret in ["secret-endpoint", "private-header", "private-query"] {
        assert!(!json.contains(secret));
    }
    assert!(json.contains("stargazers_count"));
    assert!(
        load_from_path(saved.saved_path().unwrap()).unwrap().areas[0]
            .source
            .widget
            .custom
            .as_ref()
            .unwrap()
            .api
            .is_some()
    );
    let untrusted = folder.path().join("external.dayframe");
    fixture(&untrusted, cfg.clone(), 1, None);
    let root = folder.path().join("imported");
    let name = import(&root, &untrusted).unwrap();
    let (items, _) = store::load(&root, &cfg);
    let design = &items
        .iter()
        .find(|item| item.name() == name)
        .unwrap()
        .design;
    assert!(crate::data::api::bindings(design).next().is_none());
}

#[test]
fn custom_demo_round_trip() {
    use crate::config::custom::{Bounds, Definition, Element, Kind as ElementKind};
    use crate::config::AreaRect;
    let temp = tempdir().unwrap();
    let mut cfg = AppConfig {
        resolution: Resolution {
            width: 1920,
            height: 1080,
        },
        ..Default::default()
    };
    apply(&mut cfg, Preset::Forest);
    let mut stats = Definition::example();
    stats.id = "repo".into();
    stats.elements[0].rect = Bounds {
        x: 136,
        y: 32,
        w: 448,
        h: 76,
    };
    let mut logo = Element::new(5, ElementKind::Image);
    logo.rect = Bounds {
        x: 48,
        y: 34,
        w: 72,
        h: 72,
    };
    logo.image = Some(Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/dayframe-icon.png"));
    stats.elements.push(logo);
    let mut tasks = Definition::blank();
    tasks.id = "agenda".into();
    tasks.name = "今日计划".into();
    tasks.sample = serde_json::json!({"tasks":["整理本周反馈","绘制组件草图","导出第一张壁纸"]});
    let mut heading = Element::new(1, ElementKind::Text);
    heading.text = "今日计划".into();
    heading.rect = Bounds {
        x: 48,
        y: 28,
        w: 544,
        h: 70,
    };
    heading.size = 54;
    let mut list = Element::new(2, ElementKind::List);
    list.path = "tasks".into();
    list.rect = Bounds {
        x: 48,
        y: 108,
        w: 544,
        h: 180,
    };
    list.size = 42;
    tasks.elements = vec![heading, list];
    for (row, def) in [(0, stats), (5, tasks)] {
        let mut area = crate::app::custom::instance(def);
        area.id = format!("custom-{row}");
        area.rect = AreaRect {
            col: 8,
            row,
            col_span: 4,
            row_span: 3,
        };
        cfg.areas.push(area);
    }
    let design = store::save(temp.path(), "山间工作台", &cfg).unwrap();
    let bundle = temp.path().join("Dayframe-0.3.0-Studio.dayframe");
    assert_eq!(
        export(design.saved_path().unwrap(), &bundle, true).unwrap(),
        1
    );
    let target = temp.path().join("import");
    let imported = import(&target, &bundle).unwrap();
    let (items, warning) = store::load(&target, &cfg);
    assert!(warning.is_none());
    let restored = &items
        .iter()
        .find(|item| item.name() == imported)
        .unwrap()
        .design;
    let mut model = RenderModel::from_config(restored);
    model.today = chrono::NaiveDate::from_ymd_opt(2026, 12, 28).unwrap();
    let image = render_to_image(&model).unwrap();
    let mut reference = RenderModel::from_config(&cfg);
    reference.today = model.today;
    assert!(image == render_to_image(&reference).unwrap());
    // Optional development output, kept outside the user's templates.
    if let Some(dir) = std::env::var_os("DAYFRAME_DEMO_DIR") {
        let dir = PathBuf::from(dir);
        fs::create_dir_all(&dir).unwrap();
        image.save(dir.join("Dayframe-0.3.0-Studio.png")).unwrap();
        fs::copy(&bundle, dir.join(bundle.file_name().unwrap())).unwrap();
    }
}

#[test]
fn custom_template_preserves_images_and_accepts_v1_designs() {
    use crate::config::custom::{Definition, Element, Kind as ElementKind};
    let source = tempdir().unwrap();
    let target = tempdir().unwrap();
    let bundle = target.path().join("card.dayframe");
    let mut cfg = config();
    cfg.version = 1;
    fixture(&bundle, cfg.clone(), 1, None);
    import(target.path(), &bundle).unwrap();
    cfg.version = crate::config::CURRENT_CONFIG_VERSION;
    background(source.path(), &mut cfg);
    let mut custom = Definition::example();
    let mut picture = Element::new(5, ElementKind::Image);
    let Wallpaper::File(file) = std::mem::take(&mut cfg.appearance.wallpaper) else {
        panic!()
    };
    picture.image = Some(file);
    custom.elements.push(picture);
    cfg.areas[0].source.kind = SourceKind::Custom;
    cfg.areas[0].source.widget.custom = Some(Box::new(custom));
    let saved = store::save(source.path(), "统计看板", &cfg).unwrap();
    let before = render_to_image(&RenderModel::from_config(&cfg)).unwrap();
    assert_eq!(
        export(saved.saved_path().unwrap(), &bundle, true).unwrap(),
        1
    );
    source.close().unwrap();
    let name = import(target.path(), &bundle).unwrap();
    let (list, warning) = store::load(target.path(), &cfg);
    assert!(warning.is_none());
    let restored = &list
        .iter()
        .find(|entry| entry.name() == name)
        .unwrap()
        .design;
    let after = render_to_image(&RenderModel::from_config(restored)).unwrap();
    assert!(before == after);
    assert!(restored.areas[0]
        .source
        .widget
        .custom
        .as_ref()
        .unwrap()
        .elements[4]
        .image
        .as_ref()
        .unwrap()
        .is_file());
}

#[test]
fn portable_round_trip_keeps_pixels_after_removing_all_source_files() {
    let first = tempdir().unwrap();
    let second = tempdir().unwrap();
    let transfer = tempdir().unwrap();
    let bundle = transfer.path().join("旅行.dayframe");
    let mut original = config();
    background(first.path(), &mut original);
    let mut fonts = eframe::egui::FontDefinitions::default()
        .font_data
        .into_values()
        .filter(|face| ab_glyph::FontRef::try_from_slice(&face.font).is_ok());
    let base = first.path().join("一号字体.ttf");
    let local = first.path().join("二号字体.otf");
    fs::write(&base, fonts.next().unwrap().font).unwrap();
    fs::write(&local, fonts.next().unwrap().font).unwrap();
    original.appearance.style.font = Some(base.clone());
    for (i, font) in [base.clone(), local.clone(), local.clone()]
        .into_iter()
        .enumerate()
    {
        original.areas[i].source.widget.style = Some(Box::new(CardStyle {
            font: Some(font),
            ..original.appearance.style.clone()
        }));
    }
    let saved = store::save(first.path(), "工作日", &original).unwrap();
    let before = render_to_image(&RenderModel::from_config(&original)).unwrap();
    let resized = AppConfig::default();
    let (list, _) = store::load(first.path(), &resized);
    let fitted = list.last().unwrap();
    assert_ne!(fitted.design.resolution, original.resolution);
    assert_eq!(
        export(fitted.saved_path().unwrap(), &bundle, true).unwrap(),
        3
    );
    let mut archive = ZipArchive::new(BufReader::new(File::open(&bundle).unwrap())).unwrap();
    assert_eq!(archive.len(), 4);
    let manifest =
        String::from_utf8(read_entry(&mut archive, MANIFEST, MAX_MANIFEST).unwrap()).unwrap();
    assert!(!manifest.contains("私人照片") && !manifest.contains("号字体"));
    assert_eq!(
        load_from_path(saved.saved_path().unwrap()).unwrap(),
        saved.design
    );
    drop(archive);
    first.close().unwrap();
    assert!(!base.exists() && !local.exists());

    let root = second.path().join("模板中心");
    assert_eq!(import(&root, &bundle).unwrap(), "工作日");
    assert_eq!(import(&root, &bundle).unwrap(), "工作日 (2)");
    assert_eq!(fs::read_dir(root.join("assets")).unwrap().count(), 3);
    transfer.close().unwrap();
    let (list, warning) = store::load(&root, &original);
    assert!(warning.is_none());
    let item = list.iter().find(|entry| entry.name() == "工作日").unwrap();
    assert_eq!(item.theme, Theme::Mine);
    let stored = load_from_path(item.saved_path().unwrap()).unwrap();
    assert_eq!(stored.resolution, original.resolution);
    assert_eq!(stored.grid, original.grid);
    let mut restored = config();
    item.install(&mut restored).unwrap();
    let mut refs = 0;
    visit_paths(&mut restored, |path, kind| {
        refs += 1;
        assert!(path.is_absolute() && path.starts_with(root.join("assets")) && path.is_file());
        if kind == Kind::Font {
            assert!(crate::render::fonts::load(path).is_some());
            assert!(is_managed_asset(path));
            let label = crate::app::styling::font_name(Some(path));
            assert_ne!(
                Some(label.as_str()),
                path.file_stem().and_then(|s| s.to_str())
            );
        }
        Ok(())
    })
    .unwrap();
    assert_eq!(refs, 5);
    let copy = second.path().join("再次分享.dayframe");
    assert_eq!(export(item.saved_path().unwrap(), &copy, true).unwrap(), 3);
    item.remove().unwrap();
    assert!(before == render_to_image(&RenderModel::from_config(&restored)).unwrap());
}

#[test]
fn builtins_stay_portable_and_optional_fonts_and_credentials_are_removed() {
    let dir = tempdir().unwrap();
    let mut cfg = config();
    cfg.schedule.enabled = true;
    cfg.appearance.style.font = Some(dir.path().join("missing.ttf"));
    let src = &mut cfg.areas[0].source;
    src.widget.style = Some(Box::new(cfg.appearance.style.clone()));
    src.kind = SourceKind::HttpJson;
    src.url = "https://secret.example/secret-token".into();
    src.headers
        .insert("Authorization".into(), "secret-token".into());
    cfg.areas[1]
        .source
        .query
        .insert("token".into(), "secret-token".into());
    let entry = store::save(dir.path(), "分享", &cfg).unwrap();
    let package = dir.path().join("design.dayframe");
    fs::write(&package, b"previous content").unwrap();
    assert!(export(entry.saved_path().unwrap(), &package, true).is_err());
    assert_eq!(fs::read(&package).unwrap(), b"previous content");
    assert_eq!(
        export(entry.saved_path().unwrap(), &package, false).unwrap(),
        0
    );
    let mut archive = ZipArchive::new(BufReader::new(File::open(&package).unwrap())).unwrap();
    let manifest =
        String::from_utf8(read_entry(&mut archive, MANIFEST, MAX_MANIFEST).unwrap()).unwrap();
    assert!(!manifest.contains("secret") && !manifest.contains("missing.ttf"));
    let root = dir.path().join("target");
    import(&root, &package).unwrap();
    let (items, _) = store::load(&root, &cfg);
    let imported = &items.last().unwrap().design;
    assert_eq!(imported.areas[0].source.kind, SourceKind::Empty);
    assert_eq!(imported.areas[0].title, cfg.areas[0].title);
    assert_eq!(imported.appearance.wallpaper, cfg.appearance.wallpaper);
    assert!(!imported.schedule.enabled);
    assert!(imported.appearance.style.font.is_none());
    assert!(imported.areas[0]
        .source
        .widget
        .style
        .as_ref()
        .unwrap()
        .font
        .is_none());
}

fn fixture(path: &Path, design: AppConfig, version: u32, extra: Option<(&str, &[u8])>) {
    let mut zip = ZipWriter::new(File::create(path).unwrap());
    zip.start_file(MANIFEST, options()).unwrap();
    serde_json::to_writer(
        &mut zip,
        &Manifest {
            format: "dayframe".into(),
            version,
            design,
        },
    )
    .unwrap();
    if let Some((name, bytes)) = extra {
        zip.start_file(name, options()).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap();
}

#[test]
fn rejects_external_paths_bad_hashes_unlisted_entries_and_invalid_media() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("templates");
    let bundle = dir.path().join("bad.dayframe");
    let junk = b"not an image or a font";
    let mut cfg = config();
    for bad in [
        "../file.png",
        r"C:\other\font.ttf",
        r"\\server\fonts\a.ttf",
        "assets/../secret.ttf",
    ] {
        cfg.appearance.style.font = Some(bad.into());
        fixture(&bundle, cfg.clone(), 1, None);
        assert!(import(&root, &bundle).is_err());
    }
    let mut cfg = config();
    fixture(&bundle, cfg.clone(), 1, Some(("extra.txt", junk)));
    assert!(import(&root, &bundle).is_err());
    fixture(&bundle, cfg.clone(), 99, None);
    assert!(import(&root, &bundle).is_err());
    for ext in ["png", "ttf"] {
        let path = format!("assets/{}", filename(junk, ext));
        if ext == "png" {
            cfg.appearance.wallpaper = Wallpaper::File(path.clone().into());
        } else {
            cfg = config();
            cfg.appearance.style.font = Some(path.clone().into());
        }
        for extra in [
            None,
            Some((path.as_str(), &junk[..])),
            Some((path.as_str(), &b"tampered"[..])),
        ] {
            fixture(&bundle, cfg.clone(), 1, extra);
            assert!(import(&root, &bundle).is_err());
        }
    }
    assert!(
        !root.join("assets").exists() || fs::read_dir(root.join("assets")).unwrap().count() == 0
    );
    assert!(store::load(&root, &config())
        .0
        .iter()
        .all(|item| item.theme != Theme::Mine));
}

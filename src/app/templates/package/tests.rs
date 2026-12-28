use super::*;
use crate::app::templates::{apply, Preset, Theme};
use crate::config::{CardStyle, Resolution};
use crate::render::{render_to_image, RenderModel};
use tempfile::tempdir;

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

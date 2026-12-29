use super::*;
use crate::app::archive::{filename, options, read_entry, MANIFEST, MAX_MANIFEST};
use crate::app::custom::{instance, Action, Library, Studio};
use crate::config::{
    api::Binding,
    custom::{Bounds, Element, Kind as ElementKind},
    AppConfig, CardStyle, GridConfig, Resolution,
};
use crate::render::{render_to_image, RenderModel};
use std::{
    fs::{self, File},
    io::{BufReader, Write},
};
use tempfile::tempdir;
use zip::{ZipArchive, ZipWriter};

fn look() -> Look {
    Look {
        style: CardStyle {
            accent: [93, 224, 193],
            panel_color: [20, 31, 55],
            opacity: 96,
            ..Default::default()
        },
        panel: true,
        font_px: None,
    }
}

fn with_picture(path: PathBuf) -> Definition {
    let mut def = Definition::example();
    def.elements[0].rect = Bounds {
        x: 138,
        y: 32,
        w: 454,
        h: 76,
    };
    let mut logo = Element::new(5, ElementKind::Image);
    logo.rect = Bounds {
        x: 48,
        y: 34,
        w: 72,
        h: 72,
    };
    logo.image = Some(path);
    def.elements.push(logo);
    def
}

fn render(def: &Definition, look: &Look) -> image::RgbaImage {
    let mut area = instance(def.clone());
    look.apply(&mut area.source.widget);
    let cfg = AppConfig {
        resolution: Resolution {
            width: 960,
            height: 480,
        },
        grid: GridConfig {
            columns: 4,
            rows: 2,
            margin: 0,
            gap: 0,
        },
        areas: vec![area],
        ..Default::default()
    };
    render_to_image(&RenderModel::from_config(&cfg)).unwrap()
}

#[test]
fn standalone_demo_round_trip() {
    let dir = tempdir().unwrap();
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/dayframe-icon.png");
    let def = with_picture(src);
    let file = dir.path().join("Dayframe-0.3.0-Repo.dfwidget");
    assert_eq!(
        export(def.clone(), look(), &file, Options::default()).unwrap(),
        1
    );
    let imported = import(&dir.path().join("widgets"), &file).unwrap();
    let preview = render(&imported.widget, &imported.look);
    assert!(preview == render(&def, &look()));
    if let Some(output) = std::env::var_os("DAYFRAME_DEMO_DIR") {
        let output = PathBuf::from(output);
        fs::create_dir_all(&output).unwrap();
        fs::copy(&file, output.join(file.file_name().unwrap())).unwrap();
        preview
            .save(output.join("Dayframe-0.3.0-Repo.png"))
            .unwrap();
    }
}

#[test]
fn portable_assets_reopen_without_originals_and_duplicate_names_do_not_overwrite() {
    let source = tempdir().unwrap();
    let destination = tempdir().unwrap();
    let transfer = tempdir().unwrap();
    let file = transfer.path().join("组件.DFWIDGET");
    let root = destination.path().join("组件库");
    let image = source.path().join("私有图片.png");
    image::RgbaImage::from_pixel(20, 20, image::Rgba([238, 181, 60, 255]))
        .save(&image)
        .unwrap();
    let mut def = with_picture(image.clone());
    let mut other = def.elements.last().unwrap().clone();
    other.id += 1;
    other.rect.x = 518;
    other.image = Some(source.path().join("第二份.png"));
    fs::copy(image, other.image.as_ref().unwrap()).unwrap();
    def.elements.push(other);
    def.name = "长".repeat(40);
    def.id = "local-source-id".into();
    def.sample["name"] = "Field notes".into();
    def.sample["extra"] = serde_json::json!([0, false, {"x":"保留"}]);
    let font = source.path().join("私有字体.ttf");
    let face = eframe::egui::FontDefinitions::default()
        .font_data
        .into_values()
        .find(|face| ab_glyph::FontRef::try_from_slice(&face.font).is_ok())
        .unwrap();
    fs::write(&font, face.font).unwrap();
    let mut original = look();
    original.style.font = Some(font);
    original.style.font_scale = 112;
    let expected = render(&def, &original);
    def.api = Some(Binding {
        url: "https://example.com/private-data".into(),
        query: [("q".into(), "secret-query".into())].into(),
        headers: [("Authorization".into(), "secret-token".into())].into(),
        ..Default::default()
    });
    assert_eq!(
        export(
            def.clone(),
            original,
            &file,
            Options {
                fonts: true,
                online: false
            }
        )
        .unwrap(),
        2
    );
    source.close().unwrap();
    {
        let mut zip = ZipArchive::new(BufReader::new(File::open(&file).unwrap())).unwrap();
        assert_eq!(zip.len(), 3);
        let json =
            String::from_utf8(read_entry(&mut zip, MANIFEST, MAX_MANIFEST).unwrap()).unwrap();
        for secret in [
            "私有",
            "第二份",
            "local-source-id",
            "private-data",
            "secret-query",
            "secret-token",
            "Authorization",
        ] {
            assert!(!json.contains(secret));
        }
    }
    let mut library = Library::open(root.clone());
    let mut saved = vec![];
    for _ in 0..2 {
        let pkg = import(&root, &file).unwrap();
        assert_eq!(pkg.widget.sample, def.sample);
        assert!(pkg.widget.api.is_none());
        let copy = library.import(pkg.widget, pkg.look).unwrap();
        assert_ne!(copy.id, def.id);
        saved.push(copy);
    }
    assert_ne!(saved[0].id, saved[1].id);
    assert_eq!(saved[0].name, def.name);
    assert!(saved[1].name.ends_with(" (2)"));
    assert_eq!(saved[1].name.chars().count(), 40);
    assert_eq!(fs::read_dir(root.join("assets")).unwrap().count(), 2);
    transfer.close().unwrap();
    let mut studio = Studio::with_library(&Default::default(), None, Library::open(root.clone()));
    assert_eq!(studio.library.items.len(), 2);
    let index = studio
        .library
        .items
        .iter()
        .position(|s| s.def.id == saved[0].id)
        .unwrap();
    studio.act(Action::Open(index), false, &AppConfig::default());
    let placed = studio.as_area();
    let settings = placed.source.widget;
    let imported = settings.custom.as_deref().unwrap();
    let actual = Look::capture(&settings, &CardStyle::default());
    let font = actual.style.font.as_deref().unwrap();
    assert!(font.starts_with(root.join("assets")));
    assert!(crate::render::fonts::load(font).is_some());
    assert!(render(imported, &actual) == expected);
    let again = destination.path().join("again.dfwidget");
    assert_eq!(
        export(
            imported.clone(),
            actual,
            &again,
            Options {
                fonts: true,
                online: false
            }
        )
        .unwrap(),
        2
    );
    studio.act(Action::Remove, true, &AppConfig::default());
    assert!(imported.elements[4].image.as_ref().unwrap().is_file());
}

#[test]
fn font_is_optional_and_export_failure_preserves_previous_package() {
    let temp = tempdir().unwrap();
    let file = temp.path().join("test.dfwidget");
    let mut skin = look();
    skin.style.font = Some(temp.path().join("missing.ttf"));
    let def = Definition::example();
    assert_eq!(
        export(def.clone(), skin.clone(), &file, Options::default()).unwrap(),
        0
    );
    let before = fs::read(&file).unwrap();
    assert!(export(
        def,
        skin,
        &file,
        Options {
            fonts: true,
            online: false
        }
    )
    .is_err());
    assert!(export(
        with_picture(temp.path().join("missing.png")),
        look(),
        &file,
        Options::default()
    )
    .is_err());
    assert_eq!(fs::read(&file).unwrap(), before);
    assert!(import(temp.path(), &file)
        .unwrap()
        .look
        .style
        .font
        .is_none());
    assert!(export(
        Definition::example(),
        look(),
        &file.with_extension("dayframe"),
        Options::default()
    )
    .is_err());
}

fn fixture(file: &Path, manifest: &Manifest, assets: &[(&str, &[u8])]) {
    let mut zip = ZipWriter::new(File::create(file).unwrap());
    zip.start_file(MANIFEST, options()).unwrap();
    serde_json::to_writer(&mut zip, manifest).unwrap();
    for (path, bytes) in assets {
        zip.start_file(*path, options()).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap();
}

#[test]
fn standalone_card_recovers_both_sources_and_requires_confirmation_before_use() {
    use crate::app::custom::Event;
    use crate::data::api::{self, Report};
    let dir = tempdir().unwrap();
    let file = dir.path().join("news.dfwidget");
    let mut def = Definition::example();
    let main = Binding {
        url: "https://example.com/news".into(),
        query: [
            ("day".into(), "{date}".into()),
            ("lang".into(), "en".into()),
        ]
        .into(),
        parameters: [(
            "lang".into(),
            crate::config::api::Parameter {
                label: "语言".into(),
                choices: "中文=zh\n英文=en".into(),
            },
        )]
        .into(),
        refresh_daily: true,
        plain_text: true,
        ..Default::default()
    };
    let linked = Binding {
        url: "https://feeds.example.com/other".into(),
        ..Default::default()
    };
    def.api = Some(main.clone());
    def.linked_area = "other".into();
    def.elements[0].path = "={text} · {$linked.title}".into();
    let mut source = Definition::example();
    source.api = Some(linked.clone());
    let mut profile = AppConfig::default();
    profile.areas.clear();
    assert!(portable(&def, &profile).is_err());
    let mut area = instance(source);
    area.id = "other".into();
    profile.areas.push(area);
    let card = portable(&def, &profile).unwrap();
    assert!(card.linked_area.is_empty());
    assert_eq!(def.linked_area, "other");
    export(
        card,
        look(),
        &file,
        Options {
            online: true,
            fonts: false,
        },
    )
    .unwrap();
    let root = dir.path().join("receiver");
    let imported = import(&root, &file).unwrap();
    Library::open(root.clone())
        .import(imported.widget, imported.look)
        .unwrap();
    let mut studio = Studio::with_library(&Default::default(), None, Library::open(root));
    let mut blank = AppConfig::default();
    blank.areas.clear();
    studio.act(Action::Open(0), false, &blank);
    assert_eq!(studio.draft.api.as_ref(), Some(&main));
    assert_eq!(studio.draft.linked_api.as_ref(), Some(&linked));
    assert!(api::bindings(&studio.preview_config(&blank))
        .next()
        .is_none());
    assert!(matches!(
        studio.act(Action::Apply, false, &blank),
        Event::Stay
    ));
    assert!(matches!(studio.pending.take(), Some(Action::Apply)));
    assert!(matches!(
        studio.act(Action::Apply, true, &blank),
        Event::Apply
    ));
    let mut placed = studio.as_area();
    placed.id = "new-card".into();
    blank.areas.push(placed);
    let response = |data| Report {
        data: Some(std::sync::Arc::new(data)),
        ..Report::failed("")
    };
    let a = response(serde_json::json!({"text":"First"}));
    let b = response(serde_json::json!({"title":"Second"}));
    let snap = api::snapshots(&blank, |api| Some(if *api == main { &a } else { &b }));
    let view = crate::data::fields::project(
        &snap.primary["new-card"],
        None,
        Some(&snap.linked["new-card"]),
        chrono::Local::now().date_naive(),
    );
    assert_eq!(studio.draft.elements[0].lines(&view), ["First · Second"]);
    let offline = dir.path().join("offline.dfwidget");
    export(studio.draft, look(), &offline, Options::default()).unwrap();
    assert_eq!(
        import(dir.path(), &offline)
            .unwrap()
            .widget
            .connections()
            .count(),
        0
    );
}

#[test]
fn unsafe_bindings_cannot_enter_online_widget_in_either_direction() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("blocked.dfwidget");
    let options = Options {
        online: true,
        fonts: false,
    };
    for linked in [true, false] {
        let mut widget = Definition::example();
        let binding = Some(Binding {
            url: "https://example.com/news".into(),
            headers: [("Authorization".into(), "private".into())].into(),
            ..Default::default()
        });
        if linked {
            widget.linked_api = binding
        } else {
            widget.api = binding
        }
        assert!(export(widget.clone(), look(), &path, options).is_err());
        let mut pkg = Manifest {
            format: FORMAT.into(),
            version: 2,
            widget,
            look: look(),
        };
        fixture(&path, &pkg, &[]);
        assert!(import(dir.path(), &path).is_err());
        pkg.version = 1;
        fixture(&path, &pkg, &[]);
        assert_eq!(
            import(dir.path(), &path)
                .unwrap()
                .widget
                .connections()
                .count(),
            0
        );
    }
}

#[test]
fn reject_invalid_manifests_external_files_and_damaged_assets_before_publishing() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("library");
    let file = dir.path().join("bad.dfwidget");
    let mut pkg = Manifest {
        format: FORMAT.into(),
        version: 2,
        widget: Definition::example(),
        look: look(),
    };
    fixture(&file, &pkg, &[]);
    assert!(import(&root, &file).is_err());
    pkg.version = 1;
    pkg.format = "dayframe".into();
    fixture(&file, &pkg, &[]);
    assert!(import(&root, &file).is_err());
    pkg.format = FORMAT.into();
    pkg.look.style.opacity = 200;
    fixture(&file, &pkg, &[]);
    assert!(import(&root, &file).is_err());
    pkg.look = look();
    for path in [
        "../other.ttf",
        "https://example.com/font.ttf",
        r"C:\other.ttf",
    ] {
        pkg.look.style.font = Some(path.into());
        fixture(&file, &pkg, &[]);
        assert!(import(&root, &file).is_err());
    }
    pkg.look = look();
    let name = format!("assets/{}", filename(b"bad", "png"));
    pkg.widget = with_picture(PathBuf::from(&name));
    for bytes in [b"bad".as_slice(), b"tampered"] {
        fixture(&file, &pkg, &[(&name, bytes)]);
        assert!(import(&root, &file).is_err());
    }
    pkg.widget = Definition::example();
    fixture(&file, &pkg, &[("../unreferenced.png", b"extra")]);
    assert!(import(&root, &file).is_err());
    assert!(!dir.path().join("unreferenced.png").exists());
    assert!(
        !root.join("assets").exists() || fs::read_dir(root.join("assets")).unwrap().count() == 0
    );
    pkg.widget.api = Some(Binding {
        url: "https://example.com/untrusted".into(),
        ..Default::default()
    });
    fixture(&file, &pkg, &[]);
    assert!(import(&root, &file).unwrap().widget.api.is_none());
}

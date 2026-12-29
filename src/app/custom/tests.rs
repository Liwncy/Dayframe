use super::*;
use crate::config::{load_from_path, save_to_path, validate_config};
use egui::{Event as Input, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape};

fn frame(
    ctx: &Context,
    studio: &mut Studio,
    size: egui::Vec2,
    events: Vec<Input>,
) -> egui::FullOutput {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
        events,
        ..Default::default()
    };
    ctx.run(input, |ctx| {
        studio.show(ctx, &AppConfig::default());
    })
}

fn press(pos: Pos2, pressed: bool) -> Input {
    Input::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::default(),
    }
}

#[test]
fn dropped_package_keeps_dirty_drafts_and_only_replaces_clean_previews() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("旅行.dfwidget");
    let mut def = Definition::example();
    def.name = "旅行".into();
    let style = crate::config::CardStyle {
        accent: [59, 129, 200],
        ..Default::default()
    };
    let look = Look::capture(&Default::default(), &style);
    package::export(def, look.clone(), &path, package::Options::default()).unwrap();
    let ctx = Context::default();
    let mut s = Studio::with_library(&ctx, None, Library::open(folder.path().join("widgets")));
    let size = vec2(1024., 720.);
    let drop_file = |s: &mut Studio| {
        let _ = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                dropped_files: vec![egui::DroppedFile {
                    path: Some(path.clone()),
                    ..Default::default()
                }],
                ..Default::default()
            },
            |ctx| {
                s.show(ctx, &AppConfig::default());
            },
        );
        assert!(s.transfer.is_some());
        let until = std::time::Instant::now() + std::time::Duration::from_secs(8);
        while s.transfer.is_some() {
            assert!(std::time::Instant::now() < until);
            std::thread::sleep(std::time::Duration::from_millis(5));
            frame(&ctx, s, size, vec![]);
        }
        assert!(s.error.is_none(), "{:?}", s.error);
    };
    s.draft.name = "还在编辑的草稿".into();
    let before = s.draft.clone();
    drop_file(&mut s);
    assert_eq!(s.draft, before);
    assert_eq!(s.library.items.len(), 1);
    s.act(Action::Example, true, &AppConfig::default());
    drop_file(&mut s);
    assert_eq!(s.draft.name, "旅行 (2)");
    assert_eq!(s.look, Some(look));
    assert_eq!(s.library.items.len(), 2);
    assert_eq!(s.editing.as_ref(), Some(&s.draft.id));
}

#[test]
fn online_widget_review_is_opt_in_and_exposes_the_request_before_export() {
    let root = tempfile::tempdir().unwrap();
    let ctx = Context::default();
    crate::ui::configure_context(&ctx);
    let size = vec2(1024., 660.);
    let mut s = Studio::with_library(&ctx, None, Library::open(root.path().into()));
    let url = "https://example.org/weather";
    s.draft.api = Some(crate::config::api::Binding {
        url: url.into(),
        query: [("city".into(), "潍坊".into())].into(),
        ..Default::default()
    });
    s.sharing = Some(Default::default());
    let pos = |out: &egui::FullOutput, label: &str| {
        out.shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                Shape::Text(g) if g.galley.text() == label => {
                    assert!(
                        shape.clip_rect.contains_rect(g.visual_bounding_rect()),
                        "clipped {label}"
                    );
                    Some(g.visual_bounding_rect().center())
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing {label}"))
    };
    frame(&ctx, &mut s, size, vec![]);
    let out = frame(&ctx, &mut s, size, vec![]);
    assert!(!s.sharing.unwrap().online);
    let checkbox = pos(&out, "包含公开 API 绑定");
    for pressed in [true, false] {
        frame(
            &ctx,
            &mut s,
            size,
            vec![Input::PointerMoved(checkbox), press(checkbox, pressed)],
        );
    }
    assert!(s.sharing.unwrap().online);
    frame(&ctx, &mut s, size, vec![]);
    let out = frame(&ctx, &mut s, size, vec![]);
    for label in [url, "city = 潍坊", "导出联网组件包"] {
        pos(&out, label);
    }
}

#[test]
fn export_review_can_be_cancelled_without_changing_a_draft() {
    let root = tempfile::tempdir().unwrap();
    let ctx = Context::default();
    crate::ui::configure_context(&ctx);
    let size = vec2(1024., 660.);
    let mut s = Studio::with_library(&ctx, None, Library::open(root.path().into()));
    s.draft.name = "待导出".into();
    let before = s.draft.clone();
    frame(&ctx, &mut s, size, vec![]);
    for label in ["导出", "取消"] {
        frame(&ctx, &mut s, size, vec![]);
        let out = frame(&ctx, &mut s, size, vec![]);
        let pos = out
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                Shape::Text(g) if g.galley.text() == label => {
                    assert!(shape.clip_rect.contains_rect(g.visual_bounding_rect()));
                    Some(g.visual_bounding_rect().center())
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing {label}"));
        for pressed in [true, false] {
            frame(
                &ctx,
                &mut s,
                size,
                vec![Input::PointerMoved(pos), press(pos, pressed)],
            );
        }
        assert_eq!(
            s.sharing,
            (label == "导出").then_some(package::Options::default())
        );
    }
    assert_eq!(s.draft, before);
    assert!(s.transfer.is_none());
    assert_eq!(root.path().read_dir().unwrap().count(), 0);
}

#[test]
fn simulated_pointer_drag_is_one_edit_and_undo_redo_use_key_events() {
    let root = tempfile::tempdir().unwrap();
    let ctx = Context::default();
    crate::ui::configure_context(&ctx);
    let mut studio = Studio::with_library(&ctx, None, Library::open(root.path().into()));
    let size = vec2(1320., 790.);
    for dims in [vec2(800., 600.), size] {
        frame(&ctx, &mut studio, dims, vec![]);
        let out = frame(&ctx, &mut studio, dims, vec![]);
        for shape in out.shapes {
            if let Shape::Text(label) = shape.shape {
                let text = label.galley.text();
                if matches!(
                    text,
                    "返回" | "新建" | "插入画布" | "保存到库" | "示例 JSON" | "导入" | "导出"
                ) {
                    assert!(
                        shape.clip_rect.contains_rect(label.visual_bounding_rect()),
                        "clipped {text} at {dims:?}"
                    );
                }
            }
        }
    }
    let out = frame(&ctx, &mut studio, size, vec![]);
    let start = out
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            Shape::Rect(r) if r.stroke.color == LILAC && r.stroke.width == 1.5 => {
                Some(r.rect.center())
            }
            _ => None,
        })
        .unwrap();
    let before = studio.draft.clone();
    frame(
        &ctx,
        &mut studio,
        size,
        vec![Input::PointerMoved(start), press(start, true)],
    );
    for delta in [12., 21., 30.] {
        frame(
            &ctx,
            &mut studio,
            size,
            vec![Input::PointerMoved(start + vec2(delta, delta))],
        );
    }
    let end = start + vec2(30., 30.);
    frame(&ctx, &mut studio, size, vec![press(end, false)]);
    assert!(studio.draft.elements[0].rect.x > before.elements[0].rect.x);
    assert_eq!(studio.undo.len(), 1);
    let after = studio.draft.clone();
    for (key, expected) in [(Key::Z, &before), (Key::Y, &after)] {
        frame(
            &ctx,
            &mut studio,
            size,
            vec![Input::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::CTRL | Modifiers::COMMAND,
            }],
        );
        assert_eq!(&studio.draft, expected);
    }
}

#[test]
fn library_and_wallpaper_copies_have_independent_lifetimes() {
    let root = tempfile::tempdir().unwrap();
    let ctx = Context::default();
    let mut cfg = AppConfig::default();
    cfg.areas.clear();
    let mut s = Studio::with_library(&ctx, None, Library::open(root.path().join("library")));
    s.act(Action::Save, false, &cfg);
    assert!(s.error.is_none());
    let saved = s.draft.clone();
    for id in ["one", "two"] {
        assert!(matches!(s.act(Action::Apply, false, &cfg), Event::Apply));
        let mut area = instance(s.draft.clone());
        area.id = id.into();
        area.rect = templates::placement(&cfg, area.rect).unwrap();
        cfg.areas.push(area);
    }
    let before = cfg.clone();
    let mut edit = Studio::with_library(
        &ctx,
        Some(("one".into(), saved.clone())),
        Library::open(root.path().join("library")),
    );
    edit.draft.sample["name"] = "Changed".into();
    assert!(matches!(edit.act(Action::Back, false, &cfg), Event::Stay));
    assert!(matches!(edit.act(Action::Back, true, &cfg), Event::Cancel));
    assert_eq!(cfg, before);
    cfg.areas[0].source.widget.custom = Some(Box::new(edit.draft));
    validate_config(&cfg).unwrap();
    let path = root.path().join("profile.json");
    save_to_path(&cfg, &path).unwrap();
    s.act(Action::Remove, true, &cfg);
    assert!(s.library.items.is_empty());
    let restored = load_from_path(&path).unwrap();
    assert_eq!(restored, cfg);
    assert_eq!(
        restored.areas[1].source.widget.custom.as_deref(),
        Some(&saved)
    );
    assert_eq!(
        restored.areas[0]
            .source
            .widget
            .custom
            .as_ref()
            .unwrap()
            .sample["name"],
        "Changed"
    );
}

use super::*;

#[test]
fn removing_a_query_field_also_removes_its_control() {
    let dir = tempfile::tempdir().unwrap();
    let mut studio =
        Studio::with_library(&Context::default(), None, Library::open(dir.path().into()));
    studio.open_api();
    let panel = studio.network.as_mut().unwrap();
    panel.input.url = "https://example.org/data".into();
    panel.query = "location=杭州\ncount=2".into();
    panel.input.parameters.insert(
        "location".into(),
        crate::config::api::Parameter {
            label: "地区".into(),
            ..Default::default()
        },
    );
    assert_eq!(panel.binding().unwrap().parameters.len(), 1);
    panel.query = "count=2".into();
    assert!(panel.binding().unwrap().parameters.is_empty());
}

#[test]
fn failed_test_without_cache_stays_visible_in_panel() {
    let ctx = Context::default();
    let temp = tempfile::tempdir().unwrap();
    let mut studio = Studio::with_library(&ctx, None, Library::open(temp.path().into()));
    studio.open_api();
    let panel = studio.network.as_mut().unwrap();
    panel.input.url = "https://example.com/stats".into();
    panel.input.cache = false;
    let (tx, rx) = std::sync::mpsc::channel();
    panel.pending = Some((panel.binding().unwrap(), rx));
    tx.send(Report::failed("HTTP 403")).unwrap();
    let _ = ctx.run(Default::default(), |ctx| studio.network_editor(ctx));
    let (_, result) = studio.network.unwrap().result.unwrap();
    assert_eq!(result.error.as_deref(), Some("HTTP 403"));
}

#[test]
fn point_select_nested_field_and_apply_does_not_persist_live_payload() {
    use egui::{Event as Input, PointerButton, Pos2, RawInput, Rect, Shape};
    let ctx = Context::default();
    crate::ui::configure_context(&ctx);
    let temp = tempfile::tempdir().unwrap();
    let mut studio = Studio::with_library(&ctx, None, Library::open(temp.path().into()));
    studio.open_api();
    let panel = studio.network.as_mut().unwrap();
    panel.input.url = "https://example.com/stats".into();
    let binding = panel.binding().unwrap();
    let report = Report {
        data: Some(serde_json::json!({"items":[{"label":"live-only-value"}]}).into()),
        status: Some(200),
        error: None,
        attempts: 1,
        updated: Some(chrono::Local::now()),
        ..Report::failed("")
    };
    panel.result = Some((binding, report));
    panel.tested = true;
    let cfg = AppConfig::default();
    let frame = |studio: &mut Studio, events: Vec<Input>| {
        ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1320., 790.))),
                events,
                ..Default::default()
            },
            |ctx| {
                studio.show(ctx, &cfg);
            },
        )
    };
    frame(&mut studio, vec![]);
    for label in ["items.0.label", "使用接口"] {
        let out = frame(&mut studio, vec![]);
        let pos = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Text(g) if g.galley.text().starts_with(label) => {
                    Some(g.visual_bounding_rect().center())
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing {label}"));
        for pressed in [true, false] {
            frame(
                &mut studio,
                vec![
                    Input::PointerMoved(pos),
                    Input::PointerButton {
                        pos,
                        pressed,
                        button: PointerButton::Primary,
                        modifiers: Default::default(),
                    },
                ],
            );
        }
    }
    assert!(studio.network.is_none());
    assert_eq!(studio.draft.elements[0].path, "items.0.label");
    assert!(studio.take_tested().is_some());
    assert!(studio.draft.api.is_some());
    assert!(!serde_json::to_string(&studio.draft)
        .unwrap()
        .contains("live-only-value"));
    studio.history(false);
    assert!(studio.draft.api.is_none());
    assert_eq!(studio.draft.elements[0].path, "name");
}

#[test]
fn query_header_and_field_selection_can_be_edited_without_touching_examples() {
    assert!(pairs("a=1\na=2", "参数").is_err());
    assert!(pairs("invalid", "请求头").is_err());
    assert_eq!(pairs("X-Key=a=b", "请求头").unwrap()["X-Key"], "a=b");
    let ctx = Context::default();
    let temp = tempfile::tempdir().unwrap();
    let mut studio = Studio::with_library(&ctx, None, Library::open(temp.path().into()));
    let before = studio.draft.clone();
    studio.open_api();
    let panel = studio.network.as_mut().unwrap();
    panel.input.url = "https://example.com/data".into();
    panel.query = "page=1".into();
    let old = panel.binding().unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    panel.pending = Some((old.clone(), rx));
    panel.query = "page=2".into();
    tx.send(Report::failed("ignored")).unwrap();
    panel.poll(&ctx);
    assert!(panel.result.is_none());
    assert_eq!(studio.draft, before);
}

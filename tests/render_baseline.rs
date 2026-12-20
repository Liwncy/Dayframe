use std::path::PathBuf;

use dayframe::config::Resolution;
use dayframe::render::{render_to_image, RenderModel};

fn baseline_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/baselines/blank-320x200.png")
}

#[test]
fn blank_render_matches_baseline_png() {
    let rendered = render_to_image(&RenderModel::new(Resolution {
        width: 320,
        height: 200,
    }))
    .expect("blank render should succeed");
    let path = baseline_path();

    if std::env::var("UPDATE_BASELINE").as_deref() == Ok("1") {
        rendered.save(&path).expect("baseline should be writable");
    }

    let baseline = image::open(&path)
        .expect("baseline PNG should exist")
        .to_rgba8();
    assert_eq!(baseline.dimensions(), rendered.dimensions());
    assert_eq!(baseline.as_raw(), rendered.as_raw());
}

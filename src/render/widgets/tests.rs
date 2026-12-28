use crate::config::{
    parse_json, validate_config, AppConfig, CardStyle, GridConfig, Resolution, SourceKind,
};
use crate::render::{png::render_over, RenderModel};
use image::{Rgba, RgbaImage};

#[test]
fn narrow_cards_keep_dates_attribution_and_cached_times_intact() {
    let book = crate::render::text::FontBook::system_default();
    let fallback = book.font.as_ref().expect("a rendering font");
    let mono = std::env::var_os("WINDIR")
        .map(|root| std::path::PathBuf::from(root).join("Fonts/consola.ttf"));
    for font in [None, mono.as_deref()] {
        for (w, h) in [(170., 200.), (240., 92.), (560., 195.)] {
            let mut surface = RgbaImage::new(w as u32, h as u32);
            let card = super::Card {
                canvas: &mut surface,
                font: super::Faces::new(font, fallback),
                w,
                h,
                scale: 1.35,
                text: super::WHITE,
                muted: super::WHITE,
                accent: super::WHITE,
                on_accent: super::DARK,
            };
            let unit = (w / 2.6).min(h);
            for (line, desired, available) in [
                ("Open-Meteo", unit * 0.14, w * 0.37),
                ("缓存  12-28 14:30", unit * 0.147, w * 0.475),
                ("下一次放假 · 10 月 1 日", unit * 0.181, w * 0.69),
                ("中秋节还有 123 天", unit * 0.277, w * 0.69),
                ("-12° / -10°", unit * 0.18, w * 0.31),
            ] {
                let fitted = card.fit_size(line, desired, available);
                assert!(fitted * card.scale >= 2. && fitted <= desired);
                assert!(card.measure(line, fitted) <= available, "{line}");
                if card.measure(line, desired) <= available {
                    assert_eq!(fitted, desired);
                }
            }
        }
    }
}

fn profile() -> AppConfig {
    let mut cfg = AppConfig {
        resolution: Resolution {
            width: 800,
            height: 600,
        },
        grid: GridConfig {
            columns: 6,
            rows: 3,
            gap: 0,
            margin: 20,
        },
        ..AppConfig::default()
    };
    cfg.areas[0].source.kind = SourceKind::FixedText;
    cfg.areas[0].source.widget.text = "Aa".into();
    cfg
}

fn render(cfg: &AppConfig, width: u32) -> RgbaImage {
    let size = Resolution {
        width,
        height: width * 3 / 4,
    };
    let model = RenderModel::at_size(cfg, size);
    let bg = RgbaImage::from_pixel(size.width, size.height, Rgba([0, 0, 0, 255]));
    render_over(&model, bg).unwrap()
}

#[test]
fn old_flat_colors_survive_and_new_styles_round_trip() {
    let mut value = serde_json::to_value(profile()).unwrap();
    value["appearance"] = serde_json::json!({"opacity":38,"accent":[77,120,196],"dim":11});
    let mut cfg = parse_json(&value.to_string()).unwrap();
    assert_eq!(cfg.appearance.style.opacity, 38);
    assert_eq!(cfg.appearance.style.accent, [77, 120, 196]);
    assert_eq!(cfg.appearance.style.font_scale, 100);
    assert!(!cfg.appearance.style.glass);
    let widget = &mut cfg.areas[0].source.widget;
    widget.font_px = Some(114);
    widget.style = Some(Box::new(CardStyle {
        glass: true,
        blur_px: 48,
        text_color: [40, 100, 250],
        font: Some("custom.ttf".into()),
        ..CardStyle::default()
    }));
    assert_eq!(
        parse_json(&serde_json::to_string(&cfg).unwrap()).unwrap(),
        cfg
    );
}

#[test]
fn invalid_style_limits_are_rejected() {
    let mut cfg = profile();
    cfg.appearance.style.font_scale = 0;
    cfg.areas[0].source.widget.style = Some(Box::new(CardStyle {
        blur_px: 81,
        ..Default::default()
    }));
    cfg.areas[0].source.widget.font_px = Some(2048);
    assert_eq!(validate_config(&cfg).unwrap_err().issues.len(), 3);
}

#[test]
fn glass_filters_background_only_inside_the_rounded_surface() {
    let mut cfg = profile();
    cfg.areas[0].title.clear();
    cfg.areas[0].source.widget.text.clear();
    cfg.appearance.style.opacity = 0;
    let bg = RgbaImage::from_fn(800, 600, |x, _| {
        if x % 2 == 0 {
            Rgba([255; 4])
        } else {
            Rgba([0, 0, 0, 255])
        }
    });
    let frame = |cfg: &AppConfig| render_over(&RenderModel::from_config(cfg), bg.clone()).unwrap();
    assert!(frame(&cfg) == bg);
    cfg.appearance.style.glass = true;
    let filtered = frame(&cfg);
    for (x, y) in [(12, 12), (22, 22), (781, 350)] {
        assert_eq!(filtered.get_pixel(x, y), bg.get_pixel(x, y));
    }
    let center = filtered.get_pixel(400, 300);
    assert!((90..170).contains(&center[0]));
    assert_eq!(center[3], 255);
    cfg.areas[0].source.widget.panel = false;
    assert!(frame(&cfg) == bg);
}

#[test]
fn widget_tint_overrides_global_and_can_be_removed() {
    let mut cfg = profile();
    cfg.appearance.style.opacity = 100;
    cfg.appearance.style.panel_color = [60, 70, 80];
    let color = |cfg: &AppConfig| render(cfg, 800).get_pixel(400, 100).0;
    assert_eq!(color(&cfg), [60, 70, 80, 255]);
    cfg.areas[0].source.widget.style = Some(Box::new(CardStyle {
        opacity: 100,
        panel_color: [91, 55, 88],
        ..Default::default()
    }));
    assert_eq!(color(&cfg), [91, 55, 88, 255]);
    cfg.areas[0].source.widget.style = None;
    assert_eq!(color(&cfg), [60, 70, 80, 255]);
}

#[test]
fn exported_png_keeps_saved_styles_and_matches_the_rendered_pixels() {
    let mut cfg = profile();
    cfg.appearance.style.glass = true;
    cfg.appearance.style.opacity = 39;
    cfg.areas[0].source.widget.font_px = Some(90);
    cfg.areas[0].source.widget.text = "Dayframe · 个性化".into();
    let saved = parse_json(&serde_json::to_string(&cfg).unwrap()).unwrap();
    let model = RenderModel::from_config(&saved);
    let file =
        std::env::temp_dir().join(format!("dayframe-style-check-{}.png", std::process::id()));
    crate::render::render_to_path(&model, &file).unwrap();
    let exported = image::open(&file).unwrap().into_rgba8();
    std::fs::remove_file(file).unwrap();
    assert!(exported == crate::render::render_to_image(&RenderModel::from_config(&cfg)).unwrap());
}

#[test]
fn text_responds_to_scale_pixel_size_and_font_fallback() {
    let mut cfg = profile();
    cfg.areas[0].source.widget.panel = false;
    cfg.appearance.style.text_color = [255, 0, 0];
    let rows = |img: &RgbaImage| {
        img.rows()
            .filter(|row| row.clone().any(|p| p[0] > 128))
            .count()
    };
    let before = render(&cfg, 800);
    assert!(rows(&before) > 10);
    assert!(before.pixels().all(|p| p[1] == 0 && p[2] == 0));
    cfg.appearance.style.font = Some(std::env::temp_dir().join("dayframe-not-a-font.ttf"));
    assert!(before == render(&cfg, 800));
    cfg.appearance.style.font_scale = 150;
    assert!(rows(&render(&cfg, 800)) > rows(&before));
    cfg.areas[0].source.widget.font_px = Some(42);
    let full = rows(&render(&cfg, 800));
    assert!(full < rows(&before));
    assert!(full.abs_diff(2 * rows(&render(&cfg, 400))) <= 3);
}

#[cfg(windows)]
#[test]
fn latin_font_changes_digits_but_retains_chinese_glyphs() {
    let mut cfg = profile();
    let Some(root) = std::env::var_os("WINDIR") else {
        return;
    };
    let latin = std::path::PathBuf::from(root)
        .join("Fonts")
        .join("georgia.ttf");
    if !latin.is_file() {
        return;
    }
    cfg.areas[0].source.widget.text = "天气预报".into();
    let chinese = render(&cfg, 800);
    cfg.appearance.style.font = Some(latin);
    assert!(chinese == render(&cfg, 800));
    cfg.areas[0].source.widget.text = "12.28".into();
    let digits = render(&cfg, 800);
    cfg.appearance.style.font = None;
    assert!(digits != render(&cfg, 800));
}

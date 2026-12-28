use std::path::PathBuf;

use eframe::egui;
use tracing::{info, warn};

/// Applies the Dayframe visual language and installs a CJK fallback font when
/// the operating system provides one. egui's built-in font only covers Latin
/// and a small emoji set, so Chinese labels otherwise render as tofu boxes.
pub fn configure_context(context: &egui::Context) {
    apply_visuals(context);
    if install_cjk_fallback(context) {
        info!("installed a system CJK font fallback for the editor UI");
    } else {
        warn!("no CJK font was found, non-Latin UI text may render as tofu boxes");
    }
}

/// Re-applies the application visuals after the native integration has had a
/// chance to synchronize its system theme.
pub fn enforce_visuals(context: &egui::Context) {
    apply_visuals(context);
}

use egui::{vec2, Color32 as Color, FontId, RichText, Stroke, Ui};

pub const BG: Color = Color::from_rgb(18, 19, 25);
pub const RAIL: Color = Color::from_rgb(27, 28, 36);
pub const TILE: Color = Color::from_rgb(38, 40, 51);
pub const LINE: Color = Color::from_rgb(51, 53, 66);
pub const HOVER: Color = Color::from_rgb(53, 55, 71);
pub const TEXT: Color = Color::from_rgb(238, 239, 248);
pub const DIM: Color = Color::from_rgb(161, 165, 185);
pub const LILAC: Color = Color::from_rgb(178, 167, 255);
pub const ACTIVE: Color = Color::from_rgb(53, 49, 83);
pub const MINT: Color = Color::from_rgb(112, 216, 190);
pub const RED: Color = Color::from_rgb(255, 133, 145);
pub const PRIMARY: Color = Color::from_rgb(109, 91, 232);

fn apply_visuals(context: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.override_text_color = Some(TEXT);
    v.panel_fill = RAIL;
    v.window_fill = RAIL;
    v.faint_bg_color = TILE;
    v.extreme_bg_color = BG;
    v.code_bg_color = BG;
    v.hyperlink_color = LILAC;
    v.error_fg_color = RED;
    v.selection.bg_fill = PRIMARY;
    v.selection.stroke = Stroke::new(1_f32, Color::WHITE);
    for (widget, fill, border) in [
        (&mut v.widgets.noninteractive, RAIL, LINE),
        (&mut v.widgets.inactive, TILE, LINE),
        (&mut v.widgets.hovered, HOVER, LILAC),
        (&mut v.widgets.active, ACTIVE, LILAC),
        (&mut v.widgets.open, ACTIVE, LILAC),
    ] {
        widget.bg_fill = fill;
        widget.weak_bg_fill = fill;
        widget.bg_stroke = Stroke::new(1_f32, border);
        widget.fg_stroke = Stroke::new(1.4_f32, TEXT);
        widget.rounding = egui::Rounding::same(6.);
        widget.expansion = 0.;
    }
    v.widgets.noninteractive.fg_stroke = Stroke::new(1_f32, DIM);
    v.slider_trailing_fill = true;
    context.style_mut(|s| {
        s.spacing.item_spacing = vec2(8., 8.);
        s.spacing.button_padding = vec2(10., 6.);
        s.spacing.interact_size.y = 30.;
        s.spacing.combo_width = 105.;
        s.spacing.slider_width = 98.;
        s.spacing.text_edit_width = 155.;
        s.spacing.window_margin = egui::Margin::same(16.);
        s.visuals = v;
        s.text_styles
            .insert(egui::TextStyle::Button, FontId::proportional(14.));
        s.text_styles
            .insert(egui::TextStyle::Body, FontId::proportional(14.));
        s.text_styles
            .insert(egui::TextStyle::Small, FontId::proportional(12.));
    });
}

pub fn heading(ui: &mut Ui, title: &str) {
    ui.label(RichText::new(title).size(16.).strong().color(TEXT));
}

pub fn caption(ui: &mut Ui, title: &str) {
    ui.label(RichText::new(title).size(13.).color(DIM));
}

pub fn divider(ui: &mut Ui) {
    ui.add_space(5.);
    ui.separator();
    ui.add_space(5.);
}

pub fn side_frame() -> egui::Frame {
    egui::Frame::none()
        .fill(RAIL)
        .inner_margin(egui::Margin::symmetric(16., 18.))
}

fn install_cjk_fallback(context: &egui::Context) -> bool {
    let Some((path, bytes)) = font_candidates().into_iter().find_map(|path| {
        let bytes = std::fs::read(&path).ok()?;
        // Validate the font before giving it to egui. This keeps an unusual
        // system font collection from making the whole window fail to start.
        ab_glyph::FontArc::try_from_vec(bytes.clone()).ok()?;
        Some((path, bytes))
    }) else {
        return false;
    };

    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "dayframe-system-cjk".to_owned(),
        egui::FontData::from_owned(bytes),
    );
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        if let Some(family_fonts) = fonts.families.get_mut(&family) {
            family_fonts.push("dayframe-system-cjk".to_owned());
        }
    }
    context.set_fonts(fonts);
    info!(font = %path.display(), "using system font fallback");
    true
}

fn font_candidates() -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(windows_directory) = std::env::var_os("WINDIR") {
        let directory = PathBuf::from(windows_directory).join("Fonts");
        candidates.extend([
            directory.join("msyh.ttc"),
            directory.join("Deng.ttf"),
            directory.join("simsun.ttc"),
        ]);
    }
    candidates.extend([
        PathBuf::from("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc"),
        PathBuf::from("/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc"),
        PathBuf::from("/System/Library/Fonts/PingFang.ttc"),
    ]);
    candidates
}

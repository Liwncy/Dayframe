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

fn apply_visuals(context: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.override_text_color = Some(egui::Color32::from_rgb(226, 232, 240));
    visuals.panel_fill = egui::Color32::from_rgb(15, 23, 34);
    visuals.window_fill = egui::Color32::from_rgb(11, 18, 29);
    visuals.faint_bg_color = egui::Color32::from_rgb(27, 39, 55);
    visuals.extreme_bg_color = egui::Color32::from_rgb(8, 14, 23);
    visuals.code_bg_color = egui::Color32::from_rgb(20, 31, 45);
    visuals.hyperlink_color = egui::Color32::from_rgb(106, 173, 255);
    visuals.warn_fg_color = egui::Color32::from_rgb(245, 190, 92);
    visuals.error_fg_color = egui::Color32::from_rgb(248, 113, 113);
    visuals.selection.bg_fill = egui::Color32::from_rgb(37, 99, 235);
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(147, 197, 253));
    visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(30, 41, 59);
    visuals.widgets.inactive.fg_stroke =
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(203, 213, 225));
    visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(42, 58, 80);
    visuals.widgets.active.bg_fill = egui::Color32::from_rgb(37, 99, 235);
    visuals.widgets.noninteractive.bg_fill = egui::Color32::from_rgb(20, 30, 44);
    visuals.widgets.noninteractive.fg_stroke =
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(148, 163, 184));
    context.set_visuals(visuals.clone());

    let mut style = (*context.style()).clone();
    style.spacing.item_spacing = egui::vec2(10.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 7.0);
    style.spacing.interact_size.y = 30.0;
    style.visuals = visuals;
    context.set_style(style);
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
            directory.join("Deng.ttf"),
            directory.join("msyh.ttc"),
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

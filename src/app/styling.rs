use eframe::egui::{
    self, vec2, Align, Align2, Color32, FontId, Layout, RichText, Sense, Stroke, Ui,
};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use super::DayframeApp;
use crate::config::{AppConfig, Appearance, CardStyle};
use crate::layout::grid::GridGeometry;
use crate::render::{fonts, widgets};
use crate::ui::*;

impl DayframeApp {
    pub(super) fn set_font(&mut self, path: PathBuf) {
        if fonts::load(&path).is_none() {
            self.state
                .set_status("无法读取该字体，请使用本地 TTF、OTF 或 TTC 文件（至多 64 MB）");
            return;
        }
        let selected = self
            .state
            .editor
            .selected_area
            .as_deref()
            .and_then(|id| self.area_index(id));
        let cfg = &mut self.state.config.profile;
        if let Some(index) = selected {
            let style = cfg.areas[index]
                .source
                .widget
                .style
                .get_or_insert_with(|| Box::new(cfg.appearance.style.clone()));
            style.font = Some(path);
            self.component_style = true;
            self.state.set_status("已为所选组件应用字体");
        } else {
            cfg.appearance.style.font = Some(path);
            self.global_style = true;
            self.state.set_status("已更换全局字体");
        }
    }
}

pub(super) fn tabs(ui: &mut Ui, style: &mut bool, labels: [&str; 2]) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 35.), Sense::hover());
    ui.painter().rect_filled(rect, 8., BG);
    for (i, title) in labels.into_iter().enumerate() {
        let w = rect.width() / 2.;
        let r =
            egui::Rect::from_min_size(rect.min + vec2(i as f32 * w, 0.), vec2(w, rect.height()))
                .shrink(3.);
        let selected = *style == (i == 1);
        let response = ui
            .interact(r, ui.id().with(("tab", title)), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if response.clicked() {
            *style = i == 1;
        }
        if selected || response.hovered() {
            ui.painter()
                .rect_filled(r, 6., if selected { ACTIVE } else { TILE });
        }
        ui.painter().text(
            r.center(),
            Align2::CENTER_CENTER,
            title,
            FontId::proportional(14.),
            if selected { LILAC } else { DIM },
        );
    }
    ui.add_space(5.);
}

struct Palette {
    name: &'static str,
    panel: [u8; 3],
    text: [u8; 3],
    accent: [u8; 3],
    opacity: u8,
}

const PALETTES: [Palette; 4] = [
    Palette {
        name: "夜幕",
        panel: [12, 16, 36],
        text: [255, 255, 255],
        accent: [183, 204, 255],
        opacity: 46,
    },
    Palette {
        name: "晨雾",
        panel: [240, 246, 255],
        text: [24, 33, 57],
        accent: [70, 67, 177],
        opacity: 78,
    },
    Palette {
        name: "松石",
        panel: [8, 44, 48],
        text: [238, 255, 250],
        accent: [118, 238, 201],
        opacity: 65,
    },
    Palette {
        name: "晚霞",
        panel: [65, 29, 55],
        text: [255, 244, 233],
        accent: [255, 183, 143],
        opacity: 61,
    },
];

fn rgb([r, g, b]: [u8; 3]) -> Color32 {
    Color32::from_rgb(r, g, b)
}

fn palettes(ui: &mut Ui, style: &mut CardStyle) {
    let w = (ui.available_width() - 24.) / 4.;
    ui.horizontal(|ui| {
        for palette in &PALETTES {
            let (r, response) = ui.allocate_exact_size(vec2(w, 57.), Sense::click());
            let sample = egui::Rect::from_min_size(r.min, vec2(w, 36.));
            let selected = style.panel_color == palette.panel
                && style.accent == palette.accent
                && style.text_color == palette.text;
            let p = ui.painter();
            p.rect_filled(sample, 7., rgb(palette.panel));
            p.rect_stroke(
                sample.expand(1.),
                8.,
                Stroke::new(
                    1.5_f32,
                    if selected {
                        LILAC
                    } else if response.hovered() {
                        TEXT
                    } else {
                        LINE
                    },
                ),
            );
            p.text(
                sample.center() - vec2(3., 1.),
                Align2::CENTER_CENTER,
                "Aa",
                FontId::proportional(19.),
                rgb(palette.text),
            );
            p.circle_filled(
                sample.right_bottom() - vec2(7., 7.),
                3.3,
                rgb(palette.accent),
            );
            p.text(
                r.center_bottom(),
                Align2::CENTER_BOTTOM,
                palette.name,
                FontId::proportional(12.),
                if selected { LILAC } else { DIM },
            );
            if response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                style.panel_color = palette.panel;
                style.text_color = palette.text;
                style.accent = palette.accent;
                style.opacity = palette.opacity;
            }
        }
    });
}

fn choices() -> &'static [(&'static str, PathBuf)] {
    static FONTS: OnceLock<Vec<(&str, PathBuf)>> = OnceLock::new();
    FONTS.get_or_init(|| {
        let Some(root) = std::env::var_os("WINDIR") else {
            return vec![];
        };
        let dir = PathBuf::from(root).join("Fonts");
        [
            ("微软雅黑", "msyh.ttc"),
            ("微软雅黑 · 粗体", "msyhbd.ttc"),
            ("微软雅黑 · 细体", "msyhl.ttc"),
            ("等线", "Deng.ttf"),
            ("等线 · 粗体", "Dengb.ttf"),
            ("宋体", "simsun.ttc"),
            ("楷体", "simkai.ttf"),
            ("仿宋", "simfang.ttf"),
            ("黑体", "simhei.ttf"),
            ("幼圆", "simyou.ttf"),
            ("隶书", "simli.ttf"),
            ("Segoe UI", "segoeui.ttf"),
            ("Georgia", "georgia.ttf"),
            ("Consolas", "consola.ttf"),
        ]
        .into_iter()
        .map(|(name, file)| (name, dir.join(file)))
        .filter(|(_, p)| p.is_file())
        .collect()
    })
}

fn embedded_name(path: &Path) -> Option<String> {
    use ab_glyph::Font;
    let font = fonts::load(path)?;
    let face = ttf_parser::Face::parse(font.font_data(), 0).ok()?;
    face.names()
        .into_iter()
        .filter(|n| n.name_id == ttf_parser::name_id::FULL_NAME && n.is_unicode())
        .max_by_key(|n| match n.language_id {
            0x0804 => 2,
            0x0409 => 1,
            _ => 0,
        })?
        .to_string()
        .filter(|name| {
            !name.trim().is_empty() && name.len() <= 256 && !name.chars().any(char::is_control)
        })
}

pub(super) fn font_name(path: Option<&Path>) -> String {
    let Some(path) = path else {
        return "系统默认".into();
    };
    if super::templates::package::is_managed_asset(path) {
        return embedded_name(path).unwrap_or_else(|| "模板字体".into());
    }
    choices()
        .iter()
        .find(|(_, p)| p == path)
        .map(|(name, _)| *name)
        .or_else(|| path.file_stem()?.to_str())
        .unwrap_or("本地字体")
        .into()
}

fn font_controls(ui: &mut Ui, style: &mut CardStyle) -> bool {
    let browse = ui
        .horizontal(|ui| {
            let name = font_name(style.font.as_deref());
            let width = ui.available_width() - 62.;
            egui::ComboBox::from_id_salt("font")
                .width(width)
                .truncate()
                .selected_text(name)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut style.font, None, "系统默认");
                    for (name, path) in choices() {
                        if ui
                            .selectable_label(style.font.as_ref() == Some(path), *name)
                            .clicked()
                        {
                            style.font = Some(path.clone());
                        }
                    }
                });
            ui.button("导入")
                .on_hover_text("选择本地 TTF、OTF 或 TTC 字体，也可以将文件拖入窗口")
                .clicked()
        })
        .inner;
    if let Some(path) = &style.font {
        if fonts::load(path).is_none() {
            ui.colored_label(RED, "字体不可用，已回退到系统默认。请重新选择本地字体。");
        }
    }
    browse
}

fn value_slider<T: egui::emath::Numeric>(
    ui: &mut Ui,
    name: &str,
    value: &mut T,
    range: std::ops::RangeInclusive<T>,
    suffix: &str,
) {
    ui.horizontal(|ui| {
        ui.label(name);
        ui.spacing_mut().slider_width = (ui.available_width() - 67.).max(48.);
        ui.add(
            egui::Slider::new(value, range)
                .suffix(suffix)
                .clamping(egui::SliderClamping::Edits),
        );
    });
}

fn hex(rgb: [u8; 3]) -> String {
    format!("{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2])
}

fn parse_hex(input: &str) -> Option<[u8; 3]> {
    let raw = input.trim().trim_start_matches('#');
    if raw.len() != 6 || !raw.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let [_, r, g, b] = u32::from_str_radix(raw, 16).ok()?.to_be_bytes();
    Some([r, g, b])
}

fn color(ui: &mut Ui, label: &str, rgb: &mut [u8; 3]) {
    ui.push_id(label, |ui| {
        ui.horizontal(|ui| {
            ui.label(label);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let id = ui.id().with("hex");
                let mut edit = ui
                    .data(|d| d.get_temp::<String>(id))
                    .unwrap_or_else(|| hex(*rgb));
                let result = ui.add(
                    egui::TextEdit::singleline(&mut edit)
                        .id(id)
                        .char_limit(7)
                        .desired_width(64.)
                        .font(egui::TextStyle::Monospace),
                );
                if result.changed() {
                    if let Some(color) = parse_hex(&edit) {
                        *rgb = color;
                    }
                }
                if result.has_focus() {
                    ui.data_mut(|d| d.insert_temp(id, edit));
                } else {
                    ui.data_mut(|d| d.remove::<String>(id));
                }
                ui.label(RichText::new("#").color(DIM));
                ui.spacing_mut().interact_size =
                    vec2((ui.available_width() - 8.).clamp(28., 65.), 23.);
                ui.color_edit_button_srgb(rgb)
                    .on_hover_text("点击选色，或直接输入六位色值");
            });
        });
    });
}

fn edit(
    ui: &mut Ui,
    style: &mut CardStyle,
    local: Option<(&mut Option<u16>, f32, u16)>,
    panel: bool,
) -> bool {
    palettes(ui, style);
    divider(ui);
    heading(ui, "字体与字号");
    let browse = font_controls(ui, style);
    if let Some((px, base, max_px)) = local {
        let mut fixed = px.is_some();
        if ui.checkbox(&mut fixed, "按像素指定主字号").changed() {
            *px = fixed.then_some(
                (base * style.font_scale as f32 / 100.)
                    .round()
                    .clamp(8., max_px as f32) as u16,
            );
        }
        if let Some(px) = px {
            value_slider(ui, "字号", px, 8..=max_px, " px");
        } else {
            value_slider(ui, "字号", &mut style.font_scale, 60..=160, "%");
        }
    } else {
        value_slider(ui, "字号", &mut style.font_scale, 60..=160, "%");
    }
    divider(ui);
    heading(ui, "颜色");
    color(ui, "文字", &mut style.text_color);
    color(ui, "强调色", &mut style.accent);
    ui.add_enabled_ui(panel, |ui| {
        color(ui, "卡片底色", &mut style.panel_color);
        divider(ui);
        ui.horizontal(|ui| {
            heading(ui, "毛玻璃");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.checkbox(&mut style.glass, "启用");
            });
        });
        ui.add_enabled_ui(style.glass, |ui| {
            value_slider(ui, "模糊", &mut style.blur_px, 1..=80, " px");
        });
        value_slider(ui, "底色浓度", &mut style.opacity, 0..=100, "%");
    });
    browse
}

pub(super) fn global(ui: &mut Ui, look: &mut Appearance) -> bool {
    let browse = edit(ui, &mut look.style, None, true);
    value_slider(ui, "背景压暗", &mut look.dim, 0..=100, "%");
    if ui
        .button("重置全局样式")
        .on_hover_text("保留当前壁纸、布局和组件独立样式")
        .clicked()
    {
        look.style = CardStyle::default();
        look.dim = 0;
    }
    browse
}

pub(super) fn component(ui: &mut Ui, cfg: &mut AppConfig, index: usize) -> bool {
    let area = &mut cfg.areas[index];
    let grid = GridGeometry::new(
        cfg.resolution.width as f32,
        cfg.resolution.height as f32,
        cfg.resolution,
        cfg.grid,
    );
    let rect = grid.area_rect(area.rect);
    let settings = &mut area.source.widget;
    let base = widgets::base_size(area.source.kind, settings, rect.width, rect.height).max(1.);
    let max_px = (base * widgets::scale_limit(area.source.kind, settings, rect.height, base))
        .floor()
        .clamp(8., 1024.) as u16;
    let global = &cfg.appearance.style;
    let mut own = settings.style.is_some();
    ui.horizontal(|ui| {
        if ui
            .checkbox(&mut own, "独立样式")
            .on_hover_text("关闭后跟随全局样式")
            .changed()
        {
            settings.style = own.then(|| Box::new(global.clone()));
            settings.font_px = None;
        }
        ui.checkbox(&mut settings.panel, "显示卡片");
    });
    // A local edit starts with a snapshot of the global style; inspecting
    // a component alone must never create an override or dirty the profile.
    let mut local = settings.style.as_deref().unwrap_or(global).clone();
    let browse = edit(
        ui,
        &mut local,
        Some((&mut settings.font_px, base, max_px)),
        settings.panel,
    );
    if own || local != *global || settings.font_px.is_some() {
        settings.style = Some(Box::new(local));
    }
    if !own {
        caption(ui, "当前跟随全局，修改后单独生效。");
    } else if settings.font_px.is_some() {
        caption(
            ui,
            &format!("当前主字号上限 {max_px} px。拉大组件可容纳更大的文字。"),
        );
    } else {
        caption(ui, "字号按输出尺寸计算，空间不足时自动缩小或省略。");
    }
    browse
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inspecting_inherited_and_resized_styles_does_not_modify_the_profile() {
        let ctx = egui::Context::default();
        let mut cfg = AppConfig::default();
        super::super::templates::apply(&mut cfg, super::super::templates::Preset::Today);
        let before = cfg.clone();
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                component(ui, &mut cfg, 1);
            });
        });
        assert_eq!(cfg, before);
        let widget = &mut cfg.areas[1].source.widget;
        widget.style = Some(Box::default());
        widget.font_px = Some(980);
        let before = cfg.clone();
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                component(ui, &mut cfg, 1);
            });
        });
        assert_eq!(cfg, before);
    }
    #[test]
    fn rgb_round_trip() {
        assert_eq!(parse_hex("#74cDF2"), Some([116, 205, 242]));
        assert_eq!(parse_hex(&hex([1, 20, 255])), Some([1, 20, 255]));
        for invalid in ["", "1111", "FFFZAA", "测试"] {
            assert_eq!(parse_hex(invalid), None);
        }
    }
}

//! Component authors choose query keys. Recipients only edit values.
use crate::config::{
    api::{Binding, Parameter},
    custom::Definition,
};
use crate::ui::{caption, divider, heading, RED};
use eframe::egui::{self, Key, TextEdit, Ui};
use std::collections::BTreeMap;

pub(super) fn author(ui: &mut Ui, query: &BTreeMap<String, String>, binding: &mut Binding) {
    if query.is_empty() {
        return;
    }
    ui.collapsing("可配置参数", |ui| {
        caption(
            ui,
            "勾选允许使用者修改的查询项。查询参数的当前值会作为初始值随包分享。",
        );
        for (key, value) in query {
            ui.push_id(key, |ui| {
                let mut selected = binding.parameters.contains_key(key);
                if ui.checkbox(&mut selected, key).changed() {
                    if selected {
                        binding.parameters.insert(
                            key.clone(),
                            Parameter {
                                label: key.chars().take(40).collect(),
                                ..Default::default()
                            },
                        );
                    } else {
                        binding.parameters.remove(key);
                    }
                }
                if let Some(p) = binding.parameters.get_mut(key) {
                    caption(ui, "显示名称");
                    ui.add(
                        TextEdit::singleline(&mut p.label)
                            .char_limit(40)
                            .desired_width(f32::INFINITY),
                    );
                    caption(
                        ui,
                        "下拉选项 · 留空使用文本框。每行填写选项或「显示名=实际值」。",
                    );
                    ui.add(
                        TextEdit::multiline(&mut p.choices)
                            .hint_text("中文=zh\n英文=en")
                            .desired_rows(3)
                            .char_limit(8192)
                            .desired_width(f32::INFINITY),
                    );
                    if let Err(error) = p.validate(value) {
                        ui.colored_label(RED, error);
                    }
                }
            });
        }
    });
}

pub(super) fn available(def: &Definition) -> bool {
    def.connections().any(|b| !b.parameters.is_empty())
}

// The live canvas must not send one request per keystroke or save partial input.
fn live_text(ui: &mut Ui, value: &mut String) {
    let id = ui.make_persistent_id(("pending", value.as_str()));
    let mut draft = ui
        .data_mut(|data| data.get_temp::<String>(id))
        .unwrap_or_else(|| value.clone());
    let mut commit = false;
    let mut cancel = false;
    ui.horizontal(|ui| {
        let edit = ui.add(
            TextEdit::singleline(&mut draft)
                .id(id.with("input"))
                .desired_width((ui.available_width() - 65.).max(60.))
                .char_limit(128),
        );
        let valid = Parameter::valid_text(draft.trim());
        cancel = edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Escape));
        let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        commit = ui
            .add_enabled(valid && draft.trim() != value, egui::Button::new("确定"))
            .clicked()
            || (valid && enter);
    });
    if commit {
        *value = draft.trim().to_owned();
    }
    if commit || cancel || draft == *value {
        ui.data_mut(|data| data.remove::<String>(id));
    } else {
        if !Parameter::valid_text(draft.trim()) {
            ui.colored_label(RED, "请输入 1 至 128 个字符");
        } else {
            caption(ui, "按 Enter 或点「确定」刷新");
        }
        ui.data_mut(|data| data.insert_temp(id, draft));
    }
}

pub(super) fn controls(ui: &mut Ui, def: &mut Definition, live: bool) {
    if !available(def) {
        return;
    }
    heading(ui, "组件参数");
    fields(ui, def, live);
    if !live {
        caption(ui, "应用到画布后按新参数联网。");
    }
    divider(ui);
}

pub(super) fn fields(ui: &mut Ui, def: &mut Definition, live: bool) {
    for (linked, binding) in [(false, &mut def.api), (true, &mut def.linked_api)] {
        let Some(b) = binding.as_mut().filter(|b| !b.parameters.is_empty()) else {
            continue;
        };
        if let Ok(url) = reqwest::Url::parse(&b.url) {
            let role = if linked { "关联接口" } else { "提交至" };
            caption(
                ui,
                &format!("{role} {}", url.origin().ascii_serialization()),
            );
        }
        for (key, p) in &b.parameters {
            let Some(value) = b.query.get_mut(key) else {
                continue;
            };
            ui.push_id((&def.id, linked, &b.url, key), |ui| {
                ui.label(&p.label);
                if p.choices.trim().is_empty() {
                    if live {
                        live_text(ui, value);
                    } else {
                        ui.add(
                            TextEdit::singleline(value)
                                .desired_width(f32::INFINITY)
                                .char_limit(128),
                        );
                        if let Err(error) = p.validate(value) {
                            ui.colored_label(RED, error);
                        }
                    }
                } else {
                    let selected = p
                        .options()
                        .find(|(_, v)| *v == value)
                        .map_or("请选择", |(name, _)| name);
                    egui::ComboBox::from_id_salt("choice")
                        .selected_text(selected)
                        .width(ui.available_width())
                        .show_ui(ui, |ui| {
                            for (label, v) in p.options() {
                                ui.selectable_value(value, v.to_owned(), label);
                            }
                        });
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Context, Event, Modifiers, PointerButton, Pos2, RawInput, Shape};

    #[test]
    fn canvas_text_commits_once_and_dropdown_submits_the_mapped_value() {
        let ctx = Context::default();
        crate::ui::configure_context(&ctx);
        let mut widget = Definition::example();
        widget.api = Some(Binding {
            url: "https://example.org/test".into(),
            query: [
                ("city".into(), "杭州".into()),
                ("lang".into(), "zh".into()),
                ("count".into(), "2".into()),
            ]
            .into(),
            parameters: [
                (
                    "city".into(),
                    Parameter {
                        label: "城市".into(),
                        choices: String::new(),
                    },
                ),
                (
                    "lang".into(),
                    Parameter {
                        label: "语言".into(),
                        choices: "中文=zh\n英文=en".into(),
                    },
                ),
            ]
            .into(),
            ..Default::default()
        });
        let frame = |def: &mut Definition, events: Vec<Event>| {
            ctx.run(
                RawInput {
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::SidePanel::right("test")
                        .exact_width(238.)
                        .show(ctx, |ui| controls(ui, def, true));
                },
            )
        };
        let click = |def: &mut Definition, text: &str| {
            frame(def, vec![]);
            let out = frame(def, vec![]);
            let pos: Pos2 = out
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    Shape::Text(g) if g.galley.text() == text => {
                        Some(g.visual_bounding_rect().center())
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing {text}"));
            for pressed in [true, false] {
                frame(
                    def,
                    vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::default(),
                        },
                    ],
                );
            }
        };
        click(&mut widget, "杭州");
        let key = |key| Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::default(),
        };
        frame(&mut widget, vec![key(Key::End), Event::Text("市".into())]);
        assert_eq!(widget.api.as_ref().unwrap().query["city"], "杭州");
        frame(&mut widget, vec![key(Key::Enter)]);
        assert_eq!(widget.api.as_ref().unwrap().query["city"], "杭州市");
        click(&mut widget, "中文");
        click(&mut widget, "英文");
        let b = widget.api.unwrap();
        assert_eq!(b.query["lang"], "en");
        assert_eq!(b.query["count"], "2");
        b.validate().unwrap();
    }
}

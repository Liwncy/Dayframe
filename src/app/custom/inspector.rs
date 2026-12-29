use super::*;
use crate::config::custom::{MAX_SAMPLE, MIN_EDGE};
use egui::{DragValue, TextEdit};
use serde_json::Value;

fn text(ui: &mut Ui, value: &mut String, placeholder: &str) {
    ui.add(
        TextEdit::singleline(value)
            .hint_text(placeholder)
            .desired_width(f32::INFINITY),
    );
}

fn pair(ui: &mut Ui, values: [(&str, &mut u32, u32, u32); 2]) {
    let width = (ui.available_width() - 8.) * 0.5;
    ui.horizontal(|ui| {
        for (name, num, min, max) in values {
            ui.add_sized(
                [width, 28.],
                DragValue::new(num).range(min..=max).prefix(name),
            );
        }
    });
}

impl Studio {
    pub(super) fn library_ui(&mut self, ui: &mut Ui, action: &mut Option<Action>) {
        ui.horizontal(|ui| {
            heading(ui, "组件库");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if button(ui, Icon::Plus, "新建", Tone::Selected).clicked() {
                    *action = Some(Action::New);
                }
            });
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 5.;
            if button(ui, Icon::Upload, "导入", Tone::Plain)
                .on_hover_text("从 .dfwidget 组件包导入到库，也可直接拖入文件")
                .clicked()
            {
                self.pick_import(ui.ctx());
            }
            if button(ui, Icon::Download, "导出", Tone::Plain)
                .on_hover_text("分享当前草稿、样式、图片和示例数据")
                .clicked()
            {
                match self.draft.validate() {
                    Ok(()) => {
                        self.sharing = Some(Default::default());
                        self.error = None;
                        ui.ctx().request_repaint();
                    }
                    Err(e) => self.error = Some(e),
                }
            }
        });
        if ui
            .selectable_label(self.draft == Definition::example(), "仓库统计 · 示例")
            .clicked()
        {
            *action = Some(Action::Example);
        }
        if self.library.items.is_empty() {
            caption(ui, "保存到库后可在这里复用。");
        }
        for (i, d) in self.library.items.iter().enumerate() {
            if ui
                .add(egui::SelectableLabel::new(
                    self.editing.as_ref() == Some(&d.def.id),
                    &d.def.name,
                ))
                .clicked()
            {
                *action = Some(Action::Open(i));
            }
        }
        ui.horizontal_wrapped(|ui| {
            if button(ui, Icon::Copy, "副本", Tone::Plain)
                .on_hover_text("从当前设计创建副本")
                .clicked()
            {
                *action = Some(Action::Copy);
            }
            if self.editing.is_some()
                && button(ui, Icon::Bin, "", Tone::Danger)
                    .on_hover_text("从库中删除")
                    .clicked()
            {
                *action = Some(Action::Remove);
            }
        });
        divider(ui);
        heading(ui, "设计尺寸");
        let d = &mut self.draft;
        let size = (d.width, d.height);
        pair(
            ui,
            [
                ("宽 ", &mut d.width, 128, 2048),
                ("高 ", &mut d.height, 128, 2048),
            ],
        );
        if size != (d.width, d.height) {
            for e in &mut d.elements {
                e.rect.constrain(d.width, d.height);
            }
        }
        divider(ui);
        heading(ui, &format!("元素  {}", d.elements.len()));
        caption(ui, "上方图层优先显示");
        for e in d.elements.iter().rev() {
            let name = if !e.path.is_empty() {
                e.path.as_str()
            } else if e.kind == Kind::Image {
                e.image
                    .as_deref()
                    .and_then(|p| p.file_name()?.to_str())
                    .unwrap_or("")
            } else {
                e.text.lines().next().unwrap_or("")
            };
            let title = format!(
                "{}  {}",
                e.kind.label(),
                name.chars().take(10).collect::<String>()
            );
            if ui
                .push_id(e.id, |ui| {
                    ui.selectable_label(self.selected == Some(e.id), title)
                })
                .inner
                .clicked()
            {
                self.selected = Some(e.id);
            }
        }
    }

    pub(super) fn confirm(&mut self, ctx: &Context, profile: &AppConfig) -> Event {
        let deleting = matches!(self.pending, Some(Action::Remove));
        let applying = matches!(self.pending, Some(Action::Apply));
        let mut accept = false;
        let mut cancel = ctx.input(|i| i.key_pressed(Key::Escape));
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG))
            .show(ctx, |_| {});
        egui::Window::new("确认操作")
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .anchor(egui::Align2::CENTER_CENTER, vec2(0., 0.))
            .frame(side_frame().rounding(12.))
            .show(ctx, |ui| {
                if applying {
                    ui.set_width(390.);
                    heading(ui, "确认联网来源");
                    caption(ui, "此组件会访问以下来源并按设置刷新。请仅使用可信组件。");
                    egui::ScrollArea::vertical()
                        .max_height(180.)
                        .show(ui, |ui| {
                            for binding in self.draft.connections() {
                                if let Ok(url) = reqwest::Url::parse(&binding.url) {
                                    ui.add(
                                        egui::Label::new(url.origin().ascii_serialization()).wrap(),
                                    );
                                }
                                if let Some(image) = &binding.image {
                                    caption(ui, &format!("图片 · {}", image.origin));
                                }
                            }
                        });
                    ui.add_space(8.);
                    ui.horizontal(|ui| {
                        cancel |= button(ui, Icon::Back, "继续编辑", Tone::Plain).clicked();
                        let label = if self.target.is_some() {
                            "联网并应用"
                        } else {
                            "联网并插入"
                        };
                        accept = button(ui, Icon::Network, label, Tone::Action).clicked();
                    });
                    return;
                }
                heading(
                    ui,
                    if deleting {
                        "从库中删除此组件？"
                    } else {
                        "放弃未保存的修改？"
                    },
                );
                caption(
                    ui,
                    if deleting {
                        "已插入的壁纸副本会保留。"
                    } else {
                        "可返回编辑器，先将设计保存到组件库。"
                    },
                );
                ui.add_space(8.);
                ui.horizontal(|ui| {
                    cancel |= button(ui, Icon::Back, "继续编辑", Tone::Plain).clicked();
                    accept = button(
                        ui,
                        Icon::Bin,
                        if deleting {
                            "确认删除"
                        } else {
                            "放弃修改"
                        },
                        Tone::Danger,
                    )
                    .clicked();
                });
            });
        if accept || cancel {
            ctx.request_repaint();
            let choice = self.pending.take().unwrap();
            if accept {
                return self.act(choice, true, profile);
            }
        }
        Event::Stay
    }

    pub(super) fn inspector(&mut self, ui: &mut Ui, profile: &AppConfig) {
        crate::app::parameters::controls(ui, &mut self.draft, false);
        ui.collapsing("组件数据 · 合并列表与关联", |ui| {
            let d = &mut self.draft;
            let mut on = d.merge.is_some();
            if ui.checkbox(&mut on, "合并列表").changed() {
                d.merge = on.then(Default::default);
            }
            if let Some(m) = &mut d.merge {
                caption(
                    ui,
                    "每行一个数组路径，data.* 取该对象下所有数组，空白取根数组",
                );
                ui.add(
                    TextEdit::multiline(&mut m.paths)
                        .desired_rows(2)
                        .desired_width(f32::INFINITY),
                );
                caption(ui, "列表项文字字段");
                text(ui, &mut m.field, "例 title，字符串数组留空");
                caption(ui, "排序字段");
                text(ui, &mut m.sort, "例 time，留空保持原顺序");
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(&mut m.descending, "降序");
                    ui.checkbox(&mut m.distinct, "文字去重");
                });
                ui.add(
                    DragValue::new(&mut m.limit)
                        .range(1..=12)
                        .prefix("最多 ")
                        .suffix(" 条"),
                );
                caption(ui, "列表绑定 $list，单行绑定 $list.0，数量用 $count。");
            }
            caption(ui, "引用另一张卡的接口响应");
            if let Some(api) = &d.linked_api {
                caption(ui, "组件包附带的关联接口");
                ui.add(egui::Label::new(&api.url).wrap());
                if ui.button("移除关联接口").clicked() {
                    d.linked_api = None;
                }
            } else {
                let name = profile
                    .areas
                    .iter()
                    .find(|a| a.id == d.linked_area)
                    .map(|a| a.title.as_str())
                    .unwrap_or("不关联");
                egui::ComboBox::from_id_salt("linked-area")
                    .selected_text(name)
                    .width(ui.available_width())
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut d.linked_area, String::new(), "不关联");
                        for area in &profile.areas {
                            if area.enabled
                                && Some(&area.id) != self.target.as_ref()
                                && area
                                    .source
                                    .widget
                                    .custom
                                    .as_ref()
                                    .is_some_and(|v| v.api.is_some())
                            {
                                ui.selectable_value(
                                    &mut d.linked_area,
                                    area.id.clone(),
                                    &area.title,
                                );
                            }
                        }
                    });
                caption(ui, "关联字段以 $linked. 开头，不会重复请求。");
            }
        });
        let live = self.current_report().and_then(|r| r.data.clone());
        if self.draft.api.is_some() {
            caption(
                ui,
                &self
                    .current_report()
                    .map(|r| r.summary())
                    .unwrap_or_else(|| "离线示例 · 点击「已绑定 API」可测试接口".into()),
            );
        }
        let Some(i) = self.index() else {
            heading(ui, "元素属性");
            caption(ui, "选择画布中的元素，或在左侧选择图层。");
            return;
        };
        let d = &mut self.draft;
        let data = live.as_deref().unwrap_or(&d.sample);
        let view = crate::data::fields::project(
            data,
            d.merge.as_ref(),
            self.linked.as_deref(),
            chrono::Local::now().date_naive(),
        );
        let data = &view;
        let e = &mut d.elements[i];
        heading(ui, &format!("{}属性", e.kind.label()));
        caption(ui, "位置与大小");
        let b = &mut e.rect;
        pair(
            ui,
            [
                ("X  ", &mut b.x, 0, d.width - b.w),
                ("Y  ", &mut b.y, 0, d.height - b.h),
            ],
        );
        pair(
            ui,
            [
                ("宽  ", &mut b.w, MIN_EDGE, d.width - b.x),
                ("高  ", &mut b.h, MIN_EDGE, d.height - b.y),
            ],
        );
        divider(ui);
        if e.kind == Kind::Image {
            if let Some(remote) = d.api.as_ref().and_then(|api| api.image.as_ref()) {
                let mut on = e.path == remote.path;
                if ui.checkbox(&mut on, "使用接口图片").changed() {
                    e.path = if on {
                        remote.path.clone()
                    } else {
                        String::new()
                    };
                }
                caption(ui, "加载失败时显示下方本地图片。");
            } else {
                caption(ui, "可在「绑定 API」中指定图片网址字段。");
            }
            caption(ui, "图片等比居中，可直接拖入文件。");
            #[cfg(windows)]
            if button(ui, Icon::Upload, "选择本地图片", Tone::Selected).clicked() {
                if let Some(path) = preview::choose_image() {
                    e.image = Some(path);
                }
            }
            if let Some(path) = &e.image {
                ui.add(egui::Label::new(path.display().to_string()).truncate())
                    .on_hover_text(path.display().to_string());
            }
        } else {
            if e.kind != Kind::Progress {
                ui.add(
                    DragValue::new(&mut e.size)
                        .range(8..=512)
                        .prefix("字号  ")
                        .suffix(" px"),
                );
            }
            let mut override_color = e.color.is_some();
            ui.horizontal(|ui| {
                if ui.checkbox(&mut override_color, "单独设色").changed() {
                    e.color = override_color.then_some([175, 167, 255]);
                }
                if let Some(c) = &mut e.color {
                    ui.color_edit_button_srgb(c);
                }
            });
            caption(ui, "未单独设色时跟随组件样式。");
            divider(ui);
            // Clearing the text while typing a replacement must not close the field.
            let path_id = ui.make_persistent_id(("binding-path", e.id));
            let editing = ui.memory(|m| m.has_focus(path_id));
            let mut bind = !e.path.is_empty() || editing;
            ui.horizontal(|ui| {
                ui.selectable_value(&mut bind, false, "固定内容");
                ui.selectable_value(&mut bind, true, "JSON 字段");
            });
            if !bind {
                e.path.clear();
                if e.kind == Kind::List {
                    ui.add(
                        TextEdit::multiline(&mut e.text)
                            .desired_rows(4)
                            .desired_width(f32::INFINITY)
                            .hint_text("每行一项，最多显示 12 行"),
                    );
                } else {
                    text(
                        ui,
                        &mut e.text,
                        if e.kind == Kind::Progress {
                            "当前值"
                        } else {
                            "文字内容"
                        },
                    );
                }
            } else {
                if e.path.is_empty() && !editing {
                    e.path = fields(data)
                        .into_iter()
                        .find(|f| f.valid)
                        .map(|f| f.path)
                        .unwrap_or_else(|| "value".into());
                }
                ui.add(
                    TextEdit::singleline(&mut e.path)
                        .id(path_id)
                        .desired_width(f32::INFINITY)
                        .hint_text("例 items.0.name"),
                );
                fields_picker(ui, data, &mut e.path);
                ui.collapsing("拼接字段与日期", |ui| {
                    caption(
                        ui,
                        "输入 ={city} {temp}° 拼接文字。arr.[date].value 按今天匹配 date 字段。",
                    );
                    caption(
                        ui,
                        "={name|slice:0:12} 取前 12 字，={name|trim:市} 去掉末尾的市。",
                    );
                });
                if e.kind != Kind::Progress {
                    caption(ui, "字段缺失时");
                    text(ui, &mut e.fallback, "留空则隐藏文字");
                }
            }
            if e.kind == Kind::Progress {
                ui.add(
                    DragValue::new(&mut e.maximum)
                        .prefix("目标值  ")
                        .range(1..=u32::MAX),
                );
                if let Some(v) = e.progress(data) {
                    ui.colored_label(MINT, format!("当前进度 {:.1}%", v * 100.));
                } else {
                    caption(ui, "没有有效数值，进度条将隐藏。");
                }
            } else {
                caption(ui, "前缀与后缀");
                text(ui, &mut e.prefix, "前缀");
                text(ui, &mut e.suffix, "后缀");
                ui.checkbox(&mut e.group_digits, "整数使用千位分隔符");
            }
        }
        divider(ui);
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(i + 1 < d.elements.len(), egui::Button::new("上移一层"))
                .clicked()
            {
                d.elements.swap(i, i + 1);
            }
            if ui
                .add_enabled(i > 0, egui::Button::new("下移一层"))
                .clicked()
            {
                d.elements.swap(i, i - 1);
            }
        });
        ui.horizontal_wrapped(|ui| {
            if button(ui, Icon::Copy, "复制", Tone::Plain).clicked() {
                self.add(
                    self.draft.elements[i].kind,
                    Some(self.draft.elements[i].clone()),
                );
            }
            if button(ui, Icon::Bin, "删除", Tone::Danger).clicked() {
                self.delete_element();
            }
        });
    }

    pub(super) fn data_editor(&mut self, ctx: &Context) {
        let input = self.json.as_mut().unwrap();
        let mut cancel = ctx.input(|i| i.key_pressed(Key::Escape));
        let mut apply = ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::S));
        let mut parsed = None;
        egui::TopBottomPanel::top("sample-nav")
            .exact_height(60.)
            .frame(
                egui::Frame::none()
                    .fill(RAIL)
                    .inner_margin(egui::Margin::symmetric(16., 0.)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    if button(ui, Icon::Back, "取消", Tone::Plain).clicked() {
                        cancel = true;
                    }
                    heading(ui, "示例 JSON");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if button(ui, Icon::Save, "使用数据", Tone::Action).clicked() {
                            apply = true;
                        }
                    });
                });
            });
        egui::CentralPanel::default()
            .frame(side_frame())
            .show(ctx, |ui| {
                ui.columns(2, |columns| {
                    let ui = &mut columns[0];
                    caption(ui, "示例会随组件保存，请勿填写密钥或隐私数据。");
                    let h = (ui.available_height() - 46.).max(160.);
                    egui::ScrollArea::both().max_height(h).show(ui, |ui| {
                        ui.add(
                            TextEdit::multiline(input)
                                .code_editor()
                                .desired_rows(20)
                                .desired_width(f32::INFINITY)
                                .char_limit(MAX_SAMPLE),
                        );
                    });
                    let ui = &mut columns[1];
                    heading(ui, "可绑定字段");
                    caption(ui, "应用后，在右侧元素属性选择 JSON 字段。");
                    if input.len() > MAX_SAMPLE {
                        ui.colored_label(RED, "示例数据不能超过 32 KB");
                        return;
                    }
                    match serde_json::from_str::<Value>(input) {
                        Ok(value) if value.is_object() || value.is_array() => {
                            let entries = fields(&value);
                            caption(
                                ui,
                                &format!("{} 个候选字段 · 最多列出 128 个", entries.len()),
                            );
                            egui::ScrollArea::vertical()
                                .id_salt("sample-values")
                                .show(ui, |ui| {
                                    for f in entries {
                                        ui.colored_label(if f.valid { MINT } else { RED }, f.path);
                                        caption(ui, &f.summary);
                                    }
                                });
                            parsed = Some(value);
                        }
                        Ok(_) => {
                            ui.colored_label(RED, "请填写 JSON 对象或数组。");
                        }
                        Err(err) => {
                            ui.colored_label(RED, format!("JSON 格式错误，{err}"));
                        }
                    }
                });
            });
        if cancel {
            self.json = None;
        } else if apply {
            if let Some(data) = parsed {
                self.draft.sample = data;
                self.json = None;
            }
        }
        if self.json.is_none() {
            ctx.request_repaint();
        }
    }
}

pub(super) struct Field {
    pub path: String,
    pub summary: String,
    pub valid: bool,
}

pub(super) fn fields(value: &Value) -> Vec<Field> {
    fn visit(node: &Value, prefix: &str, out: &mut Vec<Field>, depth: u8) {
        if depth > 16 || out.len() >= 128 {
            return;
        }
        let mut append = |key: &str, v: &Value, array: bool| {
            if out.len() >= 128 {
                return false;
            }
            let path = if prefix.is_empty() {
                key.to_owned()
            } else {
                format!("{prefix}.{key}")
            };
            let valid = path.len() <= 512
                && (array
                    || (!key.is_empty()
                        && !key.contains('.')
                        && key.trim() == key
                        && key.parse::<usize>().is_err()));
            if !valid {
                out.push(Field {
                    path,
                    summary: "无法绑定，键名为空、含点号或首尾空格、是数字键，或路径过长".into(),
                    valid,
                });
                return true;
            }
            if !v.is_object() {
                let summary = match v {
                    Value::Array(items) => format!("列表 · {} 项", items.len()),
                    Value::String(s) => s.chars().take(42).collect(),
                    _ => v.to_string(),
                };
                out.push(Field {
                    path: path.clone(),
                    summary,
                    valid,
                });
            }
            visit(v, &path, out, depth + 1);
            true
        };
        match node {
            Value::Object(obj) => {
                for (k, v) in obj {
                    if !append(k, v, false) {
                        break;
                    }
                }
            }
            Value::Array(items) => {
                for (i, v) in items.iter().enumerate() {
                    if !append(&i.to_string(), v, true) {
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    let mut result = vec![];
    visit(value, "", &mut result, 0);
    result
}

fn fields_picker(ui: &mut Ui, sample: &Value, path: &mut String) {
    egui::ComboBox::from_id_salt("field-picker")
        .width(ui.available_width())
        .selected_text("从数据中选择…")
        .show_ui(ui, |ui| {
            let choices = fields(sample);
            if choices.is_empty() {
                caption(ui, "请先测试接口或编辑示例 JSON。");
            }
            for field in choices {
                ui.add_enabled_ui(field.valid, |ui| {
                    ui.selectable_value(
                        path,
                        field.path.clone(),
                        format!("{}  ·  {}", field.path, field.summary),
                    );
                });
            }
        });
    let hint = match crate::data::fields::resolve(sample, path).as_deref() {
        Some(Value::Array(items)) => format!("列表 · {} 项", items.len()),
        Some(Value::Object(_)) => "请选择具体字段".into(),
        Some(Value::Null) | None => "未找到有效值，使用缺省显示".into(),
        Some(v) => v.to_string().chars().take(48).collect(),
    };
    caption(ui, &hint);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn picker_only_offers_reachable_fields() {
        let d = serde_json::json!({"items":[{"name":"A"}],"k.1":"bad","42":false,"":"empty"});
        let choices = fields(&d);
        assert!(choices.iter().any(|v| v.valid && v.path == "items.0.name"));
        assert_eq!(choices.iter().filter(|v| !v.valid).count(), 3);
        for f in choices.iter().filter(|v| v.valid) {
            assert!(crate::data::json_path::get_path(&d, &f.path)
                .unwrap()
                .is_some());
        }
    }
}

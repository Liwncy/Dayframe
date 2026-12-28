use super::*;
#[cfg(test)]
mod tests;
use crate::{app::feeds, config::api::Binding, data::api::Report};
use egui::{DragValue, TextEdit};
use std::{
    collections::BTreeMap,
    sync::mpsc::{Receiver, TryRecvError},
};

pub(super) struct Panel {
    input: Binding,
    query: String,
    headers: String,
    pending: Option<(Binding, Receiver<Report>)>,
    result: Option<(Binding, Report)>,
    tested: bool,
    selected: Option<u32>,
    chosen: BTreeMap<u32, String>,
    error: Option<String>,
    filter: String,
}

fn lines(map: &BTreeMap<String, String>) -> String {
    map.iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn pairs(input: &str, label: &str) -> Result<BTreeMap<String, String>, String> {
    let mut map = BTreeMap::new();
    for (n, line) in input.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            return Err(format!("{label}第 {} 行需要使用 name=value", n + 1));
        };
        let key = key.trim();
        if key.is_empty()
            || map
                .insert(key.to_owned(), value.trim().to_owned())
                .is_some()
        {
            return Err(format!("{label}第 {} 行名称为空或重复", n + 1));
        }
    }
    Ok(map)
}

impl Panel {
    fn binding(&self) -> Result<Binding, String> {
        let mut b = self.input.clone();
        b.url = b.url.trim().to_owned();
        b.query = pairs(&self.query, "查询参数")?;
        b.headers = pairs(&self.headers, "请求头")?;
        b.validate()?;
        Ok(b)
    }

    fn poll(&mut self, ctx: &Context) {
        let Some((_, rx)) = &self.pending else {
            return;
        };
        let report = match rx.try_recv() {
            Ok(r) => r,
            Err(TryRecvError::Disconnected) => Report::failed("测试线程已退出"),
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_secs(1));
                return;
            }
        };
        let (binding, _) = self.pending.take().unwrap();
        if self.binding().as_ref() == Ok(&binding) {
            self.result = Some((binding, report));
            self.tested = true;
        }
    }

    fn controls(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            heading(ui, "GET 请求");
            if self.input.url.is_empty()
                && self.headers.is_empty()
                && self.query.is_empty()
                && ui
                    .button("填入仓库示例")
                    .on_hover_text("填入 Dayframe 的 GitHub 仓库地址，不会立即请求")
                    .clicked()
            {
                self.input.url = crate::data::api::REPO_EXAMPLE.into();
            }
        });
        caption(ui, "接口地址 · 支持 {date} 日期占位符");
        ui.add(
            TextEdit::singleline(&mut self.input.url)
                .hint_text("https://example.com/data.json")
                .desired_width(f32::INFINITY)
                .char_limit(4096),
        );
        caption(ui, "查询参数 · 每行 name=value");
        ui.add(
            TextEdit::multiline(&mut self.query)
                .desired_rows(2)
                .desired_width(f32::INFINITY)
                .hint_text("page=1"),
        );
        caption(ui, "请求头 · 每行 name=value");
        ui.add(
            TextEdit::multiline(&mut self.headers)
                .desired_rows(2)
                .desired_width(f32::INFINITY)
                .hint_text("Accept=application/json"),
        );
        ui.horizontal_wrapped(|ui| {
            ui.add(
                DragValue::new(&mut self.input.timeout_ms)
                    .range(100..=30000)
                    .speed(100)
                    .prefix("超时 ")
                    .suffix(" ms"),
            );
            ui.add(
                DragValue::new(&mut self.input.retries)
                    .range(0..=3)
                    .prefix("重试 ")
                    .suffix(" 次"),
            );
        });
        divider(ui);
        heading(ui, "刷新与缓存");
        ui.add(
            DragValue::new(&mut self.input.refresh_minutes)
                .range(0..=1440)
                .prefix("刷新间隔 ")
                .suffix(" 分钟"),
        );
        caption(
            ui,
            "0 表示不定时刷新。插入画布后生效，计划任务生成时也会请求。",
        );
        ui.checkbox(&mut self.input.cache, "请求失败时使用上次成功的 JSON");
        caption(ui, "地址、参数和请求头随方案和组件库明文保存在本机。开启缓存会保存响应。分享模板时自动移除接口和响应。");
        if let Some(err) = &self.error {
            ui.colored_label(RED, err);
        }
    }

    fn results(&mut self, ui: &mut Ui, def: &Definition) {
        heading(ui, "测试结果");
        if self.pending.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                caption(ui, "正在请求，取消可返回组件编辑器。");
            });
            return;
        }
        let Some((_, report)) = &self.result else {
            caption(
                ui,
                "填写地址后点击「测试接口」。成功后可以为多个元素分别点选字段。",
            );
            return;
        };
        if let Some(status) = report.status {
            ui.colored_label(
                if report.error.is_some() { RED } else { MINT },
                format!(
                    "HTTP {status}    {} ms    {} 次请求",
                    report.elapsed_ms, report.attempts
                ),
            );
        }
        if let Some(err) = &report.error {
            ui.colored_label(RED, format!("{err} · {} ms", report.elapsed_ms));
        }
        caption(ui, &report.summary());
        let Some(data) = report.data.as_deref() else {
            return;
        };
        divider(ui);
        let choices: Vec<_> = def
            .elements
            .iter()
            .filter(|e| e.kind != Kind::Image)
            .collect();
        let title = |e: &Element| {
            format!(
                "{} #{}  {}",
                e.kind.label(),
                e.id,
                if e.path.is_empty() {
                    e.text.chars().take(16).collect::<String>()
                } else {
                    e.path.clone()
                }
            )
        };
        let current = choices.iter().find(|e| Some(e.id) == self.selected);
        if choices.is_empty() {
            caption(ui, "绑定后可回到画布添加文字、进度条或列表。");
        } else {
            caption(ui, "选择目标元素，再点击下面的字段");
            egui::ComboBox::from_id_salt("api-target")
                .width(ui.available_width())
                .selected_text(current.map(|e| title(e)).unwrap_or_default())
                .show_ui(ui, |ui| {
                    for e in &choices {
                        ui.selectable_value(&mut self.selected, Some(e.id), title(e));
                    }
                });
        }
        let active = self.selected.and_then(|id| {
            self.chosen.get(&id).cloned().or_else(|| {
                def.elements
                    .iter()
                    .find(|e| e.id == id)
                    .map(|e| e.path.clone())
            })
        });
        if let Some(path) = active.as_ref().filter(|s| !s.is_empty()) {
            ui.colored_label(LILAC, format!("路径  {path}"));
        }
        ui.add(
            TextEdit::singleline(&mut self.filter)
                .hint_text("筛选字段路径")
                .desired_width(f32::INFINITY),
        );
        let filter = self.filter.trim().to_lowercase();
        let fields = super::inspector::fields(data);
        caption(ui, "最多列出 128 项，其他路径可在元素属性中填写。");
        egui::ScrollArea::vertical()
            .id_salt("api-field-list")
            .max_height(220.)
            .show(ui, |ui| {
                for f in fields
                    .into_iter()
                    .filter(|f| f.path.to_lowercase().contains(&filter))
                {
                    let label = format!("{}    {}", f.path, f.summary);
                    if let Some(id) = self.selected.filter(|_| f.valid) {
                        if ui
                            .selectable_label(active.as_ref() == Some(&f.path), label)
                            .clicked()
                        {
                            self.chosen.insert(id, f.path);
                        }
                    } else {
                        caption(ui, &label);
                    }
                }
            });
        ui.collapsing("查看响应 JSON", |ui| {
            let pretty = serde_json::to_string_pretty(data).unwrap_or_default();
            let mut display = pretty.chars().take(8000).collect::<String>();
            if display.len() < pretty.len() {
                display.push_str("\n…");
            }
            ui.add(
                TextEdit::multiline(&mut display.as_str())
                    .code_editor()
                    .desired_width(f32::INFINITY)
                    .desired_rows(8),
            );
        });
    }
}

impl Studio {
    pub(in crate::app) fn follow(&mut self, feeds: &feeds::Feeds) {
        if !self.tested && self.network.is_none() {
            if let Some(b) = &self.draft.api {
                if let Some(r) = feeds.report(b) {
                    self.latest = Some((b.clone(), r.clone()));
                }
            }
        }
    }

    pub(super) fn current_report(&self) -> Option<&Report> {
        self.latest
            .as_ref()
            .filter(|(b, _)| Some(b) == self.draft.api.as_ref())
            .map(|(_, r)| r)
    }

    pub(in crate::app) fn take_tested(&mut self) -> Option<(Binding, Report)> {
        if self.tested && self.current_report().is_some() {
            self.latest.take()
        } else {
            None
        }
    }

    pub(super) fn open_api(&mut self) {
        let input = self.draft.api.clone().unwrap_or_default();
        let selectable = |e: &&Element| e.kind != Kind::Image;
        let selected = self
            .draft
            .elements
            .iter()
            .filter(selectable)
            .find(|e| Some(e.id) == self.selected)
            .or_else(|| self.draft.elements.iter().find(selectable))
            .map(|e| e.id);
        self.network = Some(Panel {
            query: lines(&input.query),
            headers: lines(&input.headers),
            result: self.current_report().map(|r| (input.clone(), r.clone())),
            tested: self.tested,
            input,
            selected,
            pending: None,
            error: None,
            filter: String::new(),
            chosen: Default::default(),
        });
    }

    pub(super) fn network_editor(&mut self, ctx: &Context) {
        let p = self.network.as_mut().unwrap();
        p.poll(ctx);
        let mut cancel = ctx.input(|i| i.key_pressed(Key::Escape));
        let mut disconnect = false;
        let mut test = false;
        let mut apply = false;
        egui::TopBottomPanel::top("api-nav")
            .exact_height(60.)
            .frame(
                egui::Frame::none()
                    .fill(RAIL)
                    .inner_margin(egui::Margin::symmetric(16., 0.)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    cancel |= button(ui, Icon::Back, "取消", Tone::Plain).clicked();
                    heading(ui, "联网 API");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let busy = p.pending.is_some();
                        apply = button(
                            ui,
                            Icon::Save,
                            "使用接口",
                            if busy { Tone::Disabled } else { Tone::Action },
                        )
                        .clicked();
                        test = button(
                            ui,
                            Icon::Network,
                            "测试接口",
                            if busy { Tone::Disabled } else { Tone::Selected },
                        )
                        .clicked();
                        if self.draft.api.is_some() {
                            disconnect =
                                button(ui, Icon::Close, "恢复离线", Tone::Subtle).clicked();
                        }
                    });
                });
            });
        egui::CentralPanel::default()
            .frame(side_frame())
            .show(ctx, |ui| {
                ui.columns(2, |columns| {
                    egui::ScrollArea::vertical()
                        .id_salt("request")
                        .show(&mut columns[0], |ui| {
                            ui.add_enabled_ui(p.pending.is_none(), |ui| p.controls(ui));
                        });
                    if let Some((b, r)) = &p.result {
                        let next = p.binding();
                        if let Some(new) = next.as_ref().ok().filter(|new| {
                            new.url == b.url
                                && new.headers == b.headers
                                && new.query == b.query
                                && (new.cache || r.error.is_none() || r.data.is_none())
                        }) {
                            if new != b {
                                p.tested = false;
                                p.result = Some((new.clone(), r.clone()));
                            }
                        } else {
                            p.result = None;
                            p.chosen.clear();
                            p.tested = false;
                        }
                    }
                    egui::ScrollArea::vertical()
                        .id_salt("reply")
                        .show(&mut columns[1], |ui| p.results(ui, &self.draft));
                });
            });
        if cancel {
            self.network = None;
        } else if disconnect {
            self.draft.api = None;
            self.latest = None;
            self.tested = false;
            self.network = None;
        } else if apply || test {
            match p.binding() {
                Err(e) => p.error = Some(e),
                Ok(b) if test => {
                    p.error = None;
                    p.pending = Some((b.clone(), feeds::start(ctx, &b)));
                }
                Ok(b) => {
                    self.draft.api = Some(b);
                    for item in &mut self.draft.elements {
                        if let Some(path) = p.chosen.remove(&item.id) {
                            item.path = path;
                        }
                    }
                    self.selected = p.selected;
                    self.latest = p.result.take();
                    self.tested = p.tested;
                    self.network = None;
                }
            }
        }
        if cancel || disconnect || apply || test {
            ctx.request_repaint();
        }
    }
}

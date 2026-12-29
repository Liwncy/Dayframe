//! The studio edits a local draft. Only Apply mutates the wallpaper.
mod api_panel;
mod board;
mod inspector;
pub(super) mod package;
mod store;
#[cfg(test)]
mod tests;
mod transfer;
use super::{button, history_shortcut, preview, templates, HistoryAction, Icon, Tone};
use crate::config::{
    custom::{Definition, Element, Kind, MAX_ELEMENTS},
    AppConfig, AreaConfig, SourceKind,
};
use crate::ui::*;
use eframe::egui::{self, vec2, Align, Context, Key, Layout, Ui};
use store::{Library, Look};

pub(super) enum Event {
    Stay,
    Cancel,
    Apply,
}

enum Action {
    Back,
    New,
    Example,
    Open(usize),
    Remove,
    Save,
    Apply,
    Undo,
    Redo,
    Copy,
}

pub(super) struct Studio {
    pub draft: Definition,
    pub target: Option<String>,
    baseline: Definition,
    editing: Option<String>,
    library: Library,
    look: Option<Look>,
    transfer: Option<transfer::Transfer>,
    sharing: Option<package::Options>,
    selected: Option<u32>,
    undo: Vec<Definition>,
    redo: Vec<Definition>,
    grouping: bool,
    gesture: Option<board::Gesture>,
    preview: preview::Preview,
    pending: Option<Action>,
    message: Option<String>,
    error: Option<String>,
    json: Option<String>,
    network: Option<api_panel::Panel>,
    linked: Option<std::sync::Arc<serde_json::Value>>,
    latest: Option<(crate::config::api::Binding, crate::data::api::Report)>,
    tested: bool,
    grid: bool,
}

pub(super) fn instance(def: Definition) -> AreaConfig {
    let mut area = AreaConfig {
        title: def.name.clone(),
        ..Default::default()
    };
    area.rect.col_span = 4;
    area.rect.row_span = 2;
    area.source.kind = SourceKind::Custom;
    area.source.widget.custom = Some(Box::new(def));
    area
}

impl Studio {
    pub fn new(ctx: &Context, source: Option<(String, Definition)>) -> Self {
        let library = Library::open(crate::paths::app_data_dir().join("widgets"));
        Self::with_library(ctx, source, library)
    }

    fn with_library(ctx: &Context, source: Option<(String, Definition)>, library: Library) -> Self {
        let (target, def) = match source {
            None => (None, Definition::example()),
            Some((id, d)) => (Some(id), d),
        };
        ctx.request_repaint();
        Self {
            target,
            selected: def.elements.first().map(|e| e.id),
            draft: def.clone(),
            baseline: def,
            editing: None,
            look: None,
            transfer: None,
            sharing: None,
            undo: vec![],
            redo: vec![],
            grouping: false,
            gesture: None,
            preview: preview::Preview::new(ctx),
            pending: None,
            message: None,
            error: library.warning.clone(),
            library,
            json: None,
            network: None,
            linked: None,
            latest: None,
            tested: false,
            grid: false,
        }
    }

    fn select(&mut self, def: Definition, from_library: bool, look: Option<Look>) {
        self.look = look;
        self.editing = from_library.then(|| def.id.clone());
        self.selected = def.elements.first().map(|e| e.id);
        self.baseline = def.clone();
        self.draft = def;
        self.latest = None;
        self.linked = None;
        self.tested = false;
        self.undo.clear();
        self.redo.clear();
        self.gesture = None;
        self.grouping = false;
        self.error = None;
        self.message = None;
    }

    fn current_look(&self, profile: &AppConfig) -> Option<Look> {
        self.look.clone().or_else(|| {
            profile
                .areas
                .iter()
                .find(|a| Some(&a.id) == self.target.as_ref())
                .map(|a| Look::capture(&a.source.widget, &profile.appearance.style))
        })
    }

    pub(super) fn as_area(&self) -> AreaConfig {
        let mut area = instance(self.draft.clone());
        self.apply_look(&mut area);
        area
    }

    pub(super) fn apply_look(&self, area: &mut AreaConfig) {
        if let Some(look) = &self.look {
            look.apply(&mut area.source.widget);
        }
    }

    fn index(&self) -> Option<usize> {
        self.draft
            .elements
            .iter()
            .position(|e| Some(e.id) == self.selected)
    }

    fn add(&mut self, kind: Kind, copy: Option<Element>) {
        if self.draft.elements.len() >= MAX_ELEMENTS {
            self.error = Some(format!("最多添加 {MAX_ELEMENTS} 个元素"));
            return;
        }
        let id = (1..)
            .find(|id| self.draft.elements.iter().all(|e| e.id != *id))
            .unwrap();
        let mut e = if let Some(mut e) = copy {
            e.rect.x += 16;
            e.rect.y += 16;
            e
        } else {
            let mut e = Element::new(id, kind);
            e.rect.y += self.draft.elements.len() as u32 * 32 % self.draft.height;
            e
        };
        e.id = id;
        e.rect.constrain(self.draft.width, self.draft.height);
        self.selected = Some(id);
        self.draft.elements.push(e);
    }

    fn delete_element(&mut self) {
        if let Some(i) = self.index() {
            self.draft.elements.remove(i);
            self.selected = self.draft.elements.last().map(|e| e.id);
        }
    }

    fn history(&mut self, redo: bool) {
        let (from, to) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        if let Some(mut d) = from.pop() {
            d.id.clone_from(&self.draft.id);
            to.push(std::mem::replace(&mut self.draft, d));
            if self.index().is_none() {
                self.selected = self.draft.elements.last().map(|e| e.id);
            }
            self.gesture = None;
            self.grouping = false;
            self.error = None;
            self.message = None;
        }
    }

    fn record(&mut self, before: Definition, down: bool) {
        if before != self.draft {
            if !self.grouping {
                if self.undo.len() >= 64 {
                    self.undo.remove(0);
                }
                self.undo.push(before);
            }
            self.redo.clear();
            self.grouping = down;
            self.error = None;
            self.message = None;
        }
        if !down {
            self.grouping = false;
        }
    }

    fn act(&mut self, action: Action, confirmed: bool, profile: &AppConfig) -> Event {
        if !confirmed
            && (matches!(action, Action::Remove)
                || (self.draft != self.baseline
                    && matches!(
                        action,
                        Action::Back | Action::New | Action::Open(_) | Action::Example
                    )))
        {
            self.pending = Some(action);
            return Event::Stay;
        }
        self.error = None;
        self.message = None;
        match action {
            Action::Back => return Event::Cancel,
            Action::New => self.select(Definition::blank(), false, None),
            Action::Example => self.select(Definition::example(), false, None),
            Action::Open(i) => {
                let saved = self.library.items[i].clone();
                self.select(saved.def, true, saved.look);
            }
            Action::Copy => {
                let mut copy = self.draft.clone();
                copy.id = "draft".into();
                copy.name = format!("{} 副本", copy.name.chars().take(36).collect::<String>());
                self.select(copy, false, self.look.clone());
                self.baseline.name.clear();
            }
            Action::Remove => {
                if let Some(id) = self.editing.as_deref() {
                    match self.library.remove(id) {
                        Ok(()) => {
                            self.editing = None;
                            self.message = Some("已从库中移除，当前草稿和壁纸不受影响".into());
                        }
                        Err(e) => self.error = Some(e),
                    }
                }
            }
            Action::Save => match self.library.save(
                &self.draft,
                self.editing.as_deref(),
                self.current_look(profile),
            ) {
                Ok(saved) => {
                    self.editing = Some(saved.id.clone());
                    self.draft = saved.clone();
                    self.baseline = saved;
                    self.message = Some("已保存到我的组件，已插入的副本保持不变".into());
                }
                Err(e) => self.error = Some(e),
            },
            Action::Apply => {
                if let Err(e) = self.draft.validate() {
                    self.error = Some(e);
                } else if self.target.is_none()
                    && templates::placement(profile, templates::widget(SourceKind::Custom).rect)
                        .is_none()
                {
                    self.error = Some("画布没有空位，请先保存到库，再返回画布腾出空间".into());
                } else if !confirmed
                    && self.draft.connections().next().is_some()
                    && !self.editing_active_binding(profile)
                {
                    self.pending = Some(Action::Apply);
                } else {
                    return Event::Apply;
                }
            }
            Action::Undo => self.history(false),
            Action::Redo => self.history(true),
        }
        Event::Stay
    }

    fn editing_active_binding(&self, profile: &AppConfig) -> bool {
        profile
            .areas
            .iter()
            .find(|a| Some(&a.id) == self.target.as_ref() && a.enabled)
            .and_then(|a| a.source.widget.custom.as_ref())
            .is_some_and(|d| d.api == self.draft.api && d.linked_api == self.draft.linked_api)
    }

    pub fn show(&mut self, ctx: &Context, profile: &AppConfig) -> Event {
        if self.transfer.is_some() {
            self.poll_transfer(ctx);
            return Event::Stay;
        }
        if self.sharing.is_some() {
            self.share_dialog(ctx, profile);
            return Event::Stay;
        }
        if self.pending.is_some() {
            return self.confirm(ctx, profile);
        }
        let before = self.draft.clone();
        if self.network.is_some() {
            self.network_editor(ctx);
            self.record(before, false);
            return Event::Stay;
        }
        if self.json.is_some() {
            self.data_editor(ctx);
            self.record(before, false);
            return Event::Stay;
        }
        if let Some(path) = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.as_ref())
                .find(|p| package::is_package(p))
                .cloned()
        }) {
            self.import_file(ctx, path);
            return Event::Stay;
        }
        let mut action = None;
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::S)) {
            action = Some(Action::Save);
        } else if !ctx.wants_keyboard_input() {
            if let Some(key) = ctx.input_mut(history_shortcut) {
                action = Some(if key == HistoryAction::Redo {
                    Action::Redo
                } else {
                    Action::Undo
                });
            } else if ctx.input(|i| i.key_pressed(Key::Escape)) {
                action = Some(Action::Back);
            } else if ctx.input(|i| i.key_pressed(Key::Delete)) {
                self.delete_element();
            }
        }
        egui::TopBottomPanel::top("studio-header")
            .exact_height(62.)
            .frame(
                egui::Frame::none()
                    .fill(RAIL)
                    .inner_margin(egui::Margin::symmetric(14., 0.)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    if button(ui, Icon::Back, "返回", Tone::Subtle).clicked() {
                        action = Some(Action::Back);
                    }
                    if ui.available_width() > 780. {
                        heading(ui, "我的组件");
                        ui.separator();
                    }
                    ui.add(
                        egui::TextEdit::singleline(&mut self.draft.name)
                            .desired_width((ui.available_width() - 450.).clamp(115., 220.))
                            .hint_text("组件名称")
                            .char_limit(40),
                    );
                    if self.draft != self.baseline {
                        ui.colored_label(LILAC, "●");
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let label = if self.target.is_some() {
                            "应用修改"
                        } else {
                            "插入画布"
                        };
                        if button(ui, Icon::Plus, label, Tone::Action).clicked() {
                            action = Some(Action::Apply);
                        }
                        let label = if self.editing.is_some() {
                            "更新组件库"
                        } else {
                            "保存到库"
                        };
                        if button(ui, Icon::Save, label, Tone::Plain)
                            .on_hover_text("Ctrl+S · 对已插入的组件没有影响")
                            .clicked()
                        {
                            action = Some(Action::Save);
                        }
                        if button(
                            ui,
                            Icon::Forward,
                            "",
                            if self.redo.is_empty() {
                                Tone::Disabled
                            } else {
                                Tone::Subtle
                            },
                        )
                        .on_hover_text("重做")
                        .clicked()
                        {
                            action = Some(Action::Redo);
                        }
                        if button(
                            ui,
                            Icon::Back,
                            "",
                            if self.undo.is_empty() {
                                Tone::Disabled
                            } else {
                                Tone::Subtle
                            },
                        )
                        .on_hover_text("撤销")
                        .clicked()
                        {
                            action = Some(Action::Undo);
                        }
                    });
                })
            });
        egui::TopBottomPanel::bottom("studio-foot")
            .frame(
                egui::Frame::none()
                    .fill(RAIL)
                    .inner_margin(egui::Margin::symmetric(16., 9.)),
            )
            .show(ctx, |ui| {
                if let Some(error) = self.error.as_ref().or(self.preview.error.as_ref()) {
                    ui.colored_label(RED, error);
                } else if let Some(msg) = &self.message {
                    ui.colored_label(MINT, msg);
                } else {
                    caption(
                        ui,
                        if self.target.is_some() {
                            "正在编辑当前图层的独立副本，应用后可在画布上撤销。"
                        } else {
                            "拖动元素移动位置 · 拖动右下角缩放 · Delete 删除 · Ctrl+Z 撤销"
                        },
                    );
                }
            });
        let width = ctx.screen_rect().width();
        egui::SidePanel::left("studio-library")
            .resizable(false)
            .exact_width((width * 0.18).clamp(196., 235.))
            .frame(side_frame())
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| self.library_ui(ui, &mut action));
            });
        egui::SidePanel::right("studio-properties")
            .resizable(false)
            .exact_width((width * 0.23).clamp(226., 310.))
            .frame(side_frame())
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt(("props", self.selected))
                    .show(ui, |ui| self.inspector(ui, profile));
            });
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(BG)
                    .inner_margin(egui::Margin::same(18.)),
            )
            .show(ctx, |ui| self.board(ui, profile));
        self.record(before, ctx.input(|i| i.pointer.primary_down()));
        if let Some(a) = action {
            ctx.request_repaint();
            return self.act(a, false, profile);
        }
        Event::Stay
    }
}

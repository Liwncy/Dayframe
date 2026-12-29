mod archive;
mod canvas;
mod center;
mod custom;
mod feeds;
mod font_picker;
mod icons;
mod parameters;
mod preview;
mod sharing;
mod sidebar;
mod styling;
mod templates;
mod weather_panel;

use std::collections::BTreeMap;
use std::sync::mpsc::{self, Receiver};
use std::thread;

use crate::config::{AppConfig, Resolution, Wallpaper};
use crate::ui::*;
use eframe::egui;
use egui::{vec2, Align, Key, Layout, RichText, Ui};
use icons::{button, Icon, Tone};

use crate::config::{validate_config, AreaConfig, AreaRect, SourceKind};
use crate::data::client::{FetchRequest, HttpClient};
use crate::data::json_path::{format_value, get_path};
use crate::data::probe::{probe, ProbeResult};
use crate::render::{default_output_path, render_to_path, RenderModel};
use crate::state::AppState;
use crate::windows::scheduler::{ScheduleConfig, TaskScheduler};
use crate::windows::wallpaper::{WallpaperManager, WallpaperMode};

#[derive(Debug, Clone)]
enum CanvasInteraction {
    Move {
        area_id: String,
        start_cell: (u32, u32),
        initial: AreaRect,
    },
    Resize {
        area_id: String,
        initial: AreaRect,
    },
    Create {
        start_cell: (u32, u32),
        current_cell: (u32, u32),
    },
}

#[derive(Default)]
struct ApiProbeState {
    url: String,
    query: String,
    headers: String,
    path: String,
    running: bool,
    receiver: Option<Receiver<Result<ProbeResult, String>>>,
    result: Option<ProbeResult>,
    error: Option<String>,
}

pub struct DayframeApp {
    state: AppState,
    interaction: Option<CanvasInteraction>,
    probe: ApiProbeState,
    probe_open: bool,
    schedule_open: bool,
    focus: bool,
    global_style: bool,
    component_style: bool,
    preview: preview::Preview,
    weather: weather_panel::WeatherPanel,
    api: feeds::Feeds,
    sync_requested: bool,
    sync_active: bool,
    logo: egui::TextureHandle,
    center: Option<center::TemplateCenter>,
    studio: Option<custom::Studio>,
    font_picker: Option<font_picker::FontPicker>,
    design_gallery: bool,
    thumbs: Vec<egui::TextureHandle>,
    saved: AppConfig,
    undo: Vec<AppConfig>,
    redo: Vec<AppConfig>,
    grouping: bool,
    restored: bool,
}

fn prepare_editor(state: &mut AppState) -> (AppConfig, Vec<AppConfig>) {
    let saved = state.config.profile.clone();
    let mut undo = Vec::new();
    if state.config.is_new {
        templates::apply(&mut state.config.profile, templates::Preset::Today);
        state.config.mark_dirty();
        undo.push(saved.clone());
        state.set_status("已载入「今日速览」 · 选中天气卡片可更换城市");
    }
    (saved, undo)
}

#[derive(Debug, PartialEq)]
enum HistoryAction {
    Undo,
    Redo,
}

fn history_shortcut(input: &mut egui::InputState) -> Option<HistoryAction> {
    use egui::Modifiers;
    // consume_key checks modifiers at key-down, even if Ctrl was released in
    // this same frame. Match Shift first because egui ignores extra Shift.
    if input.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z)
        || input.consume_key(Modifiers::COMMAND, Key::Y)
    {
        Some(HistoryAction::Redo)
    } else if input.consume_key(Modifiers::COMMAND, Key::Z) {
        Some(HistoryAction::Undo)
    } else {
        None
    }
}

impl DayframeApp {
    pub fn new(cc: &eframe::CreationContext<'_>, mut state: AppState) -> Self {
        let ctx = &cc.egui_ctx;
        crate::ui::configure_context(ctx);
        let (saved, undo) = prepare_editor(&mut state);
        state.editor.show_grid = false;
        let logo = preview::texture(
            ctx,
            "dayframe",
            &image::load_from_memory(include_bytes!("../assets/dayframe-icon.png"))
                .unwrap()
                .thumbnail(80, 80)
                .into_rgba8(),
        );
        let design_gallery = canvas::is_design(&state.config.profile.appearance.wallpaper);
        let thumbs = canvas::SCENES
            .iter()
            .chain(canvas::DESIGNS.iter())
            .map(|(wall, _)| {
                let img = crate::render::scene::background(
                    wall,
                    Resolution {
                        width: 320,
                        height: 180,
                    },
                )
                .expect("bundled wallpaper");
                preview::texture(ctx, "thumbnail", &img)
            })
            .collect();
        Self {
            state,
            interaction: None,
            probe: ApiProbeState::default(),
            probe_open: false,
            schedule_open: false,
            focus: false,
            global_style: true,
            component_style: false,
            preview: preview::Preview::new(ctx),
            weather: Default::default(),
            api: Default::default(),
            sync_requested: false,
            sync_active: false,
            logo,
            thumbs,
            center: None,
            studio: None,
            font_picker: None,
            design_gallery,
            saved,
            undo,
            redo: Vec::new(),
            grouping: false,
            restored: false,
        }
    }

    fn restore(&mut self, redo: bool) {
        let (from, to) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        if let Some(config) = from.pop() {
            to.push(std::mem::replace(&mut self.state.config.profile, config));
            self.state.editor.selected_area = None;
            self.interaction = None;
            self.restored = true;
            self.state
                .set_status(if redo { "已重做" } else { "已撤销" });
        }
    }

    fn save(&mut self) -> bool {
        if let (None, Some(error)) = (&self.state.config.path, &self.state.runtime.last_error) {
            self.state
                .set_status(format!("原方案读取失败，已暂停保存。{error}"));
            return false;
        }
        match self.state.config.save() {
            Ok(()) => {
                self.saved = self.state.config.profile.clone();
                self.state.set_status("方案已保存");
                true
            }
            Err(e) => {
                self.state.set_status(format!("保存失败，{e}"));
                false
            }
        }
    }

    fn output(&mut self, apply: bool) {
        let profile = &self.state.config.profile;
        if let Err(e) = validate_config(profile) {
            self.state.set_status(e.to_string());
            return;
        }
        if crate::data::weather::locations(profile)
            .iter()
            .any(|city| !self.weather.reports.contains_key(city))
        {
            self.state.set_status("正在获取天气，请稍后再生成");
            return;
        }
        if self.api.waiting(profile) {
            self.state.set_status("正在获取组件数据，请稍后再生成");
            return;
        }
        let mut model = RenderModel::from_config(profile);
        model.api = self.api.snapshots(profile);
        model.weather = self.weather.reports.clone();
        match render_to_path(&model, default_output_path()) {
            Ok(path) if apply => match WallpaperManager.set_wallpaper(&path, WallpaperMode::Fill) {
                Ok(_) => {
                    self.sync_active = self.sync_requested;
                    self.state.set_status(if self.sync_active {
                        "已更新桌面壁纸 · 正在同步组件数据"
                    } else {
                        "已更新桌面壁纸"
                    });
                }
                Err(e) => self.state.set_status(format!("设置壁纸失败，{e}")),
            },
            Ok(path) => self
                .state
                .set_status(format!("PNG 已导出到 {}", path.display())),
            Err(e) => self.state.set_status(format!("生成失败，{e}")),
        }
    }

    fn toolbar(&mut self, ui: &mut Ui) {
        let wide = ui.available_width() > 930.;
        ui.horizontal_centered(|ui| {
            ui.image((self.logo.id(), vec2(32., 32.)));
            ui.label(RichText::new("Dayframe").size(21.).strong());
            if wide {
                caption(ui, concat!("v", env!("CARGO_PKG_VERSION")));
            }
            ui.add_space(6.);
            ui.separator();
            ui.add_space(4.);
            if wide {
                ui.add_sized(
                    [140., 32.],
                    egui::Label::new(
                        RichText::new(&self.state.config.profile.profile_name).size(15.),
                    )
                    .truncate(),
                )
                .on_hover_text("在画布设置中修改名称");
                let dirty = self.state.config.is_dirty;
                ui.label(
                    RichText::new(if dirty { "未保存" } else { "已保存" })
                        .size(12.)
                        .color(if dirty { LILAC } else { DIM }),
                );
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if button(ui, Icon::Desktop, "设为壁纸", Tone::Action).clicked() {
                    self.output(true);
                }
                if button(ui, Icon::Download, "导出 PNG", Tone::Plain)
                    .on_hover_text("将当前画布导出到输出目录 today.png")
                    .clicked()
                {
                    self.output(false);
                }
                if button(ui, Icon::Save, "保存", Tone::Plain)
                    .on_hover_text("保存方案  Ctrl+S")
                    .clicked()
                {
                    self.save();
                }
                ui.add_space(4.);
                ui.separator();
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
                .on_hover_text("重做  Ctrl+Y 或 Ctrl+Shift+Z")
                .clicked()
                {
                    self.restore(true);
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
                .on_hover_text("撤销  Ctrl+Z")
                .clicked()
                {
                    self.restore(false);
                }
            });
        });
    }

    fn status(&self, ui: &mut Ui) {
        let p = &self.state.config.profile;
        let issue = validate_config(p)
            .err()
            .map(|e| e.to_string())
            .or_else(|| self.preview.error.clone());
        let color = if issue.is_some() { RED } else { MINT };
        let msg = issue.as_ref().unwrap_or(&self.state.editor.status_message);
        ui.horizontal_centered(|ui| {
            let (dot, _) = ui.allocate_exact_size(vec2(9., 10.), egui::Sense::hover());
            ui.painter().circle_filled(dot.center(), 3.5, color);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                caption(
                    ui,
                    &format!("{} × {} px", p.resolution.width, p.resolution.height),
                );
                ui.separator();
                caption(
                    ui,
                    &format!(
                        "{} 个可见组件",
                        p.areas.iter().filter(|x| x.enabled).count()
                    ),
                );
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add(
                        egui::Label::new(RichText::new(msg).size(13.).color(if issue.is_some() {
                            RED
                        } else {
                            DIM
                        }))
                        .truncate(),
                    )
                    .on_hover_text(msg);
                });
            });
        });
    }

    fn open_center(&mut self, ctx: &egui::Context) {
        self.center = Some(center::TemplateCenter::new(
            ctx,
            &self.state.config.profile,
            &self.weather.reports,
        ));
        self.interaction = None;
        self.grouping = false;
        self.focus = false;
        ctx.request_repaint();
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::S)) {
            self.save();
        }
        if ctx.wants_keyboard_input() {
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if self.probe_open || self.schedule_open {
                self.probe_open = false;
                self.schedule_open = false;
            } else if self.focus {
                self.focus = false;
            } else {
                self.state.editor.selected_area = None;
            }
        }
        if self.probe_open || self.schedule_open {
            return;
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::T)) {
            self.open_center(ctx);
            return;
        }
        if let Some(action) = ctx.input_mut(history_shortcut) {
            self.restore(action == HistoryAction::Redo);
        }
        if !self.focus && ctx.input(|i| i.key_pressed(Key::Delete)) {
            self.delete_selected();
        }
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        let mut open = self.probe_open;
        egui::Window::new("接口测试")
            .open(&mut open)
            .default_width(420.)
            .vscroll(true)
            .show(ctx, |ui| {
                ui.spacing_mut().text_edit_width = ui.available_width();
                self.draw_probe_panel(ui);
            });
        self.probe_open = open;
        let mut open = self.schedule_open;
        egui::Window::new("自动更新")
            .open(&mut open)
            .resizable(false)
            .show(ctx, |ui| {
                ui.set_min_width(270.);
                let s = &mut self.state.config.profile.schedule;
                ui.checkbox(&mut s.enabled, "每天自动更新壁纸");
                ui.add_enabled_ui(s.enabled, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("更新时间");
                        ui.add(
                            egui::TextEdit::singleline(&mut s.time)
                                .desired_width(70.)
                                .hint_text("06:00"),
                        );
                    });
                    ui.checkbox(&mut s.on_unlock, "解锁后补设");
                });
                divider(ui);
                caption(ui, "使用已保存的方案生成新壁纸。");
                let enabled = s.enabled;
                if crate::data::api::bindings(&self.state.config.profile)
                    .next()
                    .is_some()
                {
                    if ui
                        .checkbox(&mut self.sync_requested, "接口刷新后同步桌面（本次运行）")
                        .changed()
                    {
                        self.sync_active = false;
                    }
                    if self.sync_requested {
                        caption(
                            ui,
                            if self.sync_active {
                                "同步中，修改画布会暂停。"
                            } else {
                                "请先点击「设为壁纸」以开始同步。"
                            },
                        );
                    }
                    divider(ui);
                }
                if ui
                    .button(if enabled {
                        "保存并更新计划任务"
                    } else {
                        "保存并删除计划任务"
                    })
                    .clicked()
                    && self.save()
                {
                    let schedule = ScheduleConfig::from_settings(
                        &self.state.config.profile.schedule,
                        std::env::current_exe().unwrap_or_else(|_| "dayframe.exe".into()),
                        "default".to_owned(),
                    );
                    match TaskScheduler.create_or_update(&schedule) {
                        Ok(_) => self.state.set_status(if enabled {
                            "计划任务已更新"
                        } else {
                            "计划任务已删除"
                        }),
                        Err(e) => self.state.set_status(format!("计划任务更新失败，{e}")),
                    }
                }
            });
        self.schedule_open = open;
    }

    fn draw_probe_panel(&mut self, ui: &mut egui::Ui) {
        ui.vertical(|ui| {
            ui.label("只允许 HTTP 和 HTTPS 请求");
            ui.text_edit_singleline(&mut self.probe.url);
            ui.label("查询参数，每行使用 name=value");
            ui.add(egui::TextEdit::multiline(&mut self.probe.query).desired_rows(2));
            ui.label("请求头，每行使用 name=value");
            ui.add(egui::TextEdit::multiline(&mut self.probe.headers).desired_rows(2));
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(!self.probe.running, egui::Button::new("测试接口"))
                    .clicked()
                {
                    self.start_probe();
                }
                if self.probe.running {
                    ui.spinner();
                    ui.label("请求中");
                }
            });
            ui.label("JSON 路径");
            ui.text_edit_singleline(&mut self.probe.path);

            if let Some(error) = &self.probe.error {
                ui.colored_label(egui::Color32::from_rgb(255, 130, 130), error);
            }
            if let Some(result) = &self.probe.result {
                ui.separator();
                ui.label(format!(
                    "{:?} · HTTP {} · {} 字节 · {} ms · {} 次",
                    result.kind,
                    result.response.status,
                    result.response.body.len(),
                    result.response.elapsed.as_millis(),
                    result.response.attempts
                ));
                if result.response.from_cache {
                    ui.colored_label(
                        egui::Color32::from_rgb(255, 210, 120),
                        if result.response.stale {
                            "使用过期缓存回退"
                        } else {
                            "使用缓存"
                        },
                    );
                }
                if result.json.is_some() && !self.probe.path.trim().is_empty() {
                    if let Some(json) = &result.json {
                        match get_path(json, self.probe.path.trim()) {
                            Ok(Some(value)) => {
                                ui.label(format!("路径结果  {}", format_value(value)));
                            }
                            Ok(None) => {
                                ui.label("路径没有找到值");
                            }
                            Err(error) => {
                                ui.label(format!("路径错误，{error}"));
                            }
                        }
                    }
                }
                let mut preview = result.preview.clone();
                ui.add(
                    egui::TextEdit::multiline(&mut preview)
                        .desired_rows(8)
                        .font(egui::TextStyle::Monospace)
                        .interactive(false),
                );
            }
        });
    }

    fn start_probe(&mut self) {
        let url = self.probe.url.trim().to_owned();
        let query = parse_key_values(&self.probe.query);
        let headers = parse_key_values(&self.probe.headers);
        if url.is_empty() {
            self.probe.error = Some("请输入接口 URL".to_owned());
            return;
        }

        let (sender, receiver) = mpsc::channel();
        self.probe.running = true;
        self.probe.receiver = Some(receiver);
        self.probe.result = None;
        self.probe.error = None;
        thread::spawn(move || {
            let result = (|| -> Result<ProbeResult, String> {
                let runtime = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .map_err(|error| format!("创建请求运行时失败，{error}"))?;
                runtime.block_on(async move {
                    let client =
                        HttpClient::with_default_cache().map_err(|error| error.to_string())?;
                    probe(
                        &client,
                        FetchRequest {
                            url,
                            query,
                            headers,
                            ..FetchRequest::default()
                        },
                    )
                    .await
                    .map_err(|error| error.to_string())
                })
            })();
            let _ = sender.send(result);
        });
    }

    fn poll_probe(&mut self, context: &egui::Context) {
        let Some(receiver) = self.probe.receiver.take() else {
            return;
        };
        match receiver.try_recv() {
            Ok(Ok(result)) => {
                self.probe.result = Some(result);
                self.probe.error = None;
                self.probe.running = false;
                self.probe.receiver = None;
                self.state.set_status("接口测试完成");
                context.request_repaint();
            }
            Ok(Err(error)) => {
                self.probe.result = None;
                self.probe.error = Some(error);
                self.probe.running = false;
                self.probe.receiver = None;
                self.state.set_status("接口测试失败");
                context.request_repaint();
            }
            Err(mpsc::TryRecvError::Empty) => {
                self.probe.receiver = Some(receiver);
                context.request_repaint_after(std::time::Duration::from_millis(120));
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                self.probe.error = Some("接口测试线程已退出".to_owned());
                self.probe.running = false;
                self.probe.receiver = None;
                context.request_repaint();
            }
        }
    }

    fn area_index(&self, id: &str) -> Option<usize> {
        self.state
            .config
            .profile
            .areas
            .iter()
            .position(|area| area.id == id)
    }

    fn next_area_id(&self) -> String {
        let mut index = 1;
        loop {
            let candidate = format!("area-{index}");
            if self
                .state
                .config
                .profile
                .areas
                .iter()
                .all(|area| area.id != candidate)
            {
                return candidate;
            }
            index += 1;
        }
    }

    fn delete_selected(&mut self) {
        let Some(id) = self.state.editor.selected_area.clone() else {
            return;
        };
        if let Some(index) = self.area_index(&id) {
            self.state.config.profile.areas.remove(index);
            self.state.editor.selected_area = None;
            self.state.config.mark_dirty();
            self.state.set_status("组件已删除");
        }
    }
}

impl eframe::App for DayframeApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        crate::ui::enforce_visuals(ctx);
        ctx.request_repaint_after(std::time::Duration::from_secs(30));
        let before = self.state.config.profile.clone();
        self.restored = false;
        self.poll_probe(ctx);
        let changed = self.api.poll(ctx, &self.state.config.profile);
        if changed {
            self.preview.reload();
        }
        if changed
            && self.sync_active
            && !self.api.waiting(&self.state.config.profile)
            && crate::data::api::bindings(&self.state.config.profile)
                .all(|(_, b)| self.api.report(b).is_some_and(|r| r.data.is_some()))
        {
            self.output(true);
        }
        if let Some(picker) = &mut self.font_picker {
            match picker.show(ctx) {
                font_picker::Action::Stay => return,
                font_picker::Action::Cancel => {}
                font_picker::Action::Apply(path) => self.set_font(path),
            }
            self.font_picker = None;
            ctx.request_repaint();
        } else if let Some(studio) = &mut self.studio {
            studio.follow(&self.api, &self.state.config.profile);
            match studio.show(ctx, &self.state.config.profile) {
                custom::Event::Stay => return,
                custom::Event::Cancel => {}
                custom::Event::Apply => {
                    if let Some((binding, report)) = studio.take_tested() {
                        self.api.accept(binding, report);
                    }
                    if let Some(id) = studio.target.as_deref() {
                        let def = studio.draft.clone();
                        if let Some(area) = self
                            .state
                            .config
                            .profile
                            .areas
                            .iter_mut()
                            .find(|a| a.id == id)
                        {
                            if area
                                .source
                                .widget
                                .custom
                                .as_ref()
                                .is_some_and(|old| old.name == area.title)
                            {
                                area.title.clone_from(&def.name);
                            }
                            area.source.widget.custom = Some(Box::new(def));
                            studio.apply_look(area);
                            self.state.set_status("已更新当前组件 · Ctrl+Z 可撤销");
                        }
                    } else {
                        let area = studio.as_area();
                        self.add(area);
                    }
                    self.component_style = false;
                }
            }
            self.studio = None;
            self.grouping = false;
            ctx.request_repaint();
        } else if let Some(center) = &mut self.center {
            match center.show(ctx, &self.logo, &mut self.state.config.profile) {
                center::Event::Stay => {}
                event => {
                    if let center::Event::Applied(name, preview) = event {
                        self.state.editor.selected_area = None;
                        self.component_style = false;
                        self.preview = *preview;
                        self.state.set_status(format!(
                            "已应用「{name}」 · Ctrl+S 保存为启动方案 · Ctrl+Z 撤销"
                        ));
                    }
                    self.center = None;
                    ctx.request_repaint();
                }
            }
        } else {
            self.weather.poll(ctx, &self.state.config.profile);
            self.shortcuts(ctx);
            if let Some(path) = ctx.input(|i| {
                i.raw
                    .dropped_files
                    .iter()
                    .find_map(|file| file.path.clone())
            }) {
                if custom::package::is_package(&path) {
                    let mut studio = custom::Studio::new(ctx, None);
                    studio.import_file(ctx, path);
                    self.studio = Some(studio);
                } else if templates::package::is_package(&path) {
                    self.open_center(ctx);
                    if let Some(center) = &mut self.center {
                        center.import_file(ctx, path);
                    }
                } else if crate::render::fonts::supported(&path) {
                    self.set_font(path);
                } else {
                    self.set_image(path);
                }
            }
            egui::TopBottomPanel::top("toolbar")
                .exact_height(62.)
                .frame(
                    egui::Frame::none()
                        .fill(RAIL)
                        .inner_margin(egui::Margin::symmetric(18., 0.)),
                )
                .show(ctx, |ui| self.toolbar(ui));
            egui::TopBottomPanel::bottom("status")
                .exact_height(32.)
                .frame(
                    egui::Frame::none()
                        .fill(RAIL)
                        .inner_margin(egui::Margin::symmetric(18., 0.)),
                )
                .show(ctx, |ui| self.status(ui));
            if !self.focus {
                let width = ctx.screen_rect().width();
                egui::SidePanel::left("library")
                    .exact_width((width * 0.165).clamp(186., 234.))
                    .resizable(false)
                    .frame(side_frame())
                    .show(ctx, |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt("library-scroll")
                            .show(ui, |ui| self.library(ui));
                    });
                egui::SidePanel::right("inspector")
                    .exact_width((width * 0.2).clamp(232., 284.))
                    .resizable(false)
                    .frame(side_frame())
                    .show(ctx, |ui| {
                        let id = self.state.editor.selected_area.clone();
                        egui::ScrollArea::vertical()
                            .id_salt((
                                "inspector-scroll",
                                if id.is_some() {
                                    self.component_style
                                } else {
                                    self.global_style
                                },
                                id,
                            ))
                            .show(ui, |ui| self.inspector(ui));
                    });
            }
            egui::CentralPanel::default()
                .frame(
                    egui::Frame::none()
                        .fill(BG)
                        .inner_margin(egui::Margin::symmetric(22., 14.)),
                )
                .show(ctx, |ui| self.canvas(ui));
            self.dialogs(ctx);
        }
        let down = ctx.input(|i| i.pointer.primary_down());
        if before != self.state.config.profile {
            self.sync_active = false;
            let wall = &self.state.config.profile.appearance.wallpaper;
            if before.appearance.wallpaper != *wall && !matches!(wall, Wallpaper::File(_)) {
                self.design_gallery = canvas::is_design(wall);
            }
            if !self.restored {
                if !self.grouping {
                    if self.undo.len() >= 64 {
                        self.undo.remove(0);
                    }
                    self.undo.push(before);
                }
                self.redo.clear();
            }
            self.grouping = down;
            self.state.config.is_dirty = self.state.config.is_new
                || self.state.config.path.is_none()
                || self.saved != self.state.config.profile;
            ctx.request_repaint();
        }
        if !down {
            self.grouping = false;
        }
    }
}

fn parse_key_values(text: &str) -> BTreeMap<String, String> {
    text.lines()
        .filter_map(|line| line.split_once('='))
        .map(|(name, value)| (name.trim().to_owned(), value.trim().to_owned()))
        .filter(|(name, _)| !name.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::ConfigState;
    use egui::Modifiers;

    #[test]
    fn only_missing_files_start_with_the_today_template() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("default.json");
        let open = || AppState {
            config: ConfigState::load_or_default(&path).unwrap(),
            ..Default::default()
        };
        let mut first = open();
        let (default, undo) = prepare_editor(&mut first);
        assert!(first.config.is_dirty);
        assert_eq!(undo, [AppConfig::default()]);
        assert!(first
            .config
            .profile
            .areas
            .iter()
            .any(|a| a.source.kind == SourceKind::Weather));
        assert!(!path.exists());

        // A v0.1 profile with no appearance or widget fields is still a saved profile.
        let mut old = serde_json::to_value(default).unwrap();
        old.as_object_mut().unwrap().remove("appearance");
        old["areas"][0]["source"]
            .as_object_mut()
            .unwrap()
            .remove("widget");
        let bytes = serde_json::to_vec(&old).unwrap();
        std::fs::write(&path, &bytes).unwrap();
        let mut loaded = open();
        let (saved, undo) = prepare_editor(&mut loaded);
        assert_eq!(saved, AppConfig::default());
        assert_eq!(loaded.config.profile, saved);
        assert!(undo.is_empty() && !loaded.config.is_dirty);
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        loaded.config.profile.profile_name = "自定义方案".into();
        loaded.config.save().unwrap();
        assert!(!loaded.config.is_new);
        assert_eq!(prepare_editor(&mut open()).0, loaded.config.profile);
    }

    #[test]
    fn broken_profiles_are_not_first_launches() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("default.json");
        std::fs::write(&path, b"{").unwrap();
        assert!(ConfigState::load_or_default(&path).is_err());
        assert!(ConfigState::load_or_default(dir.path()).is_err());
    }

    #[test]
    fn history_uses_the_keydown_modifiers_not_the_end_of_frame_state() {
        let cmd = Modifiers::CTRL | Modifiers::COMMAND;
        for (key, modifiers, action) in [
            (Key::Z, cmd, Some(HistoryAction::Undo)),
            (Key::Z, cmd | Modifiers::SHIFT, Some(HistoryAction::Redo)),
            (Key::Y, cmd, Some(HistoryAction::Redo)),
            (Key::Z, Modifiers::NONE, None),
        ] {
            let mut input = egui::InputState::default();
            input.events.push(egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            });
            assert_eq!(history_shortcut(&mut input), action);
            assert_eq!(history_shortcut(&mut input), None);
        }
    }
}

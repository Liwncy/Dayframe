use std::collections::BTreeMap;
use std::sync::mpsc::{self, Receiver};
use std::thread;

use eframe::egui;
use tracing::info;

use crate::config::{validate_config, AreaConfig, AreaRect, SourceKind};
use crate::data::client::{FetchRequest, HttpClient};
use crate::data::json_path::{format_value, get_path};
use crate::data::probe::{probe, ProbeResult};
use crate::layout::geometry::{move_rect, rect_from_drag, resize_rect};
use crate::layout::grid::{GridGeometry, PixelRect};
use crate::render::{default_output_path, render_to_path, RenderModel};
use crate::state::AppState;
use crate::windows::scheduler::{ScheduleConfig, TaskScheduler};
use crate::windows::wallpaper::{WallpaperManager, WallpaperMode};

const RESIZE_HANDLE_SIZE: f32 = 14.0;

fn editor_panel_frame() -> egui::Frame {
    egui::Frame::none()
        .fill(egui::Color32::from_rgb(15, 23, 34))
        .inner_margin(egui::Margin::same(16.0))
}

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
}

impl DayframeApp {
    pub fn new(creation_context: &eframe::CreationContext<'_>, state: AppState) -> Self {
        crate::ui::configure_context(&creation_context.egui_ctx);
        Self {
            state,
            interaction: None,
            probe: ApiProbeState::default(),
        }
    }

    fn draw_toolbar(&mut self, ui: &mut egui::Ui) {
        egui::Frame::none()
            .fill(egui::Color32::from_rgb(11, 18, 29))
            .inner_margin(egui::Margin::symmetric(18.0, 10.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("Dayframe")
                            .size(22.0)
                            .strong()
                            .color(egui::Color32::from_rgb(241, 245, 249)),
                    );
                    ui.separator();
                    ui.label(
                        egui::RichText::new("信息壁纸编辑器")
                            .size(14.0)
                            .color(egui::Color32::from_rgb(148, 163, 184)),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(egui::Button::new(egui::RichText::new("保存").strong()))
                            .clicked()
                        {
                            match self.state.config.save() {
                                Ok(()) => self.state.set_status("已保存"),
                                Err(error) => {
                                    tracing::error!(%error, "failed to save profile");
                                    self.state.set_status(format!("保存失败，{error}"));
                                }
                            }
                        }
                        if ui.button("导出 PNG").clicked() {
                            match validate_config(&self.state.config.profile) {
                                Ok(()) => {
                                    let model =
                                        RenderModel::from_config(&self.state.config.profile);
                                    match render_to_path(&model, default_output_path()) {
                                        Ok(path) => self
                                            .state
                                            .set_status(format!("PNG 已生成，{}", path.display())),
                                        Err(error) => {
                                            tracing::error!(%error, "failed to render PNG");
                                            self.state.set_status(format!("PNG 生成失败，{error}"));
                                        }
                                    }
                                }
                                Err(error) => self
                                    .state
                                    .set_status(format!("配置无效，无法生成 PNG，{error}")),
                            }
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("设置壁纸")
                                        .color(egui::Color32::from_rgb(191, 219, 254))
                                        .strong(),
                                )
                                .fill(egui::Color32::from_rgb(30, 64, 175)),
                            )
                            .clicked()
                        {
                            match validate_config(&self.state.config.profile) {
                                Ok(()) => {
                                    let model =
                                        RenderModel::from_config(&self.state.config.profile);
                                    let output_path = default_output_path();
                                    match render_to_path(&model, &output_path) {
                                        Ok(path) => match WallpaperManager
                                            .set_wallpaper(&path, WallpaperMode::Fill)
                                        {
                                            Ok(path) => self.state.set_status(format!(
                                                "壁纸已设置，{}",
                                                path.display()
                                            )),
                                            Err(error) => {
                                                tracing::error!(%error, "failed to set wallpaper");
                                                self.state
                                                    .set_status(format!("设置壁纸失败，{error}"));
                                            }
                                        },
                                        Err(error) => {
                                            tracing::error!(%error, "failed to render wallpaper");
                                            self.state.set_status(format!("生成壁纸失败，{error}"));
                                        }
                                    }
                                }
                                Err(error) => self
                                    .state
                                    .set_status(format!("配置无效，无法设置壁纸，{error}")),
                            }
                        }
                        if ui.button("重置示例").clicked() {
                            self.state.reset_to_defaults();
                            self.interaction = None;
                            info!("reset application state to defaults");
                        }
                        if self.state.config.is_dirty {
                            ui.label("未保存");
                        }
                        ui.label(&self.state.editor.status_message);
                    });
                });
            });
    }

    fn draw_settings(&mut self, ui: &mut egui::Ui) {
        ui.label(egui::RichText::new("方案设置").size(18.0).strong());
        ui.label(
            egui::RichText::new("调整画布、网格和自动更新策略")
                .small()
                .color(egui::Color32::from_rgb(148, 163, 184)),
        );
        ui.separator();

        ui.label("方案名称");
        let mut changed = ui
            .text_edit_singleline(&mut self.state.config.profile.profile_name)
            .changed();
        ui.add_space(8.0);

        ui.label("画布分辨率");
        ui.horizontal(|ui| {
            changed |= ui
                .add(
                    egui::DragValue::new(&mut self.state.config.profile.resolution.width)
                        .prefix("宽 "),
                )
                .changed();
            changed |= ui
                .add(
                    egui::DragValue::new(&mut self.state.config.profile.resolution.height)
                        .prefix("高 "),
                )
                .changed();
        });
        ui.add_space(8.0);

        ui.label("网格");
        changed |= ui
            .add(egui::Slider::new(
                &mut self.state.config.profile.grid.columns,
                1..=24,
            ))
            .changed();
        changed |= ui
            .add(egui::Slider::new(
                &mut self.state.config.profile.grid.rows,
                1..=16,
            ))
            .changed();
        changed |= ui
            .add(egui::Slider::new(
                &mut self.state.config.profile.grid.gap,
                0..=80,
            ))
            .changed();
        changed |= ui
            .add(egui::Slider::new(
                &mut self.state.config.profile.grid.margin,
                0..=120,
            ))
            .changed();

        ui.separator();
        ui.checkbox(&mut self.state.editor.show_grid, "显示网格辅助线");

        ui.separator();
        ui.label("计划任务");
        changed |= ui
            .checkbox(
                &mut self.state.config.profile.schedule.enabled,
                "启用每日任务",
            )
            .changed();
        ui.horizontal(|ui| {
            ui.label("时间");
            changed |= ui
                .text_edit_singleline(&mut self.state.config.profile.schedule.time)
                .changed();
        });
        changed |= ui
            .checkbox(
                &mut self.state.config.profile.schedule.on_unlock,
                "解锁后补设",
            )
            .changed();
        if ui.button("更新计划任务").clicked() {
            let schedule = ScheduleConfig::from_settings(
                &self.state.config.profile.schedule,
                std::env::current_exe().unwrap_or_else(|_| "dayframe.exe".into()),
                "default".to_owned(),
            );
            match TaskScheduler.create_or_update(&schedule) {
                Ok(_) => self.state.set_status("计划任务已更新"),
                Err(error) => self.state.set_status(format!("计划任务更新失败，{error}")),
            }
        }

        if changed {
            self.state.config.mark_dirty();
            self.state.set_status("有未保存更改");
        }
    }

    fn draw_preview(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("预览与网格编辑").size(18.0).strong());
            ui.label(
                egui::RichText::new("编辑模式")
                    .small()
                    .color(egui::Color32::from_rgb(134, 239, 172)),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "{} · {} × {} · {} 个区域",
                        self.state.config.profile.profile_name,
                        self.state.config.profile.resolution.width,
                        self.state.config.profile.resolution.height,
                        self.state.config.profile.areas.len()
                    ))
                    .small()
                    .color(egui::Color32::from_rgb(148, 163, 184)),
                );
            });
        });
        ui.label(
            egui::RichText::new("拖动区域移动位置，拖动右下角调整大小，空白网格可以创建新区域")
                .small()
                .color(egui::Color32::from_rgb(148, 163, 184)),
        );
        ui.add_space(8.0);

        let available_size = ui.available_size().max(egui::vec2(240.0, 180.0));
        let (response, painter) =
            ui.allocate_painter(available_size, egui::Sense::click_and_drag());
        let canvas = response.rect;
        painter.rect_filled(canvas, 12.0, egui::Color32::from_rgb(8, 14, 23));
        painter.rect_stroke(
            canvas,
            12.0,
            egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(51, 65, 85)),
        );
        let geometry = GridGeometry::new(
            canvas.width(),
            canvas.height(),
            self.state.config.profile.resolution,
            self.state.config.profile.grid,
        );

        self.handle_canvas_input(&response, canvas, geometry);
        self.draw_grid(&painter, canvas, geometry);
        self.draw_areas(&painter, canvas, geometry);
    }

    fn draw_grid(&self, painter: &egui::Painter, canvas: egui::Rect, geometry: GridGeometry) {
        if !self.state.editor.show_grid {
            return;
        }

        let stroke = egui::Stroke::new(1.0_f32, egui::Color32::from_gray(55));
        for column in 0..geometry.grid.columns {
            for row in 0..geometry.grid.rows {
                let rect = geometry.area_rect(AreaRect {
                    col: column,
                    row,
                    col_span: 1,
                    row_span: 1,
                });
                let canvas_rect = to_egui_rect(canvas, rect);
                painter.line_segment([canvas_rect.left_top(), canvas_rect.right_top()], stroke);
                painter.line_segment([canvas_rect.left_top(), canvas_rect.left_bottom()], stroke);
            }
        }
    }

    fn draw_areas(&self, painter: &egui::Painter, canvas: egui::Rect, geometry: GridGeometry) {
        let overlaps = crate::layout::collision::find_overlaps(&self.state.config.profile.areas);
        for area in &self.state.config.profile.areas {
            let pixel_rect = geometry.area_rect(area.rect);
            let rect = to_egui_rect(canvas, pixel_rect);
            let selected = self.state.editor.selected_area.as_deref() == Some(area.id.as_str());
            let overlapping = overlaps
                .iter()
                .any(|(first, second)| first == &area.id || second == &area.id);
            let fill = if !area.enabled {
                egui::Color32::from_rgba_unmultiplied(70, 70, 70, 110)
            } else if overlapping {
                egui::Color32::from_rgba_unmultiplied(180, 60, 60, 150)
            } else if selected {
                egui::Color32::from_rgba_unmultiplied(60, 130, 210, 170)
            } else {
                egui::Color32::from_rgba_unmultiplied(50, 90, 130, 130)
            };
            painter.rect_filled(rect, 6.0, fill);
            let stroke_color = if selected {
                egui::Color32::from_rgb(120, 190, 255)
            } else {
                egui::Color32::from_gray(100)
            };
            let stroke = egui::Stroke::new(if selected { 2.0_f32 } else { 1.0_f32 }, stroke_color);
            painter.line_segment([rect.left_top(), rect.right_top()], stroke);
            painter.line_segment([rect.right_top(), rect.right_bottom()], stroke);
            painter.line_segment([rect.right_bottom(), rect.left_bottom()], stroke);
            painter.line_segment([rect.left_bottom(), rect.left_top()], stroke);
            painter.text(
                egui::pos2(rect.left() + 18.0, rect.top() + 16.0),
                egui::Align2::LEFT_TOP,
                &area.title,
                egui::FontId::proportional(if selected { 18.0 } else { 16.0 }),
                egui::Color32::WHITE,
            );
            painter.text(
                egui::pos2(rect.left() + 18.0, rect.top() + 43.0),
                egui::Align2::LEFT_TOP,
                if area.enabled {
                    "已启用"
                } else {
                    "已停用"
                },
                egui::FontId::proportional(12.0),
                egui::Color32::from_rgb(148, 163, 184),
            );

            if selected {
                let handle = egui::Rect::from_min_max(
                    egui::pos2(
                        rect.right() - RESIZE_HANDLE_SIZE,
                        rect.bottom() - RESIZE_HANDLE_SIZE,
                    ),
                    rect.right_bottom(),
                );
                painter.rect_filled(handle, 2.0, egui::Color32::from_rgb(150, 210, 255));
            }
        }

        if let Some(CanvasInteraction::Create {
            start_cell,
            current_cell,
        }) = &self.interaction
        {
            let preview = geometry.area_rect(rect_from_drag(*start_cell, *current_cell));
            let rect = to_egui_rect(canvas, preview);
            painter.rect_filled(
                rect,
                6.0,
                egui::Color32::from_rgba_unmultiplied(100, 180, 255, 80),
            );
        }
    }

    fn draw_area_inspector(&mut self, ui: &mut egui::Ui) {
        ui.heading("区域属性");
        ui.separator();

        let selected_id = self.state.editor.selected_area.clone();
        let Some(selected_id) = selected_id else {
            ui.label("点击画布中的区域查看属性");
            self.draw_validation_messages(ui);
            return;
        };
        let Some(index) = self.area_index(&selected_id) else {
            self.state.editor.selected_area = None;
            ui.label("当前区域不存在");
            self.draw_validation_messages(ui);
            return;
        };

        let mut changed = false;
        let mut duplicate = None;
        let mut delete = false;
        {
            let area = &mut self.state.config.profile.areas[index];
            ui.label(format!("ID  {}", area.id));
            changed |= ui.text_edit_singleline(&mut area.title).changed();
            changed |= ui.checkbox(&mut area.enabled, "启用区域").changed();
            ui.separator();
            ui.label("网格位置和跨度");
            ui.horizontal(|ui| {
                changed |= ui
                    .add(egui::DragValue::new(&mut area.rect.col).prefix("列 "))
                    .changed();
                changed |= ui
                    .add(egui::DragValue::new(&mut area.rect.row).prefix("行 "))
                    .changed();
            });
            ui.horizontal(|ui| {
                changed |= ui
                    .add(egui::DragValue::new(&mut area.rect.col_span).prefix("宽 "))
                    .changed();
                changed |= ui
                    .add(egui::DragValue::new(&mut area.rect.row_span).prefix("高 "))
                    .changed();
            });
            ui.separator();
            ui.label("数据源");
            egui::ComboBox::from_id_salt(("source-kind", area.id.as_str()))
                .selected_text(format!("{:?}", area.source.kind))
                .show_ui(ui, |ui| {
                    for kind in [
                        SourceKind::Empty,
                        SourceKind::FixedText,
                        SourceKind::HttpJson,
                        SourceKind::HttpText,
                        SourceKind::HttpImage,
                    ] {
                        changed |= ui
                            .selectable_value(&mut area.source.kind, kind, format!("{:?}", kind))
                            .changed();
                    }
                });
            ui.text_edit_singleline(&mut area.source.url);
            changed |= ui
                .add(egui::DragValue::new(&mut area.source.timeout_ms).prefix("超时 ms "))
                .changed();
            changed |= ui
                .add(egui::DragValue::new(&mut area.source.retry).prefix("重试 "))
                .changed();
            changed |= ui.checkbox(&mut area.source.cache, "启用缓存").changed();
            ui.horizontal(|ui| {
                if ui.button("复制区域").clicked() {
                    duplicate = Some(area.clone());
                }
                if ui.button("删除区域").clicked() {
                    delete = true;
                }
            });
        }

        if delete {
            self.state.config.profile.areas.remove(index);
            self.state.editor.selected_area = None;
            self.state.config.mark_dirty();
            self.state.set_status("区域已删除");
        } else if let Some(mut duplicate) = duplicate {
            duplicate.id = self.next_area_id();
            duplicate.title = format!("{} 副本", duplicate.title);
            duplicate.rect.col = (duplicate.rect.col + 1).min(
                self.state
                    .config
                    .profile
                    .grid
                    .columns
                    .saturating_sub(duplicate.rect.col_span),
            );
            duplicate.rect.row = (duplicate.rect.row + 1).min(
                self.state
                    .config
                    .profile
                    .grid
                    .rows
                    .saturating_sub(duplicate.rect.row_span),
            );
            let id = duplicate.id.clone();
            self.state.config.profile.areas.push(duplicate);
            self.state.editor.selected_area = Some(id);
            self.state.config.mark_dirty();
            self.state.set_status("区域已复制");
        } else if changed {
            self.state.config.mark_dirty();
            self.state.set_status("有未保存更改");
        }

        self.draw_validation_messages(ui);
    }

    fn draw_validation_messages(&self, ui: &mut egui::Ui) {
        if let Err(error) = validate_config(&self.state.config.profile) {
            ui.separator();
            ui.colored_label(egui::Color32::from_rgb(255, 170, 100), "配置需要修正");
            for issue in error.issues.iter().take(6) {
                ui.label(format!("• {issue}"));
            }
            if error.issues.len() > 6 {
                ui.label(format!("还有 {} 个问题", error.issues.len() - 6));
            }
        }
    }

    fn draw_probe_panel(&mut self, ui: &mut egui::Ui) {
        ui.collapsing("接口测试", |ui| {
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
                context.request_repaint();
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                self.probe.error = Some("接口测试线程已退出".to_owned());
                self.probe.running = false;
                self.probe.receiver = None;
                context.request_repaint();
            }
        }
    }

    fn handle_canvas_input(
        &mut self,
        response: &egui::Response,
        canvas: egui::Rect,
        geometry: GridGeometry,
    ) {
        if response.drag_started() {
            if let Some(pointer) = response.interact_pointer_pos() {
                let local = (pointer.x - canvas.left(), pointer.y - canvas.top());
                if let Some((index, resize)) = self.area_at_pointer(geometry, local) {
                    let area = &self.state.config.profile.areas[index];
                    let id = area.id.clone();
                    let initial = area.rect;
                    self.state.editor.selected_area = Some(id.clone());
                    if resize {
                        self.interaction = Some(CanvasInteraction::Resize {
                            area_id: id,
                            initial,
                        });
                    } else if let Some(start_cell) = geometry.point_to_cell(local) {
                        self.interaction = Some(CanvasInteraction::Move {
                            area_id: id,
                            start_cell,
                            initial,
                        });
                    }
                } else if let Some(start_cell) = geometry.point_to_cell(local) {
                    self.state.editor.selected_area = None;
                    self.interaction = Some(CanvasInteraction::Create {
                        start_cell,
                        current_cell: start_cell,
                    });
                }
            }
        }

        if response.dragged() {
            if let Some(pointer) = response.interact_pointer_pos() {
                let local = (pointer.x - canvas.left(), pointer.y - canvas.top());
                self.update_canvas_interaction(geometry, local);
            }
        }

        let stopped = response.drag_stopped();
        if stopped {
            self.finish_canvas_interaction();
        } else if response.clicked() {
            if let Some(pointer) = response.interact_pointer_pos() {
                let local = (pointer.x - canvas.left(), pointer.y - canvas.top());
                self.state.editor.selected_area = self
                    .area_at_pointer(geometry, local)
                    .map(|(index, _)| self.state.config.profile.areas[index].id.clone());
            }
        }
    }

    fn update_canvas_interaction(&mut self, geometry: GridGeometry, local: (f32, f32)) {
        let Some(interaction) = self.interaction.clone() else {
            return;
        };
        match interaction {
            CanvasInteraction::Move {
                area_id,
                start_cell,
                initial,
            } => {
                if let Some(current_cell) = geometry.point_to_cell(local) {
                    let new_rect = move_rect(
                        initial,
                        current_cell.0 as i32 - start_cell.0 as i32,
                        current_cell.1 as i32 - start_cell.1 as i32,
                        &geometry.grid,
                    );
                    self.set_area_rect(&area_id, new_rect);
                }
            }
            CanvasInteraction::Resize { area_id, initial } => {
                if let Some(current_cell) = geometry.point_to_cell(local) {
                    let new_rect =
                        resize_rect(initial, current_cell.0, current_cell.1, &geometry.grid);
                    self.set_area_rect(&area_id, new_rect);
                }
            }
            CanvasInteraction::Create { .. } => {
                if let Some(current_cell) = geometry.point_to_cell(local) {
                    if let Some(CanvasInteraction::Create {
                        current_cell: current,
                        start_cell: _,
                    }) = self.interaction.as_mut()
                    {
                        *current = current_cell;
                    }
                }
            }
        }
    }

    fn finish_canvas_interaction(&mut self) {
        let Some(interaction) = self.interaction.take() else {
            return;
        };
        if let CanvasInteraction::Create {
            start_cell,
            current_cell,
        } = interaction
        {
            if start_cell != current_cell {
                let area = AreaConfig {
                    id: self.next_area_id(),
                    title: "新区域".to_owned(),
                    enabled: true,
                    rect: rect_from_drag(start_cell, current_cell),
                    source: crate::config::SourceConfig::default(),
                };
                self.state.editor.selected_area = Some(area.id.clone());
                self.state.config.profile.areas.push(area);
                self.state.config.mark_dirty();
                self.state.set_status("区域已创建");
            }
        }
    }

    fn set_area_rect(&mut self, area_id: &str, rect: AreaRect) {
        let changed = self
            .state
            .config
            .profile
            .areas
            .iter_mut()
            .find(|area| area.id == area_id)
            .map(|area| {
                if area.rect == rect {
                    false
                } else {
                    area.rect = rect;
                    true
                }
            })
            .unwrap_or(false);
        if changed {
            self.state.config.mark_dirty();
            self.state.set_status("有未保存更改");
        }
    }

    fn area_at_pointer(&self, geometry: GridGeometry, local: (f32, f32)) -> Option<(usize, bool)> {
        for (index, area) in self.state.config.profile.areas.iter().enumerate().rev() {
            let pixel_rect = geometry.area_rect(area.rect);
            if pixel_rect.contains(local) {
                let resize = local.0 >= pixel_rect.right() - RESIZE_HANDLE_SIZE
                    && local.1 >= pixel_rect.bottom() - RESIZE_HANDLE_SIZE;
                return Some((index, resize));
            }
        }
        None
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
            self.state.set_status("区域已删除");
        }
    }

    fn draw_area_inspector_panel(&mut self, context: &egui::Context) {
        egui::SidePanel::right("area_inspector")
            .default_width(260.0)
            .resizable(true)
            .frame(editor_panel_frame())
            .show(context, |ui| {
                self.draw_area_inspector(ui);
                ui.separator();
                self.draw_probe_panel(ui);
            });
    }
}

impl eframe::App for DayframeApp {
    fn update(&mut self, context: &egui::Context, _frame: &mut eframe::Frame) {
        crate::ui::enforce_visuals(context);
        self.poll_probe(context);
        if context.input(|input| input.key_pressed(egui::Key::Delete)) {
            self.delete_selected();
        }
        if context.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.state.editor.selected_area = None;
            self.interaction = None;
        }

        egui::TopBottomPanel::top("toolbar").show(context, |ui| self.draw_toolbar(ui));
        egui::SidePanel::left("settings")
            .default_width(260.0)
            .resizable(true)
            .frame(editor_panel_frame())
            .show(context, |ui| self.draw_settings(ui));
        self.draw_area_inspector_panel(context);
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(egui::Color32::from_rgb(11, 18, 29))
                    .inner_margin(egui::Margin::same(16.0)),
            )
            .show(context, |ui| self.draw_preview(ui));
    }
}

fn to_egui_rect(canvas: egui::Rect, rect: PixelRect) -> egui::Rect {
    egui::Rect::from_min_size(
        egui::pos2(canvas.left() + rect.x, canvas.top() + rect.y),
        egui::vec2(rect.width, rect.height),
    )
}

fn parse_key_values(text: &str) -> BTreeMap<String, String> {
    text.lines()
        .filter_map(|line| line.split_once('='))
        .map(|(name, value)| (name.trim().to_owned(), value.trim().to_owned()))
        .filter(|(name, _)| !name.is_empty())
        .collect()
}

use super::*;
use crate::layout::{
    collision::find_overlaps,
    geometry::{move_rect, rect_from_drag, resize_rect},
    grid::{GridGeometry, PixelRect},
};
use egui::{pos2, Align2, Color32, FontId, Rect, Sense, Stroke};

pub(super) const SCENES: [(Wallpaper, &str); 4] = [
    (Wallpaper::Lake, "暮色湖畔"),
    (Wallpaper::Forest, "林间晨光"),
    (Wallpaper::Dunes, "赤沙落日"),
    (Wallpaper::Solid, "深空黑"),
];
pub(super) const DESIGNS: [(Wallpaper, &str); 4] = [
    (Wallpaper::Paper, "纸上日光"),
    (Wallpaper::Indigo, "靛蓝流线"),
    (Wallpaper::Mint, "薄荷晨雾"),
    (Wallpaper::Dawn, "柔彩晨曦"),
];

pub(super) fn is_design(wall: &Wallpaper) -> bool {
    DESIGNS.iter().any(|(design, _)| design == wall)
}

const RESIZE_HANDLE_SIZE: f32 = 14.;

impl DayframeApp {
    pub(super) fn set_image(&mut self, path: std::path::PathBuf) {
        if !matches!(
            image::ImageFormat::from_path(&path),
            Ok(image::ImageFormat::Png
                | image::ImageFormat::Jpeg
                | image::ImageFormat::WebP
                | image::ImageFormat::Gif)
        ) {
            self.state.set_status("请选择 PNG、JPEG、WebP 或 GIF 图片");
            return;
        }
        self.state.config.profile.appearance.wallpaper = Wallpaper::File(path);
        self.preview.reload();
        self.state.set_status("已选择本地背景，请保留原图文件");
    }

    pub(super) fn canvas(&mut self, ui: &mut Ui) {
        let wide = ui.available_width() > 470.;
        ui.horizontal(|ui| {
            if self.focus {
                heading(ui, "壁纸预览");
            } else {
                if button(ui, Icon::Layers, "模板中心", Tone::Selected)
                    .on_hover_text("浏览或保存模板   Ctrl+T")
                    .clicked()
                {
                    self.open_center(ui.ctx());
                }
                if wide {
                    let grid = &self.state.config.profile.grid;
                    caption(ui, &format!("{} × {} 网格", grid.columns, grid.rows));
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let label = if self.focus { "退出预览" } else { "预览" };
                if button(
                    ui,
                    Icon::Maximize,
                    label,
                    if self.focus {
                        Tone::Selected
                    } else {
                        Tone::Plain
                    },
                )
                .on_hover_text("按 Esc 退出预览")
                .clicked()
                {
                    self.focus = !self.focus;
                }
                if !self.focus
                    && button(
                        ui,
                        Icon::Grid,
                        if wide { "网格" } else { "" },
                        if self.state.editor.show_grid {
                            Tone::Selected
                        } else {
                            Tone::Subtle
                        },
                    )
                    .on_hover_text("显示或隐藏网格")
                    .clicked()
                {
                    self.state.editor.show_grid ^= true;
                }
            });
        });
        let available = ui.available_size();
        let height = (available.y
            - if self.focus {
                0.
            } else {
                if wide {
                    150.
                } else {
                    104.
                }
            })
        .max(70.);
        let (space, _) = ui.allocate_exact_size(vec2(available.x, height), Sense::hover());
        let cfg = &self.state.config.profile;
        let design = vec2(cfg.resolution.width as f32, cfg.resolution.height as f32);
        let scale = (space.width() / design.x).min((space.height() - 16.) / design.y);
        let canvas = Rect::from_center_size(space.center(), design * scale);
        let geo = GridGeometry::new(canvas.width(), canvas.height(), cfg.resolution, cfg.grid);
        let response = ui.interact(
            canvas,
            ui.id().with("wallpaper"),
            if self.focus {
                Sense::hover()
            } else {
                Sense::click_and_drag()
            },
        );
        if !self.focus {
            self.handle_canvas_input(&response, canvas, geo);
        }
        self.preview.refresh_with(
            &self.state.config.profile,
            &self.weather.reports,
            self.api.snapshots(&self.state.config.profile),
        );
        let p = ui.painter();
        if let Some(tex) = &self.preview.image {
            egui::Image::new(tex).rounding(9.).paint_at(ui, canvas);
        } else {
            p.rect_filled(canvas, 9., TILE);
            let text = if self.preview.error.is_some() {
                "预览失败，请更换背景"
            } else {
                "正在生成预览…"
            };
            p.text(
                canvas.center(),
                Align2::CENTER_CENTER,
                text,
                FontId::proportional(15.),
                DIM,
            );
        }
        p.rect_stroke(
            canvas,
            9.,
            Stroke::new(1_f32, Color32::from_white_alpha(35)),
        );
        if !self.focus {
            self.guides(ui, &response, canvas, geo);
            self.gallery(ui, wide);
        }
    }

    fn guides(&self, ui: &Ui, response: &egui::Response, canvas: Rect, geo: GridGeometry) {
        let painter = ui.painter().with_clip_rect(canvas.expand(5.));
        if self.state.editor.show_grid || self.interaction.is_some() {
            for row in 0..geo.grid.rows {
                for col in 0..geo.grid.columns {
                    let cell = AreaRect {
                        col,
                        row,
                        col_span: 1,
                        row_span: 1,
                    };
                    let r = to_egui_rect(canvas, geo.area_rect(cell));
                    painter.rect_stroke(r, 2., Stroke::new(1_f32, Color32::from_white_alpha(48)));
                }
            }
        }
        let hover = response
            .hover_pos()
            .and_then(|p| self.area_at_pointer(geo, (p.x - canvas.left(), p.y - canvas.top())));
        if response.hovered() {
            ui.ctx().set_cursor_icon(match hover {
                Some((_, true)) => egui::CursorIcon::ResizeNwSe,
                Some(_) => egui::CursorIcon::Grab,
                None => egui::CursorIcon::Crosshair,
            });
        }
        let areas = &self.state.config.profile.areas;
        let overlaps = find_overlaps(areas);
        for (index, a) in areas.iter().enumerate().filter(|(_, a)| a.enabled) {
            let selected = self.state.editor.selected_area.as_ref() == Some(&a.id);
            let overlap = overlaps.iter().any(|(x, y)| *x == a.id || *y == a.id);
            if !selected && !overlap && hover.map(|(i, _)| i) != Some(index) {
                continue;
            }
            let r = to_egui_rect(canvas, geo.area_rect(a.rect));
            let color = if overlap {
                RED
            } else if selected {
                LILAC
            } else {
                Color32::from_white_alpha(145)
            };
            painter.rect_stroke(r, 5., Stroke::new(if selected { 2. } else { 1_f32 }, color));
            if selected {
                let handle =
                    Rect::from_center_size(r.right_bottom() - vec2(3., 3.), vec2(10., 10.));
                painter.rect_filled(handle, 2., Color32::WHITE);
                painter.rect_stroke(handle, 2., Stroke::new(1.5_f32, PRIMARY));
            }
        }
        if let Some(CanvasInteraction::Create {
            start_cell,
            current_cell,
        }) = self.interaction
        {
            let rect = to_egui_rect(
                canvas,
                geo.area_rect(rect_from_drag(start_cell, current_cell)),
            );
            painter.rect_filled(rect, 6., LILAC.gamma_multiply(0.2));
            painter.rect_stroke(rect, 6., Stroke::new(2_f32, LILAC));
        }
    }

    fn gallery(&mut self, ui: &mut Ui, wide: bool) {
        ui.separator();
        ui.horizontal(|ui| {
            heading(ui, "背景");
            ui.selectable_value(&mut self.design_gallery, false, "风景");
            ui.selectable_value(&mut self.design_gallery, true, "设计");
            if wide {
                let hint = if let Wallpaper::File(path) =
                    &self.state.config.profile.appearance.wallpaper
                {
                    if templates::package::is_managed_asset(path) {
                        "模板自带背景".into()
                    } else {
                        path.file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .to_string()
                    }
                } else {
                    "也可以将本地图片拖到画布上".into()
                };
                ui.add(egui::Label::new(RichText::new(hint).size(13.).color(DIM)).truncate());
            }
        });
        ui.add_space(2.);
        let w = (ui.available_width() - 4. * 10.) / 5.;
        let h = (w * 0.56).min(if wide { 82. } else { 48. });
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.;
            let (walls, offset) = if self.design_gallery {
                (DESIGNS, SCENES.len())
            } else {
                (SCENES, 0)
            };
            for (i, (wall, label)) in walls
                .into_iter()
                .chain([(Wallpaper::File(Default::default()), "本地图片")])
                .enumerate()
            {
                let selected = std::mem::discriminant(&wall)
                    == std::mem::discriminant(&self.state.config.profile.appearance.wallpaper);
                let (r, res) = ui.allocate_exact_size(vec2(w, h), Sense::click());
                let p = ui.painter();
                if let Some(tex) = self.thumbs[offset..offset + SCENES.len()].get(i) {
                    egui::Image::new(tex).rounding(7.).paint_at(ui, r);
                    if w > 90. {
                        p.rect_filled(
                            Rect::from_min_max(pos2(r.left(), r.bottom() - 25.), r.max),
                            egui::Rounding {
                                sw: 7.,
                                se: 7.,
                                ..Default::default()
                            },
                            Color32::from_black_alpha(114),
                        );
                        p.text(
                            r.left_bottom() + vec2(9., -13.),
                            Align2::LEFT_CENTER,
                            label,
                            FontId::proportional(12.),
                            Color32::WHITE,
                        );
                    }
                } else {
                    p.rect_filled(r, 7., if res.hovered() { HOVER } else { TILE });
                    icons::paint(
                        p,
                        r.center() + vec2(0., if wide { -11. } else { 0. }),
                        Icon::Plus,
                        22.,
                        LILAC,
                    );
                    if wide {
                        p.text(
                            r.center() + vec2(0., 13.),
                            Align2::CENTER_CENTER,
                            label,
                            FontId::proportional(13.),
                            TEXT,
                        );
                    }
                }
                let (stroke, color) = if selected {
                    (2., LILAC)
                } else if res.hovered() {
                    (1., TEXT)
                } else {
                    (1_f32, LINE)
                };
                p.rect_stroke(
                    r.expand(if selected { 2. } else { 0. }),
                    8.,
                    Stroke::new(stroke, color),
                );
                if res
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(label)
                    .clicked()
                {
                    if i == SCENES.len() {
                        #[cfg(windows)]
                        if let Some(path) = preview::choose_image() {
                            self.set_image(path);
                        }
                        #[cfg(not(windows))]
                        self.state.set_status("将本地图片拖到画布上即可导入");
                    } else {
                        self.state.config.profile.appearance.wallpaper = wall;
                        self.state.set_status(format!("已切换背景 · {label}"));
                    }
                }
            }
        });
    }
    fn handle_canvas_input(
        &mut self,
        response: &egui::Response,
        canvas: egui::Rect,
        geometry: GridGeometry,
    ) {
        if response.drag_started() {
            if let Some(pointer) = response
                .ctx
                .input(|i| i.pointer.press_origin())
                .or_else(|| response.interact_pointer_pos())
            {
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
                    title: "文字".to_owned(),
                    enabled: true,
                    rect: rect_from_drag(start_cell, current_cell),
                    source: templates::widget(SourceKind::FixedText).source,
                };
                self.state.editor.selected_area = Some(area.id.clone());
                self.state.config.profile.areas.push(area);
                self.state.config.mark_dirty();
                self.state.set_status("已添加文字组件");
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
            if !area.enabled {
                continue;
            }
            let pixel_rect = geometry.area_rect(area.rect);
            if pixel_rect.contains(local) {
                let resize = local.0 >= pixel_rect.right() - RESIZE_HANDLE_SIZE
                    && local.1 >= pixel_rect.bottom() - RESIZE_HANDLE_SIZE;
                return Some((index, resize));
            }
        }
        None
    }
}
fn to_egui_rect(canvas: egui::Rect, rect: PixelRect) -> egui::Rect {
    egui::Rect::from_min_size(
        egui::pos2(canvas.left() + rect.x, canvas.top() + rect.y),
        egui::vec2(rect.width, rect.height),
    )
}

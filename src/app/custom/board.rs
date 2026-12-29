use super::*;
use crate::config::{
    custom::{Bounds, MIN_EDGE},
    AreaRect, GridConfig, Resolution,
};
use egui::{pos2, Align2, Color32, CursorIcon, FontId, Pos2, Rect, Sense, Stroke, Vec2};

pub(super) struct Gesture {
    origin: Pos2,
    initial: Bounds,
    resize: bool,
}

impl Gesture {
    fn update(&self, delta: Vec2, width: u32, height: u32) -> Bounds {
        let mut b = self.initial;
        let (dx, dy) = (delta.x.round() as i32, delta.y.round() as i32);
        if self.resize {
            b.w = b.w.saturating_add_signed(dx).clamp(MIN_EDGE, width - b.x);
            b.h = b.h.saturating_add_signed(dy).clamp(MIN_EDGE, height - b.y);
        } else {
            b.x = b.x.saturating_add_signed(dx).min(width - b.w);
            b.y = b.y.saturating_add_signed(dy).min(height - b.h);
        }
        b
    }
}

fn element_rect(r: Bounds, frame: Rect, k: f32) -> Rect {
    Rect::from_min_size(
        frame.min + vec2(r.x as f32, r.y as f32) * k,
        vec2(r.w as f32, r.h as f32) * k,
    )
}

fn handle(rect: Rect) -> Rect {
    Rect::from_center_size(rect.max, Vec2::splat(16.))
}

impl Studio {
    pub(super) fn preview_config(&self, profile: &AppConfig) -> AppConfig {
        let mut area = instance(self.draft.clone());
        let def = area.source.widget.custom.as_mut().unwrap();
        if self.current_report().is_none() {
            def.api = None;
        }
        if self.linked.is_none() {
            def.linked_api = None;
        }
        if let Some(look) = self.current_look(profile) {
            look.apply(&mut area.source.widget);
        }
        area.id = "preview".into();
        area.rect = AreaRect {
            col: 0,
            row: 0,
            col_span: 1,
            row_span: 1,
        };
        AppConfig {
            grid: GridConfig {
                columns: 1,
                rows: 1,
                margin: 0,
                gap: 0,
            },
            resolution: Resolution {
                width: self.draft.width,
                height: self.draft.height,
            },
            appearance: profile.appearance.clone(),
            areas: vec![area],
            ..Default::default()
        }
    }

    pub(super) fn board(&mut self, ui: &mut Ui, profile: &AppConfig) {
        ui.horizontal_wrapped(|ui| {
            for (kind, icon) in [
                (Kind::Text, Icon::Type),
                (Kind::Progress, Icon::Bar),
                (Kind::List, Icon::List),
                (Kind::Image, Icon::Upload),
            ] {
                if button(ui, icon, kind.label(), Tone::Plain)
                    .on_hover_text(format!("添加{}", kind.label()))
                    .clicked()
                {
                    self.add(kind, None);
                }
            }
        });
        ui.add_space(8.);
        ui.horizontal_wrapped(|ui| {
            if button(
                ui,
                Icon::Network,
                if self.draft.api.is_some() {
                    "已绑定 API"
                } else {
                    "绑定 API"
                },
                Tone::Selected,
            )
            .clicked()
            {
                self.open_api();
                ui.ctx().request_repaint();
            }
            if button(ui, Icon::Type, "示例 JSON", Tone::Plain)
                .on_hover_text("仅用于离线设计，绑定接口后以接口数据为准")
                .clicked()
            {
                let pretty = serde_json::to_string_pretty(&self.draft.sample).unwrap_or_default();
                self.json = Some(if pretty.len() > crate::config::custom::MAX_SAMPLE {
                    self.draft.sample.to_string()
                } else {
                    pretty
                });
                self.error = None;
                ui.ctx().request_repaint();
            }
            ui.checkbox(&mut self.grid, "网格");
            caption(ui, &format!("{} × {}", self.draft.width, self.draft.height));
        });
        ui.add_space(12.);
        if let Some(path) = ui.input(|i| i.raw.dropped_files.iter().find_map(|f| f.path.clone())) {
            if self
                .index()
                .is_none_or(|i| self.draft.elements[i].kind != Kind::Image)
            {
                self.add(Kind::Image, None);
            }
            if let Some(i) = self
                .index()
                .filter(|&i| self.draft.elements[i].kind == Kind::Image)
            {
                self.draft.elements[i].image = Some(path);
            }
        }
        let (workspace, response) = ui.allocate_exact_size(
            ui.available_size().max(Vec2::splat(10.)),
            Sense::click_and_drag(),
        );
        let design = vec2(self.draft.width as f32, self.draft.height as f32);
        let available = workspace.size() - Vec2::splat(36.);
        let k = (available.x / design.x)
            .min(available.y / design.y)
            .max(0.01);
        let frame = Rect::from_center_size(workspace.center(), design * k);
        self.gestures(ui, &response, frame, k);
        let mut data = crate::data::api::Snapshots::default();
        if let Some(v) = &self.linked {
            if self.draft.linked_api.is_some() {
                data.linked.insert("preview".into(), v.clone());
            } else {
                data.primary
                    .insert(self.draft.linked_area.clone(), v.clone());
            }
        }
        if self.draft.api.is_some() {
            if let Some(r) = self.current_report() {
                if let Some(v) = &r.data {
                    data.primary.insert("preview".into(), v.clone());
                }
            }
        }
        self.preview
            .refresh_with(&self.preview_config(profile), &Default::default(), data);
        let p = ui.painter_at(workspace);
        p.rect_filled(workspace, 10., Color32::from_rgb(24, 25, 33));
        p.rect_stroke(workspace, 10., Stroke::new(1_f32, LINE));
        if let Some(tex) = &self.preview.image {
            p.image(
                tex.id(),
                frame,
                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                Color32::WHITE,
            );
        }
        if self.grid {
            let stroke = Stroke::new(1_f32, Color32::from_white_alpha(45));
            for n in 1..8 {
                let t = n as f32 / 8.;
                let x = frame.min.x + frame.width() * t;
                let y = frame.min.y + frame.height() * t;
                p.line_segment([pos2(x, frame.min.y), pos2(x, frame.max.y)], stroke);
                p.line_segment([pos2(frame.min.x, y), pos2(frame.max.x, y)], stroke);
            }
        }
        if self.draft.elements.is_empty() {
            p.text(
                frame.center(),
                Align2::CENTER_CENTER,
                "从上方添加第一个元素",
                FontId::proportional(15.),
                TEXT,
            );
        }
        if let Some(i) = self.index() {
            let rect = element_rect(self.draft.elements[i].rect, frame, k);
            p.rect_stroke(rect, 3., Stroke::new(1.5_f32, LILAC));
            p.rect_filled(handle(rect).shrink(3.), 2., LILAC);
            p.rect_stroke(
                handle(rect).shrink(3.),
                2.,
                Stroke::new(1_f32, Color32::WHITE),
            );
        }
    }

    fn gestures(&mut self, ui: &Ui, response: &egui::Response, frame: Rect, k: f32) {
        let hit = |pos: Pos2| {
            if let Some(i) = self.index() {
                if handle(element_rect(self.draft.elements[i].rect, frame, k)).contains(pos) {
                    return Some((i, true));
                }
            }
            self.draft
                .elements
                .iter()
                .rposition(|e| element_rect(e.rect, frame, k).contains(pos))
                .map(|i| (i, false))
        };
        if let Some((_, resize)) = response.hover_pos().and_then(hit) {
            ui.ctx().set_cursor_icon(if resize {
                CursorIcon::ResizeNwSe
            } else {
                CursorIcon::Grab
            });
        }
        if response.clicked() || response.drag_started() {
            if let Some(origin) = ui
                .input(|i| i.pointer.press_origin())
                .or_else(|| response.interact_pointer_pos())
            {
                let clicked = hit(origin);
                self.selected = clicked.map(|(i, _)| self.draft.elements[i].id);
                self.gesture = clicked.map(|(i, resize)| Gesture {
                    resize,
                    origin,
                    initial: self.draft.elements[i].rect,
                });
            }
        }
        if let (Some(g), Some(i), Some(at)) =
            (&self.gesture, self.index(), response.interact_pointer_pos())
        {
            if response.dragged() || response.drag_stopped() {
                let delta = (at - g.origin) / k;
                self.draft.elements[i].rect = g.update(delta, self.draft.width, self.draft.height);
                ui.ctx().set_cursor_icon(if g.resize {
                    CursorIcon::ResizeNwSe
                } else {
                    CursorIcon::Grabbing
                });
            }
        }
        if !ui.input(|i| i.pointer.primary_down()) {
            self.gesture = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dragging_and_resizing_clamp_at_all_edges() {
        let initial = Bounds {
            x: 10,
            y: 50,
            w: 180,
            h: 24,
        };
        let mut g = Gesture {
            origin: Pos2::ZERO,
            initial,
            resize: false,
        };
        assert_eq!(
            g.update(vec2(-100., 1000.), 640, 320),
            Bounds {
                x: 0,
                y: 296,
                ..initial
            }
        );
        g.resize = true;
        assert_eq!(
            g.update(vec2(3000., -100.), 640, 320),
            Bounds {
                w: 630,
                h: 8,
                ..initial
            }
        );
    }
}

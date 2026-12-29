use super::*;
use egui::{Align2, DragValue, FontId, Rect, Sense, Stroke, TextEdit};
use icons::{kind_icon, paint};
use templates::{label, widget, KINDS};

fn field(ui: &mut Ui, value: &mut String) {
    ui.add(
        TextEdit::singleline(value)
            .desired_width(f32::INFINITY)
            .margin(vec2(8., 7.)),
    );
}

fn pair(ui: &mut Ui, a: &mut u32, b: &mut u32, labels: [&str; 2], bounds: [(u32, u32); 2]) {
    let w = (ui.available_width() - 8.) * 0.5;
    ui.horizontal(|ui| {
        for ((value, name), (min, max)) in [a, b].into_iter().zip(labels).zip(bounds) {
            ui.add_sized(
                [w, 30.],
                DragValue::new(value).prefix(name).range(min..=max),
            );
        }
    });
}

fn slider(ui: &mut Ui, name: &str, value: &mut u8) {
    ui.horizontal(|ui| {
        ui.label(name);
        ui.spacing_mut().slider_width = (ui.available_width() - 57.).max(40.);
        ui.add(egui::Slider::new(value, 0..=100).suffix("%"));
    });
}

impl DayframeApp {
    pub(super) fn add(&mut self, mut area: AreaConfig) {
        let Some(rect) = templates::placement(&self.state.config.profile, area.rect) else {
            self.state.set_status("没有空位，请缩小或隐藏其他组件");
            return;
        };
        area.id = self.next_area_id();
        area.enabled = true;
        area.rect = rect;
        self.state.editor.selected_area = Some(area.id.clone());
        self.state.set_status(format!("已添加「{}」", area.title));
        self.state.config.profile.areas.push(area);
    }

    pub(super) fn library(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            if ui.available_width() >= 170. {
                heading(ui, "组件库");
            } else {
                caption(ui, "组件");
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if button(ui, Icon::Layers, "我的组件", Tone::Selected).clicked() {
                    self.interaction = None;
                    self.studio = Some(custom::Studio::new(ui.ctx(), None));
                }
            });
        });
        ui.add_space(3.);
        let w = (ui.available_width() - 8.) / 2.;
        let height = (ui.ctx().screen_rect().height() * 0.068).clamp(50., 64.);
        for row in KINDS.chunks(2) {
            ui.horizontal(|ui| {
                for &kind in row {
                    let (rect, response) = ui.allocate_exact_size(vec2(w, height), Sense::click());
                    let (icon, color) = kind_icon(kind);
                    let p = ui.painter();
                    p.rect_filled(rect, 9., if response.hovered() { HOVER } else { TILE });
                    p.rect_stroke(
                        rect,
                        9.,
                        Stroke::new(1_f32, if response.hovered() { color } else { LINE }),
                    );
                    paint(p, rect.center() - vec2(0., 10.), icon, 20., color);
                    p.text(
                        rect.center() + vec2(0., 11.),
                        Align2::CENTER_CENTER,
                        label(kind),
                        FontId::proportional(13.5),
                        TEXT,
                    );
                    if response
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text(format!("添加{}", label(kind)))
                        .clicked()
                    {
                        self.add(widget(kind));
                    }
                }
            });
        }
        divider(ui);
        ui.horizontal(|ui| {
            heading(ui, "图层");
            caption(ui, &self.state.config.profile.areas.len().to_string());
        });
        let mut selected = self.state.editor.selected_area.clone();
        for a in &mut self.state.config.profile.areas {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 33.), Sense::hover());
            let eye = Rect::from_min_max(r.right_top() - vec2(32., 0.), r.max);
            let main = Rect::from_min_max(r.min, eye.left_bottom());
            let row = ui
                .interact(main, ui.id().with(("layer", &a.id)), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let eye_res = ui
                .interact(eye, ui.id().with(("visible", &a.id)), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let active = selected.as_ref() == Some(&a.id);
            let p = ui.painter();
            if active || row.hovered() || eye_res.hovered() {
                p.rect_filled(r, 7., if active { ACTIVE } else { TILE });
            }
            let (icon, color) = kind_icon(a.source.kind);
            paint(
                p,
                r.left_center() + vec2(15., 0.),
                icon,
                17.,
                if a.enabled { color } else { DIM },
            );
            p.with_clip_rect(main.intersect(ui.clip_rect())).text(
                r.left_center() + vec2(32., 0.),
                Align2::LEFT_CENTER,
                &a.title,
                FontId::proportional(14.),
                if !a.enabled {
                    DIM
                } else if active {
                    LILAC
                } else {
                    TEXT
                },
            );
            paint(
                p,
                eye.center(),
                if a.enabled { Icon::Eye } else { Icon::Hidden },
                16.,
                if eye_res.hovered() { TEXT } else { DIM },
            );
            if row.on_hover_text(&a.title).clicked() {
                selected = if active { None } else { Some(a.id.clone()) };
            }
            if eye_res
                .on_hover_text(if a.enabled { "隐藏" } else { "显示" })
                .clicked()
            {
                a.enabled = !a.enabled;
            }
        }
        self.state.editor.selected_area = selected;
        divider(ui);
        if button(
            ui,
            Icon::Layers,
            "画布设置",
            if self.state.editor.selected_area.is_none() {
                Tone::Selected
            } else {
                Tone::Subtle
            },
        )
        .clicked()
        {
            self.state.editor.selected_area = None;
            self.global_style = false;
        }
        if button(ui, Icon::Clock, "自动更新", Tone::Subtle).clicked() {
            self.schedule_open = true;
        }
        if button(ui, Icon::Network, "接口测试", Tone::Subtle).clicked() {
            self.probe_open = true;
        }
    }

    pub(super) fn inspector(&mut self, ui: &mut Ui) {
        let selected = self
            .state
            .editor
            .selected_area
            .as_deref()
            .and_then(|id| self.area_index(id));
        let Some(i) = selected else {
            super::styling::tabs(ui, &mut self.global_style, ["画布设置", "全局样式"]);
            if self.global_style {
                if super::styling::global(ui, &mut self.state.config.profile.appearance) {
                    self.font_picker = Some(font_picker::FontPicker::new(ui.ctx(), "全局样式"));
                }
            } else {
                self.settings(ui);
            }
            return;
        };
        super::styling::tabs(ui, &mut self.component_style, ["组件属性", "组件样式"]);
        if self.component_style {
            if super::styling::component(ui, &mut self.state.config.profile, i) {
                self.font_picker = Some(font_picker::FontPicker::new(ui.ctx(), "所选组件"));
            }
            return;
        }
        ui.horizontal(|ui| {
            caption(ui, "图层名称");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if button(ui, Icon::Close, "", Tone::Subtle)
                    .on_hover_text("返回画布设置")
                    .clicked()
                {
                    self.state.editor.selected_area = None;
                }
            });
        });
        let grid = self.state.config.profile.grid;
        let area = &mut self.state.config.profile.areas[i];
        field(ui, &mut area.title);
        let current = area.source.kind;
        let mut kind = current;
        egui::ComboBox::from_id_salt("component")
            .selected_text(label(current))
            .width(ui.available_width())
            .show_ui(ui, |ui| {
                for k in KINDS.into_iter().chain([
                    SourceKind::Empty,
                    SourceKind::HttpJson,
                    SourceKind::HttpText,
                    SourceKind::HttpImage,
                ]) {
                    ui.selectable_value(&mut kind, k, label(k));
                }
            });
        if kind != current {
            let new = widget(kind);
            if area.title == widget(current).title {
                area.title = new.title;
            }
            area.source.kind = kind;
            let style = area.source.widget.style.take();
            area.source.widget = new.source.widget;
            area.source.widget.style = style;
        }
        divider(ui);
        let widget = &mut area.source.widget;
        match kind {
            SourceKind::Custom => {
                if let Some(def) = widget.custom.as_deref_mut() {
                    ui.push_id(&area.id, |ui| parameters::controls(ui, def, true));
                    heading(ui, &def.name);
                    caption(
                        ui,
                        &format!(
                            "{} 个元素 · {} × {}",
                            def.elements.len(),
                            def.width,
                            def.height
                        ),
                    );
                    if button(ui, Icon::Layers, "编辑此组件", Tone::Action).clicked() {
                        self.interaction = None;
                        let studio =
                            custom::Studio::new(ui.ctx(), Some((area.id.clone(), def.clone())));
                        self.studio = Some(studio);
                    }
                    caption(ui, "修改只影响当前图层。");
                    if let Some(api) = &def.api {
                        divider(ui);
                        heading(ui, "联网数据");
                        self.api.controls(ui, api, area.enabled);
                    }
                    if let Some(api) = &def.linked_api {
                        divider(ui);
                        heading(ui, "关联接口");
                        self.api.controls(ui, api, area.enabled);
                    }
                }
            }
            SourceKind::Weather => self.weather.draw(ui, &mut widget.location, area.enabled),
            SourceKind::Lunar => {
                ui.checkbox(&mut widget.show_zodiac, "显示生肖");
                let text = crate::data::daily::lunar(
                    chrono::Local::now().date_naive(),
                    widget.show_zodiac,
                );
                caption(ui, &format!("{}   {}", text.heading, text.value));
                caption(ui, "按系统日期自动换算，支持闰月。");
            }
            SourceKind::Holiday => {
                let text = crate::data::daily::holiday(chrono::Local::now().date_naive());
                ui.label(text.heading);
                ui.colored_label(LILAC, text.value);
                caption(
                    ui,
                    "按中国大陆 2026、2027 年放假安排，标注假期、补班和下一次放假倒计时。",
                );
            }
            SourceKind::DailyQuote => {
                let today = chrono::Local::now().date_naive();
                let quote = crate::data::daily::quote(today, &widget.text, widget.quote_offset);
                ui.colored_label(LILAC, quote);
                let custom_count = widget
                    .text
                    .lines()
                    .filter(|line| !line.trim().is_empty())
                    .count();
                if ui
                    .add_enabled(custom_count != 1, egui::Button::new("换一句"))
                    .clicked()
                {
                    widget.quote_offset = widget.quote_offset.wrapping_add(1);
                }
                caption(ui, "自定义句库 · 每行一句");
                let edit = ui.add(
                    TextEdit::multiline(&mut widget.text)
                        .desired_width(f32::INFINITY)
                        .desired_rows(5)
                        .hint_text("留空使用内置句库"),
                );
                if edit.changed() {
                    widget.quote_offset = 0;
                }
                caption(
                    ui,
                    "按日期轮换。清空后恢复内置句库，拖宽卡片可显示更长的句子。",
                );
            }
            SourceKind::Countdown => {
                caption(ui, "目标日期  YYYY-MM-DD");
                field(ui, &mut widget.target_date);
                if let Ok(target) = widget.target_date.parse::<chrono::NaiveDate>() {
                    let diff = (target - chrono::Local::now().date_naive()).num_days();
                    caption(ui, &format!("相距 {} 天", diff.abs()));
                }
            }
            SourceKind::Progress => {
                ui.checkbox(&mut widget.year_progress, "自动计算年度进度");
                if !widget.year_progress {
                    slider(ui, "完成度", &mut widget.percent);
                }
            }
            SourceKind::Checklist => {
                caption(ui, "勾选完成项 · 最多 8 项");
                let mut lines: Vec<String> = widget.text.lines().map(str::to_owned).collect();
                let mut changed = false;
                let mut delete = None;
                for (n, line) in lines.iter_mut().enumerate() {
                    let mut done = line.starts_with("[x]");
                    let mut value = line.trim_start_matches("[x]").trim_start().to_string();
                    ui.horizontal(|ui| {
                        changed |= ui.checkbox(&mut done, "").changed();
                        changed |= ui
                            .add(
                                TextEdit::singleline(&mut value)
                                    .desired_width((ui.available_width() - 49.).max(42.))
                                    .hint_text("待办事项"),
                            )
                            .changed();
                        if button(ui, Icon::Close, "", Tone::Subtle).clicked() {
                            delete = Some(n);
                        }
                    });
                    *line = if done { format!("[x] {value}") } else { value };
                }
                if let Some(n) = delete {
                    lines.remove(n);
                    changed = true;
                }
                if lines.len() < 8 && button(ui, Icon::Plus, "添加事项", Tone::Plain).clicked()
                {
                    lines.push("新事项".into());
                    changed = true;
                }
                if changed {
                    widget.text = lines.join("\n");
                }
            }
            SourceKind::FixedText => {
                caption(ui, "文字内容 · 最多显示 8 行");
                ui.add(
                    TextEdit::multiline(&mut widget.text)
                        .desired_width(f32::INFINITY)
                        .desired_rows(4),
                );
            }
            SourceKind::Date => caption(ui, "生成时使用系统日期和星期。"),
            SourceKind::Calendar => {
                ui.checkbox(&mut widget.show_holidays, "标记放假和补班");
                if widget.show_holidays {
                    caption(
                        ui,
                        "绿点表示放假，橙点表示补班。覆盖 2026、2027 年中国大陆安排。",
                    );
                } else {
                    caption(ui, "周一开始，强调色标出当天。");
                }
            }
            SourceKind::Empty => caption(ui, "将图层名称作为标题显示。"),
            _ => {
                caption(ui, "接口地址");
                field(ui, &mut area.source.url);
                ui.add(
                    DragValue::new(&mut area.source.timeout_ms)
                        .prefix("超时 ")
                        .suffix(" ms")
                        .range(100..=120000),
                );
                ui.add(
                    DragValue::new(&mut area.source.retry)
                        .prefix("重试 ")
                        .range(0..=8),
                );
                ui.checkbox(&mut area.source.cache, "启用缓存");
                caption(ui, "接口只用于手动测试，壁纸显示图层名称。");
                if ui.button("测试此地址").clicked() {
                    self.probe.url = area.source.url.clone();
                    self.probe.headers.clear();
                    self.probe.query.clear();
                    self.probe_open = true;
                }
            }
        }
        divider(ui);
        heading(ui, "位置与大小");
        let r = &mut area.rect;
        pair(
            ui,
            &mut r.col,
            &mut r.row,
            ["列  ", "行  "],
            [
                (0, grid.columns.saturating_sub(r.col_span)),
                (0, grid.rows.saturating_sub(r.row_span)),
            ],
        );
        pair(
            ui,
            &mut r.col_span,
            &mut r.row_span,
            ["宽  ", "高  "],
            [(1, grid.columns - r.col), (1, grid.rows - r.row)],
        );
        ui.checkbox(&mut widget.panel, "显示卡片底色");
        ui.checkbox(&mut area.enabled, "在壁纸上显示");
        divider(ui);
        let mut copy = false;
        let mut delete = false;
        ui.horizontal(|ui| {
            copy = button(ui, Icon::Copy, "复制", Tone::Plain).clicked();
            delete = button(ui, Icon::Bin, "删除", Tone::Danger).clicked();
        });
        if copy {
            let mut new = area.clone();
            new.title.push_str(" 副本");
            self.add(new);
        }
        if delete {
            self.delete_selected();
        }
    }

    fn settings(&mut self, ui: &mut Ui) {
        let cfg = &mut self.state.config.profile;

        caption(ui, "方案名称");
        field(ui, &mut cfg.profile_name);
        caption(ui, "输出分辨率");
        let res = &mut cfg.resolution;
        let presets = [
            ("全高清", 1920, 1080),
            ("2K", 2560, 1440),
            ("4K", 3840, 2160),
            ("超宽屏", 3440, 1440),
            ("竖屏", 1080, 1920),
        ];
        let mode = presets
            .iter()
            .find(|(_, w, h)| *w == res.width && *h == res.height)
            .map(|x| x.0)
            .unwrap_or("自定义");
        egui::ComboBox::from_id_salt("resolution")
            .width(ui.available_width())
            .selected_text(format!("{mode}    {} × {}", res.width, res.height))
            .show_ui(ui, |ui| {
                for (name, width, height) in presets {
                    ui.selectable_value(
                        res,
                        Resolution { width, height },
                        format!("{name}    {width} × {height}"),
                    );
                }
            });
        pair(
            ui,
            &mut res.width,
            &mut res.height,
            ["宽  ", "高  "],
            [(800, 7680), (600, 4320)],
        );
        divider(ui);
        heading(ui, "布局网格");
        let g = &mut cfg.grid;
        let cols = cfg
            .areas
            .iter()
            .map(|a| a.rect.col + a.rect.col_span)
            .max()
            .unwrap_or(1);
        let rows = cfg
            .areas
            .iter()
            .map(|a| a.rect.row + a.rect.row_span)
            .max()
            .unwrap_or(1);
        pair(
            ui,
            &mut g.columns,
            &mut g.rows,
            ["列数  ", "行数  "],
            [(cols, 64), (rows, 64)],
        );
        pair(
            ui,
            &mut g.gap,
            &mut g.margin,
            ["间距  ", "边距  "],
            [(0, 512), (0, 1024)],
        );
        caption(
            ui,
            "拖动组件可移动，拖右下角可缩放。在空白处拖动可添加文字。",
        );
    }
}

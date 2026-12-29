use super::*;
use egui::{Color32, CursorIcon, FontId, Sense, Stroke};

impl TemplateCenter {
    pub(super) fn gallery(&mut self, ctx: &Context, action: &mut Action) {
        egui::CentralPanel::default()
            .frame(
                Frame::none()
                    .fill(BG)
                    .inner_margin(Margin::symmetric(24., 16.)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.;
                    let show_counts = ui.available_width() >= 840.;
                    for theme in Theme::FILTERS {
                        let active = self.theme == theme;
                        let show_count = show_counts || theme == Theme::All;
                        let title = if show_count {
                            let count = self
                                .items
                                .iter()
                                .filter(|item| theme == Theme::All || item.theme == theme)
                                .count();
                            format!("{}  {count}", theme.name())
                        } else {
                            theme.name().to_owned()
                        };
                        let label =
                            RichText::new(title)
                                .size(15.)
                                .color(if active { LILAC } else { DIM });
                        let tab = egui::Button::new(label)
                            .fill(if active { ACTIVE } else { Color32::TRANSPARENT })
                            .stroke(Stroke::NONE)
                            .rounding(8.)
                            .min_size(vec2(
                                24. + theme.name().chars().count() as f32 * 15.
                                    + if show_count { 20. } else { 0. },
                                34.,
                            ));
                        let resp = ui.add(tab).on_hover_cursor(CursorIcon::PointingHand);
                        if resp.hovered() && !active {
                            ui.painter()
                                .rect_stroke(resp.rect, 8., Stroke::new(1_f32, LINE));
                        }
                        if resp.clicked() {
                            self.theme = theme;
                            self.notice = None;
                            self.error = None;
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let searching = !self.search.is_empty();
                        if searching
                            && button(ui, Icon::Close, "", Tone::Subtle)
                                .on_hover_text("清空搜索")
                                .clicked()
                        {
                            self.search.clear();
                        }
                        ui.add(
                            egui::TextEdit::singleline(&mut self.search)
                                .hint_text("搜索模板或组件")
                                .desired_width(if searching { 156. } else { 194. })
                                .margin(Margin::symmetric(10., 6.)),
                        );
                    });
                });
                if let Some(warning) = &self.warning {
                    ui.colored_label(RED, warning);
                }
                if let Some(error) = &self.error {
                    ui.colored_label(RED, error);
                }
                if let Some(msg) = &self.notice {
                    ui.colored_label(MINT, msg);
                }
                ui.add_space(10.);
                let query = self.search.trim().to_lowercase();
                let visible: Vec<_> = self
                    .items
                    .iter()
                    .enumerate()
                    .filter_map(|(i, item)| matches_query(item, self.theme, &query).then_some(i))
                    .collect();
                if visible.is_empty() {
                    ui.add_space(ui.available_height() * 0.28);
                    ui.vertical_centered(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(60., 60.), Sense::hover());
                        icons::paint(ui.painter(), r.center(), Icon::Layers, 44., LILAC);
                        if query.is_empty() {
                            heading(ui, "还没有自定义模板");
                            caption(ui, "保存喜欢的画布，以后可以一键复用。");
                            ui.add_space(8.);
                            if button(ui, Icon::Plus, "保存当前为模板", Tone::Action).clicked()
                            {
                                *action = Action::Open(Page::Save);
                            }
                        } else {
                            heading(ui, "没有找到匹配的模板");
                            ui.add_space(8.);
                            if button(ui, Icon::Back, "查看全部模板", Tone::Plain).clicked() {
                                self.theme = Theme::All;
                                self.search.clear();
                            }
                        }
                    });
                    return;
                }
                egui::ScrollArea::vertical()
                    .id_salt(("template-grid", self.theme.name(), &query))
                    .auto_shrink([false; 2])
                    .show(ui, |ui| {
                        const GAP: f32 = 18.;
                        let width = ui.available_width() - 12.;
                        let cols = (width / 350.).floor().clamp(1., 5.) as usize;
                        let card_width = ((width - GAP * (cols - 1) as f32) / cols as f32).floor();
                        ui.spacing_mut().item_spacing = vec2(GAP, GAP);
                        for row in visible.chunks(cols) {
                            ui.horizontal(|ui| {
                                for i in row {
                                    self.card(ui, *i, card_width, action);
                                }
                            });
                        }
                    });
            });
    }

    fn card(&self, ui: &mut Ui, index: usize, width: f32, action: &mut Action) {
        let item = &self.items[index];
        let h = (width - 16.) * 9. / 16.;
        let (r, _) = ui.allocate_exact_size(vec2(width, h + 72.), Sense::hover());
        if !ui.is_rect_visible(r) {
            return;
        }
        let id = ui.make_persistent_id(("design", index));
        let image = Rect::from_min_size(r.min + vec2(8., 8.), vec2(width - 16., h));
        let open = ui
            .interact(image, id.with("preview"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let apply_rect =
            Rect::from_center_size(r.right_bottom() + vec2(-50., -32.), vec2(68., 32.));
        let apply = ui
            .interact(apply_rect, id.with("apply"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let p = ui.painter();
        let hovered = open.hovered() || apply.hovered();
        p.rect_filled(r, 13., if hovered { TILE } else { RAIL });
        p.rect_stroke(
            r.shrink(0.5),
            13.,
            Stroke::new(1_f32, if hovered { LILAC } else { LINE }),
        );
        p.rect_filled(image, 8., BG);
        match self.thumbs.get(index) {
            Some(Ok(tex)) => paint_preview(ui, image, tex),
            Some(Err(_)) => {
                p.text(
                    image.center(),
                    Align2::CENTER_CENTER,
                    "预览失败，点击查看详情",
                    FontId::proportional(14.),
                    RED,
                );
            }
            None => {
                p.text(
                    image.center(),
                    Align2::CENTER_CENTER,
                    "正在生成预览…",
                    FontId::proportional(14.),
                    DIM,
                );
            }
        }
        if open.hovered() {
            let badge =
                Rect::from_center_size(image.right_bottom() - vec2(52., 26.), vec2(80., 30.));
            p.rect_filled(badge, 7., Color32::from_black_alpha(176));
            icons::paint(
                p,
                badge.center() - vec2(21., 0.),
                Icon::Eye,
                16.,
                Color32::WHITE,
            );
            p.text(
                badge.center() + vec2(12., 0.),
                Align2::CENTER_CENTER,
                "预览",
                FontId::proportional(14.),
                Color32::WHITE,
            );
        }
        let label = r.left_bottom() + vec2(17., -43.);
        let available = apply_rect.left() - label.x - 8.;
        let mut title = egui::text::LayoutJob::simple_singleline(
            item.name().into(),
            FontId::proportional(16.),
            TEXT,
        );
        title.wrap = egui::text::TextWrapping::truncate_at_width(available);
        let galley = p.layout_job(title);
        p.galley(label - vec2(0., galley.size().y / 2.), galley, TEXT);
        let count = item.design.areas.iter().filter(|a| a.enabled).count();
        p.text(
            label + vec2(0., 22.),
            Align2::LEFT_CENTER,
            format!("{}   ·   {} 个组件", item.theme.name(), count),
            FontId::proportional(13.),
            DIM,
        );
        p.rect_filled(
            apply_rect,
            7.,
            if apply.hovered() { PRIMARY } else { ACTIVE },
        );
        let online = templates::package::connections(&item.design)
            .next()
            .is_some();
        p.text(
            apply_rect.center(),
            Align2::CENTER_CENTER,
            if online { "查看来源" } else { "应用" },
            FontId::proportional(14.),
            if apply.hovered() { TEXT } else { LILAC },
        );
        if open.clicked() {
            *action = Action::Open(Page::Detail(index));
        }
        if apply
            .on_hover_text(if online {
                "离线预览并查看接口来源，确认后联网应用"
            } else {
                "替换当前画布的背景、样式和组件，可撤销"
            })
            .clicked()
        {
            *action = Action::Apply(index);
        }
    }
}

fn matches_query(item: &Entry, theme: Theme, query: &str) -> bool {
    (theme == Theme::All || theme == item.theme)
        && (query.is_empty()
            || item.name().to_lowercase().contains(query)
            || item.theme.name().contains(query)
            || item.design.areas.iter().any(|a| {
                a.title.to_lowercase().contains(query)
                    || templates::label(a.source.kind).contains(query)
            }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_match_the_theme_title_and_component_type_together() {
        let dir =
            std::env::temp_dir().join(format!("dayframe-empty-gallery-{}", std::process::id()));
        let (items, _) = store::load(&dir, &AppConfig::default());
        let results = |theme, query: &str| {
            items
                .iter()
                .filter(|e| matches_query(e, theme, query))
                .map(Entry::name)
                .collect::<Vec<_>>()
        };
        assert_eq!(results(Theme::All, "天气"), ["今日速览"]);
        assert_eq!(results(Theme::Office, "工作台"), ["专注工作台"]);
        assert_eq!(results(Theme::Office, "项目进度"), ["专注工作台"]);
        assert!(results(Theme::Nature, "工作台").is_empty());
        assert!(results(Theme::Mine, "").is_empty());
    }
}

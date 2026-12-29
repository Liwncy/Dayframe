mod gallery;
mod thumbnails;
mod transfer;

use super::icons::{self, button, Icon, Tone};
use super::preview::Preview;
use super::templates::{
    self,
    store::{self, Entry},
    Theme,
};
use crate::config::AppConfig;
use crate::data::weather::Reports;
use crate::ui::*;
use eframe::egui::{
    self, vec2, Align, Align2, Context, Frame, Key, Layout, Margin, Rect, RichText, TextureHandle,
    Ui,
};
use std::path::PathBuf;
use thumbnails::{preview_weather, Thumbnails};

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Browse,
    Detail(usize),
    Save,
}

#[derive(Default)]
enum Action {
    #[default]
    None,
    Back,
    Open(Page),
    Apply(usize),
    Save,
    Delete(usize),
    Import,
    Export(usize),
}

pub(super) enum Event {
    Stay,
    Close,
    Applied(String, Box<Preview>),
}

pub(super) struct TemplateCenter {
    root: PathBuf,
    items: Vec<Entry>,
    // Temporary recipient choices never change the original template or its export.
    personalized: Option<Entry>,
    thumbs: Thumbnails,
    reports: Reports,
    preview: Option<Preview>,
    page: Page,
    theme: Theme,
    search: String,
    name: String,
    focus_name: bool,
    confirming: bool,
    transfer: Option<transfer::Transfer>,
    embed_fonts: bool,
    embed_api: bool,
    notice: Option<String>,
    warning: Option<String>,
    error: Option<String>,
}

impl TemplateCenter {
    pub fn new(ctx: &Context, profile: &AppConfig, reports: &Reports) -> Self {
        Self::from_dir(
            ctx,
            profile,
            reports,
            crate::paths::app_data_dir().join("templates"),
        )
    }

    fn from_dir(ctx: &Context, profile: &AppConfig, reports: &Reports, root: PathBuf) -> Self {
        let (items, warning) = store::load(&root, profile);
        Self {
            thumbs: Thumbnails::new(ctx, &items, reports),
            items,
            personalized: None,
            warning,
            root,
            reports: reports.clone(),
            preview: None,
            page: Page::Browse,
            theme: Theme::All,
            search: String::new(),
            name: String::new(),
            focus_name: false,
            confirming: false,
            transfer: None,
            embed_fonts: true,
            embed_api: false,
            notice: None,
            error: None,
        }
    }

    fn navigate(&mut self, ctx: &Context, page: Page) {
        self.page = page;
        self.personalized = match page {
            Page::Detail(i)
                if self.items[i].design.areas.iter().any(|area| {
                    area.source
                        .widget
                        .custom
                        .as_deref()
                        .is_some_and(super::parameters::available)
                }) =>
            {
                Some(self.items[i].clone())
            }
            _ => None,
        };
        self.preview = (page != Page::Browse).then(|| Preview::new(ctx));
        self.focus_name = page == Page::Save;
        self.embed_fonts = true;
        self.embed_api = false;
        self.confirming = false;
        self.notice = None;
        self.error = None;
        ctx.request_repaint();
    }

    fn refresh_mine(&mut self, ctx: &Context, profile: &AppConfig, message: String) {
        (self.items, self.warning) = store::load(&self.root, profile);
        self.thumbs = Thumbnails::new(ctx, &self.items, &self.reports);
        self.navigate(ctx, Page::Browse);
        self.theme = Theme::Mine;
        self.search.clear();
        self.name.clear();
        self.notice = Some(message);
    }

    pub fn show(&mut self, ctx: &Context, logo: &TextureHandle, profile: &mut AppConfig) -> Event {
        if self.poll_transfer(ctx, profile) {
            return Event::Stay;
        }
        if self.page == Page::Browse {
            if let Some(path) = ctx.input(|i| {
                i.raw
                    .dropped_files
                    .iter()
                    .find_map(|file| file.path.clone())
            }) {
                self.import_file(ctx, path);
                return Event::Stay;
            }
        }
        self.thumbs.poll();
        let mut action = Action::None;
        egui::TopBottomPanel::top("template-nav")
            .exact_height(62.)
            .frame(
                Frame::none()
                    .fill(RAIL)
                    .inner_margin(Margin::symmetric(24., 0.)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.image((logo.id(), vec2(32., 32.)));
                    ui.label(RichText::new("Dayframe").size(20.).strong().color(TEXT));
                    ui.add_space(6.);
                    ui.separator();
                    ui.add_space(6.);
                    heading(
                        ui,
                        match self.page {
                            Page::Browse => "模板中心",
                            Page::Detail(_) => "模板预览",
                            Page::Save => "保存自定义模板",
                        },
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if self.page == Page::Browse {
                            if button(ui, Icon::Plus, "保存当前为模板", Tone::Action).clicked()
                            {
                                action = Action::Open(Page::Save);
                            }
                            if button(ui, Icon::Upload, "导入模板", Tone::Plain)
                                .on_hover_text("选择 .dayframe 文件，或直接拖入窗口")
                                .clicked()
                            {
                                action = Action::Import;
                            }
                            if button(ui, Icon::Back, "返回编辑", Tone::Plain).clicked() {
                                action = Action::Back;
                            }
                        } else if button(ui, Icon::Back, "返回模板中心", Tone::Plain).clicked()
                        {
                            action = Action::Back;
                        }
                    });
                });
            });
        match self.page {
            Page::Browse => self.gallery(ctx, &mut action),
            Page::Detail(i) => self.detail(ctx, Some(i), profile, &mut action),
            Page::Save => self.detail(ctx, None, profile, &mut action),
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            action = Action::Back;
        }
        self.handle(ctx, profile, action)
    }

    fn handle(&mut self, ctx: &Context, profile: &mut AppConfig, action: Action) -> Event {
        match action {
            Action::None => return Event::Stay,
            Action::Back if self.confirming => self.confirming = false,
            Action::Back if self.page == Page::Browse => return Event::Close,
            Action::Back => self.navigate(ctx, Page::Browse),
            Action::Open(page) => self.navigate(ctx, page),
            Action::Apply(i)
                if self.page != Page::Detail(i)
                    && templates::package::connections(&self.items[i].design)
                        .next()
                        .is_some() =>
            {
                self.navigate(ctx, Page::Detail(i));
            }
            Action::Apply(i) => match self
                .personalized
                .as_ref()
                .filter(|_| self.page == Page::Detail(i))
                .unwrap_or(&self.items[i])
                .install(profile)
            {
                Ok(()) => {
                    // Hand the rendered design to the editor before the first
                    // frame. A result pending on the old canvas cannot replace it.
                    let mut preview = self.preview.take().unwrap_or_else(|| Preview::new(ctx));
                    if preview.image.is_none() {
                        preview.image = self
                            .thumbs
                            .get(i)
                            .and_then(|result| result.as_ref().ok())
                            .cloned();
                    }
                    return Event::Applied(self.items[i].name().to_owned(), Box::new(preview));
                }
                Err(error) => self.error = Some(error),
            },
            Action::Save => match store::save(&self.root, &self.name, profile) {
                Ok(saved) => self.refresh_mine(ctx, profile, format!("已保存「{}」", saved.name())),
                Err(error) => self.error = Some(error),
            },
            Action::Import => self.pick_import(ctx),
            Action::Export(i) => self.pick_export(ctx, i),
            Action::Delete(i) => match self.items[i].remove() {
                Ok(()) => self.refresh_mine(ctx, profile, "模板已删除，当前画布未改变".into()),
                Err(error) => self.error = Some(error),
            },
        }
        ctx.request_repaint();
        Event::Stay
    }

    fn detail(
        &mut self,
        ctx: &Context,
        index: Option<usize>,
        profile: &AppConfig,
        action: &mut Action,
    ) {
        let design = index.map_or(profile, |i| &self.items[i].design);
        let preview = self.preview.as_mut().expect("preview page");
        preview.refresh(
            &thumbnails::offline_design(design),
            &preview_weather(design, &self.reports),
        );
        let size = design.resolution;
        egui::SidePanel::right("template-details")
            .resizable(false)
            .exact_width((ctx.screen_rect().width() * 0.25).clamp(264., 330.))
            .frame(side_frame())
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt(("design-sidebar", index))
                    .show(ui, |ui| {
                        if let Some(i) = index {
                            let item = &self.items[i];
                            ui.colored_label(LILAC, item.theme.name());
                            ui.label(RichText::new(item.name()).size(23.).strong().color(TEXT));
                            ui.add_space(6.);
                            caption(
                                ui,
                                "替换背景、网格、样式和组件。\n保留方案名、分辨率和计划任务。",
                            );
                            ui.add_space(8.);
                            let label = if templates::package::connections(design).next().is_some()
                            {
                                transfer::network_notice(ui, design);
                                if let Some(entry) = self.personalized.as_mut() {
                                    heading(ui, "组件参数");
                                    for area in &mut entry.design.areas {
                                        if let Some(def) = area
                                            .source
                                            .widget
                                            .custom
                                            .as_deref_mut()
                                            .filter(|d| super::parameters::available(d))
                                        {
                                            ui.push_id(&area.id, |ui| {
                                                ui.colored_label(LILAC, &area.title);
                                                super::parameters::fields(ui, def, false);
                                                ui.add_space(8.);
                                            });
                                        }
                                    }
                                }
                                "联网并应用到画布"
                            } else {
                                "应用到画布"
                            };
                            if button(ui, Icon::Layers, label, Tone::Action).clicked() {
                                *action = Action::Apply(i);
                            }
                            caption(ui, "应用后可按 Ctrl+Z 撤销");
                            if let Some(error) = &self.error {
                                ui.colored_label(RED, error);
                            }
                            if item.theme == Theme::Mine {
                                divider(ui);
                                if self.personalized.is_some() {
                                    caption(ui, "参数只用于本次应用。导出使用原模板的值。");
                                }
                                if transfer::sharing(
                                    ui,
                                    design,
                                    &mut self.embed_fonts,
                                    &mut self.embed_api,
                                ) {
                                    *action = Action::Export(i);
                                }
                                if let Some(message) = &self.notice {
                                    ui.colored_label(MINT, message);
                                }
                                divider(ui);
                                if self.confirming {
                                    ui.colored_label(RED, "确定删除这个模板？此操作无法撤销。");
                                    ui.horizontal(|ui| {
                                        if button(ui, Icon::Bin, "确认删除", Tone::Danger).clicked()
                                        {
                                            *action = Action::Delete(i);
                                        }
                                        if button(ui, Icon::Close, "取消", Tone::Plain).clicked()
                                        {
                                            self.confirming = false;
                                        }
                                    });
                                } else if button(ui, Icon::Bin, "删除模板", Tone::Subtle).clicked()
                                {
                                    self.confirming = true;
                                }
                            }
                        } else {
                            heading(ui, "模板名称");
                            let input = ui.add(
                                egui::TextEdit::singleline(&mut self.name)
                                    .desired_width(ui.available_width() - 20.)
                                    .margin(Margin::symmetric(9., 6.))
                                    .char_limit(40)
                                    .hint_text("例如，周末阅读"),
                            );
                            if self.focus_name {
                                input.request_focus();
                                self.focus_name = false;
                            }
                            if input.changed() {
                                self.error = None;
                            }
                            if let Some(error) = &self.error {
                                ui.colored_label(RED, error);
                            }
                            caption(ui, "包含当前背景、布局、组件和样式。");
                            ui.add_space(6.);
                            if button(ui, Icon::Save, "保存到我的模板", Tone::Action).clicked()
                                || (input.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
                            {
                                *action = Action::Save;
                            }
                            divider(ui);
                            caption(ui, "仅保存在本机。请保留原始背景图片和字体文件。");
                            if design.areas.iter().any(|a| {
                                !a.source.headers.is_empty()
                                    || !a.source.url.is_empty()
                                    || !a.source.query.is_empty()
                            }) {
                                ui.colored_label(
                                    LILAC,
                                    "接口地址、参数和请求头也会以明文保存在模板中。",
                                );
                            }
                        }
                        divider(ui);
                        heading(ui, &format!("组件  ·  {}", design.areas.len()));
                        for area in &design.areas {
                            let kind = area.source.kind;
                            let (icon, color) = icons::kind_icon(kind);
                            ui.horizontal(|ui| {
                                let (r, _) =
                                    ui.allocate_exact_size(vec2(24., 27.), egui::Sense::hover());
                                icons::paint(
                                    ui.painter(),
                                    r.center(),
                                    icon,
                                    18.,
                                    if area.enabled { color } else { DIM },
                                );
                                let label = if area.title.is_empty() {
                                    templates::label(kind)
                                } else {
                                    &area.title
                                };
                                let title = if area.enabled {
                                    label.into()
                                } else {
                                    format!("{label} · 已隐藏")
                                };
                                ui.add(egui::Label::new(title).truncate());
                            });
                        }
                    });
            });
        egui::CentralPanel::default()
            .frame(Frame::none().fill(BG).inner_margin(24.))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    heading(
                        ui,
                        if index.is_some() {
                            "壁纸预览"
                        } else {
                            "当前画布"
                        },
                    );
                    caption(ui, &format!("{} × {}", size.width, size.height));
                });
                ui.add_space(10.);
                let bounds = ui.available_rect_before_wrap();
                if let Some(error) = &preview.error {
                    ui.colored_label(RED, format!("预览失败，{error}"));
                } else if let Some(image) = preview
                    .image
                    .as_ref()
                    .or_else(|| index.and_then(|i| self.thumbs.get(i)?.as_ref().ok()))
                {
                    paint_preview(ui, bounds, image);
                } else {
                    ui.put(
                        Rect::from_center_size(bounds.center(), vec2(24., 24.)),
                        egui::Spinner::new(),
                    );
                }
            });
    }
}

fn paint_preview(ui: &Ui, bounds: Rect, image: &TextureHandle) {
    let size = image.size_vec2();
    let scale = (bounds.width() / size.x).min(bounds.height() / size.y);
    let rect = Rect::from_center_size(bounds.center(), size * scale);
    egui::Image::new(image).rounding(8.).paint_at(ui, rect);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::templates::Preset;

    #[test]
    fn template_parameters_apply_to_the_canvas_without_changing_the_shared_default() {
        use crate::config::api::{Binding, Parameter};
        let dir = tempfile::tempdir().unwrap();
        let ctx = Context::default();
        let mut profile = AppConfig::default();
        templates::apply(&mut profile, Preset::Desk);
        let mut template = profile.clone();
        let mut widget = crate::config::custom::Definition::example();
        widget.api = Some(Binding {
            url: "https://example.com/data".into(),
            query: [("q".into(), "A".into())].into(),
            parameters: [(
                "q".into(),
                Parameter {
                    label: "地点".into(),
                    ..Default::default()
                },
            )]
            .into(),
            ..Default::default()
        });
        template.areas[0].source.kind = crate::config::SourceKind::Custom;
        template.areas[0].source.widget.custom = Some(Box::new(widget));
        store::save(dir.path(), "可调参数", &template).unwrap();
        let mut center =
            TemplateCenter::from_dir(&ctx, &profile, &Reports::new(), dir.path().into());
        let i = center
            .items
            .iter()
            .position(|e| e.name() == "可调参数")
            .unwrap();
        center.navigate(&ctx, Page::Detail(i));
        let design = &mut center.personalized.as_mut().unwrap().design;
        let b = design.areas[0]
            .source
            .widget
            .custom
            .as_mut()
            .unwrap()
            .api
            .as_mut()
            .unwrap();
        b.query.insert("q".into(), "B".into());
        assert!(matches!(
            center.handle(&ctx, &mut profile, Action::Apply(i)),
            Event::Applied(..)
        ));
        assert_eq!(
            templates::package::connections(&profile)
                .next()
                .unwrap()
                .query["q"],
            "B"
        );
        assert_eq!(
            templates::package::connections(&center.items[i].design)
                .next()
                .unwrap()
                .query["q"],
            "A"
        );
        center.navigate(&ctx, Page::Browse);
        assert!(center.personalized.is_none());
    }

    #[test]
    fn network_template_requires_detail_before_activation_and_export_is_opt_in() {
        let ctx = Context::default();
        let dir = tempfile::tempdir().unwrap();
        let mut profile = AppConfig::default();
        templates::apply(&mut profile, Preset::Desk);
        let mut template = profile.clone();
        let mut def = crate::config::custom::Definition::example();
        def.api = Some(crate::config::api::Binding {
            url: "https://example.org/news".into(),
            ..Default::default()
        });
        template.areas[0].source.kind = crate::config::SourceKind::Custom;
        template.areas[0].source.widget.custom = Some(Box::new(def));
        store::save(dir.path(), "公开新闻", &template).unwrap();
        let mut center =
            TemplateCenter::from_dir(&ctx, &profile, &Reports::new(), dir.path().into());
        let i = center
            .items
            .iter()
            .position(|e| e.name() == "公开新闻")
            .unwrap();
        center.embed_api = true;
        let original = profile.clone();
        assert!(matches!(
            center.handle(&ctx, &mut profile, Action::Apply(i)),
            Event::Stay
        ));
        assert!(center.page == Page::Detail(i));
        assert!(!center.embed_api);
        assert_eq!(profile, original);
        assert!(templates::package::connections(&thumbnails::offline_design(
            &center.items[i].design
        ))
        .next()
        .is_none());
        assert!(matches!(
            center.handle(&ctx, &mut profile, Action::Apply(i)),
            Event::Applied(..)
        ));
        assert_eq!(templates::package::connections(&profile).count(), 1);
    }

    #[test]
    fn preview_and_save_leave_canvas_untouched_then_my_template_can_be_applied() {
        let ctx = Context::default();
        let dir = std::env::temp_dir().join(format!(
            "dayframe-center-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_micros()
        ));
        let mut profile = AppConfig::default();
        templates::apply(&mut profile, Preset::Desk);
        profile.areas[0].title = "读书笔记".into();
        profile.schedule.enabled = true;
        let original = profile.clone();
        let mut center = TemplateCenter::from_dir(&ctx, &profile, &Reports::new(), dir.clone());
        center.handle(&ctx, &mut profile, Action::Open(Page::Detail(0)));
        center.handle(&ctx, &mut profile, Action::Back);
        assert_eq!(profile, original);
        center.handle(&ctx, &mut profile, Action::Open(Page::Save));
        center.name = "我的周一".into();
        center.handle(&ctx, &mut profile, Action::Save);
        assert!(center.error.is_none());
        assert_eq!(profile, original);
        assert_eq!(center.theme, Theme::Mine);
        assert!(center.page == Page::Browse);

        templates::apply(&mut profile, Preset::Paper);
        let custom = center
            .items
            .iter()
            .position(|i| i.theme == Theme::Mine)
            .unwrap();
        let result = center.handle(&ctx, &mut profile, Action::Apply(custom));
        assert!(matches!(result,Event::Applied(name,_) if name=="我的周一"));
        assert_eq!(profile, original);
        center.handle(&ctx, &mut profile, Action::Open(Page::Detail(custom)));
        center.confirming = true;
        center.handle(&ctx, &mut profile, Action::Back);
        assert!(!center.confirming);
        assert!(center.page == Page::Detail(custom));
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        center.confirming = true;
        center.handle(&ctx, &mut profile, Action::Delete(custom));
        assert!(center.items.iter().all(|i| i.theme != Theme::Mine));
        assert_eq!(profile, original);
        std::fs::remove_dir(dir).unwrap();
    }
}

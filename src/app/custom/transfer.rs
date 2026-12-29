use super::*;
use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver, TryRecvError},
};

enum Completed {
    Imported(Box<package::Manifest>),
    Exported(PathBuf, usize),
}

pub(super) struct Transfer {
    status: &'static str,
    rx: Receiver<Result<Completed, String>>,
}

impl Studio {
    fn start_transfer(
        &mut self,
        ctx: &Context,
        status: &'static str,
        work: impl FnOnce() -> anyhow::Result<Completed> + Send + 'static,
    ) {
        let (tx, rx) = mpsc::channel();
        self.error = None;
        self.message = None;
        self.transfer = Some(Transfer { status, rx });
        ctx.request_repaint();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(work().map_err(|e| format!("{e:#}")));
            ctx.request_repaint();
        });
    }

    pub(in crate::app) fn import_file(&mut self, ctx: &Context, path: PathBuf) {
        let root = self.library.root.clone();
        self.start_transfer(ctx, "正在校验组件和素材…", move || {
            Ok(Completed::Imported(Box::new(package::import(
                &root, &path,
            )?)))
        });
    }

    pub(super) fn pick_import(&mut self, ctx: &Context) {
        #[cfg(windows)]
        match preview::widget_dialog(None) {
            Ok(Some(path)) => self.import_file(ctx, path),
            Ok(None) => {}
            Err(e) => self.error = Some(e),
        }
        #[cfg(not(windows))]
        {
            self.message = Some("请将 .dfwidget 文件拖入编辑器".into());
            ctx.request_repaint();
        }
    }

    fn pick_export(
        &mut self,
        ctx: &Context,
        look: Look,
        draft: Definition,
        options: package::Options,
    ) {
        let name = self
            .draft
            .name
            .trim()
            .replace(['\\', '/', ':', '*', '?', '"', '<', '>', '|'], "_");
        let suggested = format!("Dayframe-{name}.dfwidget");
        #[cfg(windows)]
        let destination = match preview::widget_dialog(Some(&suggested)) {
            Ok(Some(path)) => path,
            Ok(None) => return,
            Err(e) => {
                self.error = Some(e);
                return;
            }
        };
        #[cfg(not(windows))]
        let destination = self.library.root.join(format!(
            "{}-{suggested}",
            chrono::Utc::now().timestamp_micros()
        ));
        self.start_transfer(ctx, "正在打包组件和素材…", move || {
            #[cfg(not(windows))]
            std::fs::create_dir_all(destination.parent().unwrap())?;
            let count = package::export(draft, look, &destination, options)?;
            Ok(Completed::Exported(destination, count))
        });
    }

    pub(super) fn poll_transfer(&mut self, ctx: &Context) {
        let Some(job) = &self.transfer else {
            return;
        };
        let result = job.rx.try_recv();
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG))
            .show(ctx, |ui| {
                ui.add_space(ui.available_height() * 0.40);
                ui.vertical_centered(|ui| {
                    ui.add(egui::Spinner::new().size(32.).color(LILAC));
                    ui.add_space(12.);
                    heading(ui, job.status);
                });
            });
        match result {
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_secs(1));
                return;
            }
            Err(TryRecvError::Disconnected) => self.error = Some("组件包处理意外中断".into()),
            Ok(Err(e)) => self.error = Some(format!("组件包处理失败，{e}")),
            Ok(Ok(Completed::Exported(path, count))) => {
                self.message = Some(format!(
                    "已导出组件包，含 {count} 个素材 · {}",
                    path.display()
                ));
            }
            Ok(Ok(Completed::Imported(package))) => {
                let look = package.look;
                match self.library.import(package.widget, look.clone()) {
                    Err(e) => self.error = Some(format!("无法保存到组件库，{e}")),
                    Ok(saved) => {
                        let name = saved.name.clone();
                        let online = saved.connections().next().is_some();
                        if self.draft != self.baseline || self.target.is_some() {
                            self.message =
                                Some(format!("已将「{name}」加入组件库，当前编辑内容已保留"));
                        } else {
                            self.select(saved, true, Some(look));
                            self.message = Some(if online {
                                format!("已导入「{name}」· 已保留 API，当前使用离线示例。插入画布时确认联网来源。")
                            } else {
                                format!("已导入「{name}」· 使用示例数据，可插入画布或绑定 API")
                            });
                        }
                    }
                }
            }
        }
        self.transfer = None;
        ctx.request_repaint();
    }

    pub(super) fn share_dialog(&mut self, ctx: &Context, profile: &AppConfig) {
        let look = self
            .current_look(profile)
            .unwrap_or_else(|| Look::capture(&Default::default(), &profile.appearance.style));
        let mut options = self.sharing.unwrap_or_default();
        let mut reviewed = None;
        let mut close = ctx.input(|i| i.key_pressed(Key::Escape));
        let mut export = false;
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG))
            .show(ctx, |_| {});
        egui::Window::new("导出组件包")
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .anchor(egui::Align2::CENTER_CENTER, vec2(0., 0.))
            .frame(side_frame().rounding(12.))
            .show(ctx, |ui| {
                ui.set_width(408.);
                heading(ui, "导出组件包");
                caption(ui, "独立组件 · .dfwidget");
                divider(ui);
                ui.colored_label(LILAC, &self.draft.name);
                let images = self
                    .draft
                    .elements
                    .iter()
                    .filter(|e| e.image.is_some())
                    .count();
                caption(
                    ui,
                    &format!(
                        "{} × {}   ·   {} 个元素   ·   {} 个图片元素",
                        self.draft.width,
                        self.draft.height,
                        self.draft.elements.len(),
                        images
                    ),
                );
                ui.add_space(8.);
                if let Some(font) = &look.style.font {
                    let label = crate::app::styling::font_name(Some(font));
                    ui.checkbox(&mut options.fonts, format!("打包字体 · {label}"))
                        .on_hover_text(font.display().to_string());
                    caption(
                        ui,
                        if options.fonts {
                            "请确认字体允许分发。接收方无需安装字体。"
                        } else {
                            "未附带字体，接收方将使用系统默认字体。"
                        },
                    );
                } else {
                    caption(ui, "系统默认字体 · 不附带字体文件");
                }
                divider(ui);
                ui.label("包含当前设计、样式、本地图片和示例 JSON");
                caption(
                    ui,
                    "请检查图片和示例中的隐私信息。请求头、实时响应和缓存不会随包导出。",
                );
                if self.draft.connections().next().is_some() || !self.draft.linked_area.is_empty() {
                    divider(ui);
                    match package::portable(&self.draft, profile) {
                        Ok(widget) => {
                            ui.checkbox(&mut options.online, "包含公开 API 绑定");
                            if options.online {
                                ui.colored_label(
                                    LILAC,
                                    "以下地址和参数将明文分享。请核对有无密钥或个人信息。",
                                );
                                egui::ScrollArea::vertical()
                                    .id_salt("widget-api-review")
                                    .max_height(116.)
                                    .show(ui, |ui| {
                                        if let Some(api) = &widget.api {
                                            crate::app::sharing::review(ui, api);
                                        }
                                        if let Some(api) = &widget.linked_api {
                                            ui.label("关联接口 · 无需安装其他卡片");
                                            crate::app::sharing::review(ui, api);
                                        }
                                    });
                                reviewed = Some(widget);
                            } else {
                                caption(ui, "默认离线导出。勾选后，对方插入组件即可联网。");
                            }
                        }
                        Err(e) => {
                            options.online = false;
                            ui.colored_label(LILAC, format!("仅可离线导出。{e}"));
                        }
                    }
                }
                ui.collapsing("查看随包分享的示例 JSON", |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(if options.online { 72. } else { 125. })
                        .show(ui, |ui| {
                            ui.monospace(
                                serde_json::to_string_pretty(&self.draft.sample)
                                    .unwrap_or_default(),
                            );
                        });
                });
                ui.add_space(12.);
                ui.horizontal(|ui| {
                    close |= button(ui, Icon::Back, "取消", Tone::Plain).clicked();
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let label = if options.online {
                            "导出联网组件包"
                        } else {
                            "导出组件包"
                        };
                        export = button(ui, Icon::Download, label, Tone::Action).clicked();
                    });
                });
            });
        self.sharing = Some(options);
        if close || export {
            self.sharing = None;
            if export && !close {
                self.pick_export(
                    ctx,
                    look,
                    reviewed.unwrap_or_else(|| self.draft.clone()),
                    options,
                );
            }
            ctx.request_repaint();
        }
    }
}

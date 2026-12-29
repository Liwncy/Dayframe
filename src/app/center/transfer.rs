use super::super::templates::package;
use super::*;
use std::{
    collections::BTreeSet,
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
};

enum Completed {
    Imported(String),
    Exported(PathBuf, usize),
}

pub(super) struct Transfer {
    status: &'static str,
    rx: Receiver<Result<Completed, String>>,
}

fn suggested_name(name: &str) -> String {
    let cleaned = name.replace(['\\', '/', ':', '*', '?', '"', '<', '>', '|'], "_");
    format!("Dayframe-{cleaned}.dayframe")
}

impl TemplateCenter {
    fn start_transfer(
        &mut self,
        ctx: &Context,
        status: &'static str,
        work: impl FnOnce() -> anyhow::Result<Completed> + Send + 'static,
    ) {
        let (tx, rx) = mpsc::channel();
        self.notice = None;
        self.error = None;
        self.transfer = Some(Transfer { rx, status });
        ctx.request_repaint();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let result = work().map_err(|e| format!("{e:#}"));
            let _ = tx.send(result);
            ctx.request_repaint();
        });
    }

    pub(in crate::app) fn import_file(&mut self, ctx: &Context, path: PathBuf) {
        let root = self.root.clone();
        self.start_transfer(ctx, "正在校验并导入模板…", move || {
            package::import(&root, &path).map(Completed::Imported)
        });
    }

    pub(super) fn pick_import(&mut self, ctx: &Context) {
        #[cfg(windows)]
        match super::super::preview::package_dialog(None) {
            Ok(Some(path)) => self.import_file(ctx, path),
            Ok(None) => {}
            Err(e) => self.error = Some(e),
        }
        #[cfg(not(windows))]
        {
            self.notice = Some("请将 .dayframe 文件拖入模板中心".into());
            ctx.request_repaint();
        }
    }

    pub(super) fn pick_export(&mut self, ctx: &Context, i: usize) {
        let item = &self.items[i];
        let Some(source) = item.saved_path().map(PathBuf::from) else {
            return;
        };
        let suggested = suggested_name(item.name());
        #[cfg(windows)]
        let destination = match super::super::preview::package_dialog(Some(&suggested)) {
            Ok(Some(path)) => path,
            Ok(None) => return,
            Err(e) => {
                self.error = Some(e);
                return;
            }
        };
        #[cfg(not(windows))]
        let destination = self.root.join(format!(
            "{}-{suggested}",
            chrono::Utc::now().timestamp_micros()
        ));
        let fonts = self.embed_fonts;
        let reviewed = if self.embed_api {
            package::connections(&item.design).cloned().collect()
        } else {
            Vec::new()
        };
        self.start_transfer(ctx, "正在打包模板素材…", move || {
            let count = package::export(&source, &destination, fonts, &reviewed)?;
            Ok(Completed::Exported(destination, count))
        });
    }

    pub(super) fn poll_transfer(&mut self, ctx: &Context, profile: &AppConfig) -> bool {
        let Some(job) = &self.transfer else {
            return false;
        };
        match job.rx.try_recv() {
            Err(TryRecvError::Empty) => {
                egui::CentralPanel::default()
                    .frame(Frame::none().fill(BG))
                    .show(ctx, |ui| {
                        ui.add_space(ui.available_height() * 0.40);
                        ui.vertical_centered(|ui| {
                            ui.add(egui::Spinner::new().size(32.).color(LILAC));
                            ui.add_space(12.);
                            heading(ui, job.status);
                        });
                    });
                return true;
            }
            Err(TryRecvError::Disconnected) => self.error = Some("文件处理意外中断".into()),
            Ok(Err(e)) => self.error = Some(format!("模板处理失败，{e}")),
            Ok(Ok(Completed::Imported(name))) => self.refresh_mine(
                ctx,
                profile,
                format!("已导入「{name}」，点击缩略图预览并应用"),
            ),
            Ok(Ok(Completed::Exported(path, count))) => {
                self.notice = Some(format!(
                    "已导出模板包，含 {count} 个素材\n{}",
                    path.display()
                ));
            }
        }
        self.transfer = None;
        false
    }
}

pub(super) fn network_notice(ui: &mut Ui, design: &AppConfig) {
    let origins: BTreeSet<_> = package::connections(design)
        .flat_map(|b| std::iter::once(&b.url).chain(b.image.iter().map(|image| &image.origin)))
        .filter_map(|raw| reqwest::Url::parse(raw).ok())
        .map(|url| url.origin().ascii_serialization())
        .collect();
    heading(ui, "联网来源");
    caption(
        ui,
        "当前为离线预览。应用后，已启用的组件会访问以下来源并按设置刷新。请仅应用可信模板。",
    );
    for origin in origins {
        ui.add(egui::Label::new(origin).wrap());
    }
    ui.add_space(6.);
}

pub(super) fn sharing(
    ui: &mut Ui,
    design: &AppConfig,
    embed_fonts: &mut bool,
    embed_api: &mut bool,
) -> bool {
    let fonts: BTreeSet<_> = design
        .areas
        .iter()
        .filter_map(|a| a.source.widget.style.as_ref()?.font.as_ref())
        .chain(design.appearance.style.font.as_ref())
        .collect();
    let background = if matches!(
        design.appearance.wallpaper,
        crate::config::Wallpaper::File(_)
    ) {
        "随包附带背景图片"
    } else {
        "使用内置背景"
    };
    heading(ui, "分享与迁移");
    caption(ui, background);
    if !fonts.is_empty() {
        let response = ui.checkbox(embed_fonts, format!("打包字体（{} 个）", fonts.len()));
        response.on_hover_ui(|ui| {
            for path in fonts {
                ui.label(super::super::styling::font_name(Some(path)));
            }
        });
        caption(
            ui,
            if *embed_fonts {
                "分享前请确认字体允许分发。"
            } else {
                "接收方将使用系统默认字体。"
            },
        );
    }
    caption(ui, "包含组件内容和天气城市。请先检查个人信息。");
    let count = package::connections(design).count();
    if count > 0 {
        match package::connections(design).try_for_each(crate::app::sharing::shareable) {
            Ok(()) => {
                ui.checkbox(embed_api, format!("包含公开 API 绑定（{count} 个）"));
                if *embed_api {
                    ui.colored_label(LILAC, "以下地址和参数将明文分享，包括隐藏组件。请检查路径、参数中是否有密钥或个人信息。");
                    for api in package::connections(design) {
                        crate::app::sharing::review(ui, api);
                    }
                } else {
                    caption(ui, "默认仅分享离线示例。勾选后，对方应用模板即可联网。");
                }
            }
            Err(err) => {
                *embed_api = false;
                ui.colored_label(LILAC, format!("仅可离线导出。{err}"));
            }
        }
    }
    ui.add_space(4.);
    let custom = design
        .areas
        .iter()
        .any(|a| a.source.widget.custom.is_some());
    if custom {
        caption(
            ui,
            "包含自定义组件的本地图片和示例 JSON。请确认其中没有隐私信息。",
        );
    }
    button(
        ui,
        Icon::Download,
        if *embed_api {
            "导出联网模板包"
        } else if custom {
            "连同示例数据导出"
        } else {
            "导出模板包"
        },
        Tone::Selected,
    )
    .clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dropped_package_opens_in_my_templates_without_changing_the_editor() {
        use std::time::{Duration, Instant};
        let dir = tempfile::tempdir().unwrap();
        let ctx = Context::default();
        let logo = ctx.load_texture(
            "test",
            egui::ColorImage::new([4, 4], TEXT),
            Default::default(),
        );
        let mut design = AppConfig::default();
        templates::apply(&mut design, templates::Preset::Paper);
        let item = store::save(&dir.path().join("other"), "周末", &design).unwrap();
        let bundle = dir.path().join("周末.dayframe");
        package::export(item.saved_path().unwrap(), &bundle, true, &[]).unwrap();
        let mut profile = AppConfig::default();
        let original = profile.clone();
        let mut center =
            TemplateCenter::from_dir(&ctx, &profile, &Reports::new(), dir.path().join("mine"));
        let dropped = egui::DroppedFile {
            path: Some(bundle),
            ..Default::default()
        };
        let input = egui::RawInput {
            dropped_files: vec![dropped],
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            center.show(ctx, &logo, &mut profile);
        });
        let start = Instant::now();
        while center.transfer.is_some() {
            assert!(start.elapsed() < Duration::from_secs(15));
            thread::sleep(Duration::from_millis(10));
            let _ = ctx.run(Default::default(), |ctx| {
                center.show(ctx, &logo, &mut profile);
            });
        }
        assert!(center.error.is_none(), "{:?}", center.error);
        assert_eq!(center.theme, Theme::Mine);
        let selected = center
            .items
            .iter()
            .position(|item| item.name() == "周末")
            .unwrap();
        center.handle(&ctx, &mut profile, Action::Open(Page::Detail(selected)));
        let _ = ctx.run(Default::default(), |ctx| {
            center.show(ctx, &logo, &mut profile);
        });
        assert_eq!(profile, original);
    }

    #[test]
    fn native_save_suggests_a_single_safe_filename() {
        assert_eq!(
            super::suggested_name("春日 / Work:1"),
            "Dayframe-春日 _ Work_1.dayframe"
        );
    }
}

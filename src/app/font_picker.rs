//! Font selection stays inside the editor. A shell extension intercepting the
//! Windows common dialog must not be able to block the editor's event loop.
use super::icons::{button, Icon, Tone};
use crate::{render::fonts, ui::*};
use eframe::egui::{self, vec2, Align, Context, Key, Layout, RichText, Ui};
use std::{
    fs,
    path::PathBuf,
    sync::mpsc::{self, Receiver, TryRecvError},
};

pub(super) enum Action {
    Stay,
    Cancel,
    Apply(PathBuf),
}

struct Entry {
    path: PathBuf,
    name: String,
    directory: bool,
}

enum Selection {
    Directory(PathBuf, Vec<Entry>),
    Font(PathBuf),
}

fn read(path: PathBuf) -> Result<Selection, String> {
    if !fonts::local_path(&path) {
        return Err("请填写本地文件夹或字体文件的完整路径".into());
    }
    let meta = fs::metadata(&path).map_err(|e| format!("无法打开路径，{e}"))?;
    if !meta.is_dir() {
        if fonts::load(&path).is_none() {
            return Err("无法读取字体，请选择有效的 TTF、OTF 或 TTC 文件，大小不超过 64 MB".into());
        }
        return Ok(Selection::Font(path));
    }
    let mut entries = Vec::new();
    for child in fs::read_dir(&path).map_err(|e| format!("无法读取文件夹，{e}"))? {
        let child = child.map_err(|e| format!("无法读取目录项，{e}"))?;
        let directory = child.file_type().is_ok_and(|t| t.is_dir());
        if directory || fonts::supported(&child.path()) {
            entries.push(Entry {
                path: child.path(),
                name: child.file_name().to_string_lossy().into_owned(),
                directory,
            });
        }
    }
    entries.sort_by_cached_key(|e| (!e.directory, e.name.to_lowercase()));
    Ok(Selection::Directory(path, entries))
}

fn entered_path(input: &str) -> PathBuf {
    PathBuf::from(input.trim().trim_matches('"'))
}

pub(super) struct FontPicker {
    target: &'static str,
    shortcuts: Vec<(&'static str, PathBuf)>,
    folder: PathBuf,
    path: String,
    filter: String,
    entries: Vec<Entry>,
    pending: Option<Receiver<Result<Selection, String>>>,
    error: Option<String>,
}

impl FontPicker {
    pub fn new(ctx: &Context, target: &'static str) -> Self {
        let mut shortcuts = Vec::new();
        if let Some(root) = std::env::var_os("WINDIR") {
            shortcuts.push(("系统字体", PathBuf::from(root).join("Fonts")));
        }
        if let Some(dirs) = directories::UserDirs::new() {
            shortcuts.push(("个人目录", dirs.home_dir().to_owned()));
            if let Some(path) = dirs.download_dir() {
                shortcuts.push(("下载", path.to_owned()));
            }
            if let Some(path) = dirs.desktop_dir() {
                shortcuts.push(("桌面", path.to_owned()));
            }
        }
        let mut picker = Self {
            target,
            shortcuts,
            folder: PathBuf::new(),
            path: String::new(),
            filter: String::new(),
            entries: Vec::new(),
            pending: None,
            error: None,
        };
        if let Some((_, path)) = picker.shortcuts.first() {
            picker.open(ctx, path.clone());
        }
        ctx.request_repaint();
        picker
    }

    fn open(&mut self, ctx: &Context, path: PathBuf) {
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        self.error = None;
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            if tx.send(read(path)).is_ok() {
                ctx.request_repaint();
            }
        });
    }

    fn poll(&mut self) -> Option<PathBuf> {
        let result = self.pending.as_ref()?.try_recv();
        match result {
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => self.error = Some("读取中断，请重试".into()),
            Ok(Err(error)) => self.error = Some(error),
            Ok(Ok(Selection::Directory(folder, entries))) => {
                self.folder = folder;
                self.entries = entries;
                self.path.clear();
                self.filter.clear();
            }
            Ok(Ok(Selection::Font(path))) => return Some(path),
        }
        self.pending = None;
        None
    }

    pub fn show(&mut self, ctx: &Context) -> Action {
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            return Action::Cancel;
        }
        if let Some(path) = self.poll() {
            return Action::Apply(path);
        }
        let mut open = true;
        let mut selected = ctx.input(|i| i.raw.dropped_files.iter().find_map(|f| f.path.clone()));
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG))
            .show(ctx, |_| {});
        let size = ctx.screen_rect().size();
        egui::Window::new("导入本地字体")
            .anchor(egui::Align2::CENTER_CENTER, vec2(0., 0.))
            .fixed_size(vec2((size.x - 80.).min(760.), (size.y - 80.).min(580.)))
            .title_bar(false)
            .frame(
                side_frame()
                    .rounding(12.)
                    .stroke(egui::Stroke::new(1_f32, LINE)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    heading(ui, "导入本地字体");
                    caption(ui, self.target);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if button(ui, Icon::Close, "取消", Tone::Subtle).clicked() {
                            open = false;
                        }
                    });
                });
                ui.add_space(6.);
                ui.add_enabled_ui(self.pending.is_none(), |ui| {
                    ui.horizontal(|ui| {
                        let response = ui.add_sized(
                            [ui.available_width() - 90., 32.],
                            egui::TextEdit::singleline(&mut self.path)
                                .hint_text("粘贴字体或文件夹的完整路径，或将字体文件拖到这里"),
                        );
                        let enter =
                            response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                        if button(ui, Icon::Upload, "打开", Tone::Action).clicked() || enter {
                            selected = Some(entered_path(&self.path));
                        }
                    });
                    ui.horizontal(|ui| {
                        if let Some(parent) = self.folder.parent() {
                            if button(ui, Icon::Back, "上一级", Tone::Plain).clicked() {
                                selected = Some(parent.to_owned());
                            }
                        }
                        for (title, path) in &self.shortcuts {
                            if ui.selectable_label(self.folder == *path, *title).clicked() {
                                selected = Some(path.clone());
                            }
                        }
                        #[cfg(windows)]
                        {
                            // SAFETY: a read-only drive bitmask, no pointers or handles.
                            let drives = unsafe {
                                windows_sys::Win32::Storage::FileSystem::GetLogicalDrives()
                            };
                            egui::ComboBox::from_id_salt("drive")
                                .selected_text("磁盘")
                                .width(72.)
                                .show_ui(ui, |ui| {
                                    for drive in b'A'..=b'Z' {
                                        if drives & (1 << (drive - b'A')) != 0 {
                                            let root = format!("{}:\\", drive as char);
                                            if ui.selectable_label(false, &root).clicked() {
                                                selected = Some(root.into());
                                            }
                                        }
                                    }
                                });
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.filter)
                                    .desired_width(160.)
                                    .hint_text("筛选文件名"),
                            );
                        });
                    });
                });
                divider(ui);
                if let Some(error) = &self.error {
                    ui.colored_label(RED, error);
                }
                if self.pending.is_some() {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        caption(ui, "正在读取，可按 Esc 取消");
                    });
                } else {
                    ui.add(
                        egui::Label::new(
                            RichText::new(self.folder.display().to_string()).color(DIM),
                        )
                        .truncate(),
                    )
                    .on_hover_text(self.folder.display().to_string());
                    if let Some(path) = self.list(ui) {
                        selected = Some(path);
                    }
                }
            });
        if !open {
            return Action::Cancel;
        }
        if let Some(path) = selected {
            self.open(ctx, path);
        }
        Action::Stay
    }

    fn list(&self, ui: &mut Ui) -> Option<PathBuf> {
        let query = self.filter.trim().to_lowercase();
        let rows: Vec<_> = self
            .entries
            .iter()
            .filter(|e| query.is_empty() || e.name.to_lowercase().contains(&query))
            .collect();
        if rows.is_empty() {
            caption(ui, "没有匹配的文件夹或 TTF、OTF、TTC 字体");
        }
        let mut selection = None;
        egui::ScrollArea::vertical()
            .id_salt((&self.folder, &query))
            .auto_shrink([false, false])
            .show_rows(ui, 32., rows.len(), |ui, range| {
                for item in &rows[range] {
                    let (kind, color) = if item.directory {
                        ("文件夹", LILAC)
                    } else {
                        ("字体", MINT)
                    };
                    ui.horizontal(|ui| {
                        ui.add_sized(
                            [52., 32.],
                            egui::Label::new(RichText::new(kind).color(color)),
                        );
                        if ui
                            .add_sized(
                                [ui.available_width(), 32.],
                                egui::Button::new(&item.name).truncate().frame(false),
                            )
                            .on_hover_text(if item.directory {
                                "打开文件夹"
                            } else {
                                "应用该字体"
                            })
                            .clicked()
                        {
                            selection = Some(item.path.clone());
                        }
                    });
                }
            });
        selection
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browse_filters_files_and_rejects_invalid_fonts_without_applying_them() {
        let root = tempfile::tempdir().unwrap();
        let base = root.path();
        fs::create_dir(base.join("子目录")).unwrap();
        for file in ["A.ttf", "b.TTC", "x.OTF", "other.txt"] {
            fs::write(base.join(file), b"invalid font").unwrap();
        }
        let Selection::Directory(_, entries) = read(base.into()).unwrap() else {
            panic!()
        };
        assert_eq!(
            entries.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(),
            ["子目录", "A.ttf", "b.TTC", "x.OTF"]
        );
        assert!(read(base.join("A.ttf")).is_err());
        assert!(read(base.join("missing.ttf")).is_err());
        assert!(read("relative.ttf".into()).is_err());
    }

    #[test]
    fn copied_paths_and_cancel_do_not_require_a_native_dialog() {
        let path = std::env::temp_dir().join("字体 副本.ttf");
        assert_eq!(entered_path(&format!(" \"{}\" ", path.display())), path);
        let ctx = Context::default();
        let mut picker = FontPicker::new(&ctx, "全局样式");
        let mut raw = egui::RawInput::default();
        raw.events.push(egui::Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        });
        let _ = ctx.run(raw, |ctx| {
            assert!(matches!(picker.show(ctx), Action::Cancel))
        });
    }
}

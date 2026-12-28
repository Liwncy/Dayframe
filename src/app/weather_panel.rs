use eframe::egui::{self, Context, Ui};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Instant;

use crate::config::{AppConfig, WeatherLocation};
use crate::data::weather::{self, City, Report, Reports};
use crate::ui::{caption, DIM, RED};

fn worker<T: Send + 'static>(
    ctx: &Context,
    job: impl FnOnce() -> T + Send + 'static,
) -> Receiver<T> {
    let ctx = ctx.clone();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(job());
        ctx.request_repaint();
    });
    rx
}

#[derive(Default)]
pub(super) struct WeatherPanel {
    pub reports: Reports,
    loading: Option<Receiver<Reports>>,
    refreshed: Option<Instant>,
    force: bool,
    query: String,
    searching: Option<Receiver<anyhow::Result<Vec<City>>>>,
    results: Vec<City>,
    error: Option<&'static str>,
}

impl WeatherPanel {
    pub fn poll(&mut self, ctx: &Context, cfg: &AppConfig) {
        let places = weather::locations(cfg);
        if let Some(rx) = &self.loading {
            match rx.try_recv() {
                Ok(data) => {
                    self.reports = data;
                    self.refreshed = Some(Instant::now());
                    self.loading = None;
                }
                Err(TryRecvError::Disconnected) => {
                    self.reports = places
                        .iter()
                        .cloned()
                        .map(|p| (p, Report::Unavailable))
                        .collect();
                    self.refreshed = Some(Instant::now());
                    self.loading = None;
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        if let Some(rx) = &self.searching {
            match rx.try_recv() {
                Ok(Ok(results)) => {
                    self.error = results
                        .is_empty()
                        .then_some("未找到匹配的城市，可试试拼音或英文名。");
                    self.results = results;
                    self.searching = None;
                }
                Err(TryRecvError::Empty) => {}
                _ => {
                    self.error = Some("城市搜索失败，请检查网络后重试。");
                    self.searching = None;
                }
            }
        }
        if self.loading.is_some() {
            return;
        }
        self.reports.retain(|p, _| places.contains(p));
        let expired = self
            .refreshed
            .is_none_or(|t| t.elapsed() >= weather::REFRESH_INTERVAL);
        if !places.is_empty() && (self.force || expired || places.len() != self.reports.len()) {
            let force = std::mem::take(&mut self.force);
            self.loading = Some(worker(ctx, move || weather::load(&places, force)));
        }
    }

    pub fn draw(&mut self, ui: &mut Ui, location: &mut Option<WeatherLocation>, enabled: bool) {
        let place = location.clone().unwrap_or_default();
        ui.label(format!("天气城市   {}", place.name));
        if enabled {
            match self.reports.get(&place) {
                Some(Report::Ready(v)) => {
                    caption(
                        ui,
                        &format!(
                            "{}  ·  {}°C   {}{}",
                            v.summary(),
                            v.temperature,
                            if v.stale { "缓存 " } else { "" },
                            v.time.format("%m-%d %H:%M")
                        ),
                    );
                }
                Some(Report::Unavailable | Report::OnApply) => {
                    ui.colored_label(RED, "暂时没有天气数据");
                }
                None => caption(ui, "正在获取天气…"),
            }
        } else {
            caption(ui, "图层隐藏时暂停更新");
        }
        let loading = self.loading.is_some() || self.force;
        if ui
            .add_enabled(
                enabled && !loading,
                egui::Button::new(if loading {
                    "刷新中…"
                } else {
                    "刷新天气"
                }),
            )
            .clicked()
        {
            self.force = true;
            ui.ctx().request_repaint();
        }
        ui.add_space(4.);
        caption(ui, "切换城市");
        let mut submit = false;
        ui.horizontal(|ui| {
            let entry = ui.add(
                egui::TextEdit::singleline(&mut self.query)
                    .hint_text("城市名或拼音")
                    .char_limit(60)
                    .desired_width((ui.available_width() - 70.).max(60.)),
            );
            if entry.changed() {
                self.results.clear();
                self.error = None;
                self.searching = None;
            }
            let searching = self.searching.is_some();
            let enter = entry.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let button = ui.add_enabled(
                !searching,
                egui::Button::new(if searching { "查询中" } else { "搜索" }),
            );
            submit = !searching && (button.clicked() || enter);
        });
        if submit {
            let name = self.query.trim().to_owned();
            self.results.clear();
            self.error = None;
            if name.chars().count() < 2 {
                self.error = Some("请输入至少两个字。");
            } else {
                self.searching = Some(worker(ui.ctx(), move || weather::search(&name)));
            }
        }
        if let Some(error) = self.error {
            ui.colored_label(RED, error);
        }
        let mut chosen = None;
        for city in &self.results {
            let text = format!("{}  {}", city.location.name, city.region);
            if ui.selectable_label(city.location == place, text).clicked() {
                chosen = Some(city.location.clone());
            }
        }
        if let Some(city) = chosen {
            *location = Some(city);
            self.results.clear();
            self.query.clear();
        }
        ui.add_space(3.);
        caption(
            ui,
            "每 15 分钟更新，时间为城市当地时间。仅查询所选城市，不读取设备位置。",
        );
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(DIM, "数据");
            ui.hyperlink_to("Open-Meteo", "https://open-meteo.com/");
            ui.hyperlink_to("GeoNames", "https://www.geonames.org/");
        });
    }
}

//! Background refresh for enabled custom widgets. One in-flight job per binding.
//! Dropping an entry drops its receiver, so late replies cannot enter a new binding.
use crate::config::{api::Binding, AppConfig};
#[cfg(test)]
mod tests;
use crate::data::api::{self, Report, Snapshots};
use crate::ui::{caption, MINT, RED};
use eframe::egui::{Context, Ui};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::mpsc::{self, Receiver, TryRecvError},
    time::{Duration, Instant},
};

#[derive(Default)]
struct Entry {
    result: Option<Report>,
    pending: Option<Receiver<Report>>,
    checked: Option<Instant>,
    checked_day: Option<chrono::NaiveDate>,
}

impl Entry {
    fn due_in(&self, b: &Binding, now: Instant) -> Option<Duration> {
        if self.pending.is_some() {
            return None;
        }
        if b.refresh_daily
            && b.refresh_minutes != 0
            && self.checked_day != Some(chrono::Local::now().date_naive())
        {
            return Some(Duration::ZERO);
        }
        match self.checked {
            None => Some(Duration::ZERO),
            Some(_) if b.refresh_minutes == 0 => None,
            Some(t) => Some(
                Duration::from_secs(u64::from(b.refresh_minutes) * 60)
                    .saturating_sub(now.saturating_duration_since(t)),
            ),
        }
    }
}

pub(super) fn start(ctx: &Context, b: &Binding) -> Receiver<Report> {
    let (tx, rx) = mpsc::channel();
    let ctx = ctx.clone();
    let b = b.clone();
    std::thread::spawn(move || {
        if tx.send(api::load(&b)).is_ok() {
            ctx.request_repaint();
        }
    });
    rx
}

#[derive(Default)]
pub(super) struct Feeds {
    entries: BTreeMap<Binding, Entry>,
}

impl Feeds {
    pub fn report(&self, b: &Binding) -> Option<&Report> {
        self.entries.get(b)?.result.as_ref()
    }

    pub fn snapshots(&self, cfg: &AppConfig) -> Snapshots {
        api::snapshots(cfg, |b| self.report(b))
    }

    pub fn waiting(&self, cfg: &AppConfig) -> bool {
        api::bindings(cfg).any(|(_, b)| self.report(b).is_none())
    }

    pub fn accept(&mut self, b: Binding, report: Report) {
        self.entries.insert(
            b,
            Entry {
                result: Some(report),
                checked: Some(Instant::now()),
                checked_day: Some(chrono::Local::now().date_naive()),
                pending: None,
            },
        );
    }

    pub fn poll(&mut self, ctx: &Context, cfg: &AppConfig) -> bool {
        let active: BTreeSet<_> = api::bindings(cfg).map(|(_, b)| b).collect();
        self.entries.retain(|b, _| active.contains(b));
        for b in active {
            self.entries.entry(b.clone()).or_default();
        }
        let now = Instant::now();
        let mut active_jobs = 0;
        let mut changed = false;
        for (binding, e) in &mut self.entries {
            let Some(rx) = &e.pending else {
                continue;
            };
            let mut r = match rx.try_recv() {
                Ok(v) => v,
                Err(TryRecvError::Disconnected) => Report::failed("请求线程已退出"),
                Err(TryRecvError::Empty) => {
                    active_jobs += 1;
                    continue;
                }
            };
            if r.error.is_some() && binding.cache {
                // Retain a more recent in-memory success if writing the disk cache failed.
                if let Some(last) = &e.result {
                    if last.updated > r.updated
                        && !binding.url.contains("{date}")
                        && !binding.url.contains("{yyyymmdd}")
                    {
                        r.data.clone_from(&last.data);
                        r.updated = last.updated;
                    }
                }
            }
            // A stable image URL can serve different bytes on every refresh.
            if r.error.is_none()
                && (binding.image.is_some()
                    || e.result.as_ref().is_some_and(|last| last.data != r.data))
            {
                changed = true;
            }
            e.result = Some(r);
            e.checked = Some(now);
            e.pending = None;
        }
        for (b, e) in &mut self.entries {
            if let Some(wait) = e.due_in(b, now) {
                if wait.is_zero() {
                    if active_jobs < api::PARALLEL {
                        e.pending = Some(start(ctx, b));
                        e.checked_day = Some(chrono::Local::now().date_naive());
                        active_jobs += 1;
                    }
                } else {
                    ctx.request_repaint_after(wait);
                }
            }
        }
        if active_jobs > 0 {
            ctx.request_repaint_after(Duration::from_secs(1));
        }
        changed
    }

    pub fn controls(&mut self, ui: &mut Ui, b: &Binding, enabled: bool) {
        if !enabled {
            caption(ui, "已隐藏，暂停刷新");
            return;
        }
        let Some(e) = self.entries.get_mut(b) else {
            caption(ui, "等待更新");
            return;
        };
        if let Some(r) = &e.result {
            ui.colored_label(if r.error.is_some() { RED } else { MINT }, r.summary());
            if let Some(err) = &r.error {
                caption(ui, err);
            }
        }
        if b.refresh_minutes == 0 {
            caption(ui, "打开方案、手动刷新和计划任务时请求");
        } else {
            caption(ui, &format!("每 {} 分钟刷新", b.refresh_minutes));
        }
        if e.pending.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                caption(ui, "正在请求…");
            });
        } else if ui.button("立即刷新").clicked() {
            e.checked = None;
            ui.ctx().request_repaint();
        }
    }
}

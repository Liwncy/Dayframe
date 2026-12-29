use super::*;
use crate::config::{custom::Definition, SourceKind};

fn setup() -> (AppConfig, Binding) {
    let b = Binding {
        url: "https://example.com/data".into(),
        refresh_minutes: 2,
        ..Default::default()
    };
    let mut cfg = AppConfig::default();
    let mut def = Definition::example();
    def.api = Some(b.clone());
    cfg.areas[0].source.kind = SourceKind::Custom;
    cfg.areas[0].source.widget.custom = Some(Box::new(def));
    (cfg, b)
}

fn ready(value: u32) -> Report {
    Report {
        data: Some(serde_json::json!({"total":value}).into()),
        error: None,
        updated: Some(chrono::Local::now()),
        ..Report::failed("")
    }
}

#[test]
fn refresh_interval_and_no_duplicate_pending_request() {
    let (_, mut b) = setup();
    let mut e = Entry::default();
    let now = Instant::now();
    assert_eq!(e.due_in(&b, now), Some(Duration::ZERO));
    e.checked = Some(now);
    assert_eq!(
        e.due_in(&b, now + Duration::from_secs(115)),
        Some(Duration::from_secs(5))
    );
    assert_eq!(
        e.due_in(&b, now + Duration::from_secs(120)),
        Some(Duration::ZERO)
    );
    b.refresh_minutes = 0;
    assert!(e.due_in(&b, now + Duration::from_secs(3600)).is_none());
    e.checked = None;
    e.pending = Some(mpsc::channel().1);
    assert!(e.due_in(&b, now).is_none());
}

#[test]
fn refresh_keeps_memory_cache_and_only_signals_changed_live_values() {
    let (cfg, b) = setup();
    let mut feeds = Feeds::default();
    let ctx = Context::default();
    feeds.accept(b.clone(), ready(5));
    // A successful reply can still be in memory when disk writes are unavailable.
    let mut complete = |report| {
        let (tx, rx) = mpsc::channel();
        feeds.entries.get_mut(&b).unwrap().pending = Some(rx);
        tx.send(report).unwrap();
        let changed = feeds.poll(&ctx, &cfg);
        let report = feeds.report(&b).unwrap();
        (
            changed,
            report.data.as_ref().unwrap()["total"].as_u64(),
            report.error.is_some(),
        )
    };
    assert_eq!(complete(Report::failed("offline")), (false, Some(5), true));
    assert_eq!(complete(ready(5)), (false, Some(5), false));
    assert_eq!(complete(ready(6)), (true, Some(6), false));
}

#[test]
fn changed_sources_ignore_late_responses_and_removed_layers_stop_refresh() {
    let (mut cfg, old) = setup();
    let mut feeds = Feeds::default();
    let ctx = Context::default();
    feeds.accept(old.clone(), ready(1));
    let (tx, rx) = mpsc::channel();
    feeds.entries.get_mut(&old).unwrap().pending = Some(rx);
    let new = Binding {
        url: "https://example.com/other".into(),
        ..old.clone()
    };
    cfg.areas[0].source.widget.custom.as_mut().unwrap().api = Some(new.clone());
    feeds.accept(new.clone(), ready(2));
    tx.send(ready(99)).unwrap();
    assert!(!feeds.poll(&ctx, &cfg));
    assert!(feeds.report(&old).is_none());
    assert_eq!(feeds.snapshots(&cfg).primary["area-1"]["total"], 2);
    let (tx, rx) = mpsc::channel();
    feeds.entries.get_mut(&new).unwrap().pending = Some(rx);
    tx.send(ready(3)).unwrap();
    assert!(feeds.poll(&ctx, &cfg));
    assert_eq!(feeds.snapshots(&cfg).primary["area-1"]["total"], 3);
    cfg.areas[0].enabled = false;
    feeds.poll(&ctx, &cfg);
    assert!(feeds.entries.is_empty());
}

#[test]
fn daily_binding_refreshes_after_midnight_without_overriding_manual_mode() {
    let b = Binding {
        refresh_daily: true,
        refresh_minutes: 1440,
        ..Default::default()
    };
    let now = Instant::now();
    let mut e = Entry {
        checked: Some(now),
        checked_day: chrono::Local::now().date_naive().pred_opt(),
        ..Default::default()
    };
    assert_eq!(e.due_in(&b, now), Some(Duration::ZERO));
    assert_eq!(
        e.due_in(
            &Binding {
                refresh_minutes: 0,
                ..b.clone()
            },
            now
        ),
        None
    );
    e.checked_day = Some(chrono::Local::now().date_naive());
    assert_eq!(e.due_in(&b, now), Some(Duration::from_secs(86400)));
}

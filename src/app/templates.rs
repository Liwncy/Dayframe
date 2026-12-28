pub(super) mod package;
pub(super) mod store;
use crate::config::{
    AppConfig, Appearance, AreaConfig, AreaRect, GridConfig, SourceConfig, SourceKind, Wallpaper,
};
use crate::layout::collision::rects_overlap;
use chrono::{Datelike, Local};
use SourceKind::*;

pub const KINDS: [SourceKind; 10] = [
    Weather, Lunar, Holiday, DailyQuote, Date, Calendar, Checklist, Progress, Countdown, FixedText,
];

pub fn label(kind: SourceKind) -> &'static str {
    match kind {
        Custom => "自定义组件",
        Weather => "天气",
        Lunar => "农历",
        Holiday => "节假日",
        DailyQuote => "每日一句",
        Date => "日期",
        Calendar => "月历",
        Checklist => "清单",
        Progress => "进度",
        Countdown => "倒数日",
        FixedText => "文字",
        Empty => "标题",
        HttpJson => "JSON 接口",
        HttpImage => "图片接口",
        HttpText => "文本接口",
    }
}

pub fn widget(kind: SourceKind) -> AreaConfig {
    let mut source = SourceConfig {
        kind,
        ..SourceConfig::default()
    };
    let mut title = label(kind);
    let (col_span, row_span) = match kind {
        Custom => {
            source.widget.custom = Some(Box::new(crate::config::custom::Definition::example()));
            (4, 2)
        }
        Weather => {
            source.widget.location = Some(Default::default());
            (4, 2)
        }
        Lunar | Holiday => (4, 2),
        DailyQuote => (6, 2),
        Date => {
            source.widget.panel = false;
            (5, 3)
        }
        Calendar => (4, 5),
        Checklist => {
            title = "今日清单";
            source.widget.text = "[x] 整理工作计划\n阅读 30 分钟\n傍晚散步".into();
            (4, 3)
        }
        Progress => {
            title = "年度进度";
            source.widget.year_progress = true;
            (4, 2)
        }
        Countdown => {
            title = "新年倒数";
            source.widget.target_date = format!("{}-01-01", Local::now().year() + 1);
            (4, 2)
        }
        _ => {
            source.widget.text = "慢一点，去看风景。".into();
            (4, 2)
        }
    };
    AreaConfig {
        id: String::new(),
        title: title.into(),
        enabled: true,
        rect: AreaRect {
            col: 0,
            row: 0,
            col_span,
            row_span,
        },
        source,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Theme {
    #[default]
    All,
    Minimal,
    Office,
    Nature,
    Mine,
}

impl Theme {
    pub const FILTERS: [Self; 5] = [
        Self::All,
        Self::Minimal,
        Self::Office,
        Self::Nature,
        Self::Mine,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::All => "全部",
            Self::Minimal => "极简",
            Self::Office => "效率办公",
            Self::Nature => "自然风景",
            Self::Mine => "我的模板",
        }
    }
}

#[derive(Clone, Copy)]
pub enum Preset {
    Plan,
    Forest,
    Trip,
    Today,
    Paper,
    Midnight,
    Mint,
    Focus,
    Desk,
}

pub const BUILTINS: [(&str, Theme, Preset); 9] = [
    ("纸上日光", Theme::Minimal, Preset::Paper),
    ("专注工作台", Theme::Office, Preset::Focus),
    ("今日速览", Theme::Nature, Preset::Today),
    ("山间留白", Theme::Nature, Preset::Forest),
    ("深空时标", Theme::Minimal, Preset::Midnight),
    ("晨间日程", Theme::Office, Preset::Desk),
    ("薄荷晨雾", Theme::Minimal, Preset::Mint),
    ("每日计划", Theme::Office, Preset::Plan),
    ("远行倒数", Theme::Nature, Preset::Trip),
];

fn area(kind: SourceKind, col: u32, row: u32) -> AreaConfig {
    let mut area = widget(kind);
    area.rect.col = col;
    area.rect.row = row;
    area
}

fn sized(kind: SourceKind, col: u32, row: u32, w: u32, h: u32) -> AreaConfig {
    let mut item = area(kind, col, row);
    item.rect.col_span = w;
    item.rect.row_span = h;
    item
}

fn floating(mut area: AreaConfig) -> AreaConfig {
    area.source.widget.panel = false;
    area
}

pub fn apply(config: &mut AppConfig, preset: Preset) {
    use Preset::*;
    let (wallpaper, accent, mut areas) = match preset {
        Today => (
            Wallpaper::Lake,
            [183, 204, 255],
            vec![
                area(Date, 0, 0),
                area(Weather, 8, 0),
                area(Lunar, 8, 3),
                area(Holiday, 8, 6),
                area(DailyQuote, 0, 6),
            ],
        ),
        Forest => (
            Wallpaper::Forest,
            [152, 235, 192],
            vec![area(Date, 0, 0), area(FixedText, 0, 6)],
        ),
        Trip => (
            Wallpaper::Dunes,
            [255, 194, 139],
            vec![
                area(Date, 0, 0),
                area(Countdown, 8, 6),
                area(Progress, 0, 6),
            ],
        ),
        Plan => (
            Wallpaper::Lake,
            [185, 199, 255],
            vec![
                area(Date, 0, 0),
                area(Calendar, 8, 0),
                area(Checklist, 0, 5),
                area(Progress, 8, 6),
            ],
        ),
        Paper => (
            Wallpaper::Paper,
            [172, 75, 46],
            vec![
                sized(Date, 0, 1, 6, 3),
                floating(sized(DailyQuote, 0, 5, 6, 2)),
            ],
        ),
        Midnight => (
            Wallpaper::Solid,
            [150, 176, 255],
            vec![
                sized(Date, 3, 1, 7, 4),
                floating(sized(Progress, 3, 5, 6, 2)),
            ],
        ),
        Mint => (
            Wallpaper::Mint,
            [23, 110, 89],
            vec![
                sized(Date, 0, 2, 6, 4),
                floating(sized(Calendar, 7, 1, 5, 6)),
            ],
        ),
        Focus => {
            let mut list = sized(Checklist, 0, 4, 5, 4);
            list.title = "工作清单".into();
            list.source.widget.text =
                "[x] 梳理今日优先级\n整理会议记录\n完成方案初稿\n下班前复盘".into();
            let mut progress = sized(Progress, 7, 6, 5, 2);
            progress.title = "项目进度".into();
            progress.source.widget.year_progress = false;
            progress.source.widget.percent = 68;
            (
                Wallpaper::Indigo,
                [160, 220, 255],
                vec![
                    area(Date, 0, 0),
                    list,
                    sized(Calendar, 7, 0, 5, 5),
                    progress,
                ],
            )
        }
        Desk => {
            let mut plan = sized(FixedText, 0, 0, 6, 3);
            plan.title = "上午安排".into();
            plan.source.widget.text =
                "09:30    团队晨会\n10:00    方案评审\n11:30    整理反馈".into();
            let mut list = sized(Checklist, 0, 4, 6, 4);
            list.title = "今日待办".into();
            list.source.widget.text = "确认交付清单\n同步项目进展\n预约下次沟通".into();
            (
                Wallpaper::Dawn,
                [94, 79, 178],
                vec![
                    plan,
                    list,
                    area(Date, 7, 0),
                    sized(Holiday, 7, 4, 5, 2),
                    sized(Progress, 7, 6, 5, 2),
                ],
            )
        }
    };
    let mut style = crate::config::CardStyle {
        accent,
        glass: true,
        opacity: 46,
        ..Default::default()
    };
    let mut dim = 6;
    match preset {
        Paper | Mint | Desk => {
            dim = 0;
            style.text_color = match preset {
                Paper => [72, 51, 40],
                Mint => [22, 64, 56],
                _ => [32, 38, 75],
            };
            style.panel_color = [251, 252, 255];
            style.opacity = 63;
        }
        Midnight => dim = 0,
        Focus => {
            style.opacity = 55;
            style.panel_color = [14, 22, 62];
        }
        _ => {}
    }
    for (i, item) in areas.iter_mut().enumerate() {
        item.id = format!("area-{}", i + 1);
        if item.source.kind == Weather {
            if let Some(existing) = config
                .areas
                .iter()
                .find(|a| a.enabled && a.source.kind == Weather)
            {
                item.source.widget.location = existing.source.widget.location.clone();
            }
        }
    }
    config.appearance = Appearance {
        wallpaper,
        style,
        dim,
    };
    let base = config.resolution.width.min(config.resolution.height);
    config.grid = GridConfig {
        margin: base / 16,
        gap: base / 70,
        ..Default::default()
    };
    config.areas = areas;
}

/// Prefer the full-size widget. When space is limited, use the largest
/// unoccupied rectangle that fits its requested dimensions.
pub fn placement(config: &AppConfig, requested: AreaRect) -> Option<AreaRect> {
    let grid = config.grid;
    let mut sizes = Vec::new();
    for w in 1..=requested.col_span.min(grid.columns) {
        for h in 1..=requested.row_span.min(grid.rows) {
            sizes.push((w, h));
        }
    }
    sizes.sort_by_key(|(w, h)| std::cmp::Reverse(w * h));
    for (col_span, row_span) in sizes {
        for row in 0..=grid.rows - row_span {
            for col in 0..=grid.columns - col_span {
                let candidate = AreaRect {
                    col,
                    row,
                    col_span,
                    row_span,
                };
                if config
                    .areas
                    .iter()
                    .all(|a| !a.enabled || !rects_overlap(candidate, a.rect))
                {
                    return Some(candidate);
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{parse_json, validate_config};
    #[test]
    fn templates_round_trip_and_leave_user_settings_intact() {
        let mut cfg = AppConfig::default();
        cfg.schedule.enabled = true;
        cfg.resolution.width = 1920;
        for (_, _, preset) in BUILTINS {
            apply(&mut cfg, preset);
            assert!(cfg.schedule.enabled);
            assert_eq!(cfg.resolution.width, 1920);
            assert_eq!(
                parse_json(&serde_json::to_string(&cfg).unwrap()).unwrap(),
                cfg
            );
            for kind in KINDS {
                let mut area = widget(kind);
                area.rect = placement(&cfg, area.rect).unwrap();
                area.id = "added".into();
                cfg.areas.push(area);
                validate_config(&cfg).unwrap();
                cfg.areas.pop();
            }
        }
    }
    #[test]
    fn existing_profile_loads_without_widget_fields_and_bad_coordinates_are_rejected() {
        let mut config = AppConfig::default();
        let mut legacy = serde_json::to_value(&config).unwrap();
        legacy["areas"][0]["source"]
            .as_object_mut()
            .unwrap()
            .remove("widget");
        legacy.as_object_mut().unwrap().remove("appearance");
        assert_eq!(parse_json(&legacy.to_string()).unwrap(), config);
        apply(&mut config, Preset::Today);
        config
            .areas
            .iter_mut()
            .find(|a| a.source.kind == Weather)
            .unwrap()
            .source
            .widget
            .location
            .as_mut()
            .unwrap()
            .latitude_e4 = 910000;
        assert!(validate_config(&config).is_err());
    }
    #[test]
    fn full_grid_blocks_placement_until_layer_is_hidden() {
        let mut cfg = AppConfig::default();
        cfg.grid.columns = 6;
        cfg.grid.rows = 3;
        assert!(placement(&cfg, widget(Date).rect).is_none());
        cfg.areas[0].enabled = false;
        assert!(placement(&cfg, widget(Date).rect).is_some());
    }
}

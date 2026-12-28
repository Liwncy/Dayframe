use std::fmt;

use super::model::{
    AppConfig, GridConfig, Resolution, ScheduleSettings, SourceKind, CURRENT_CONFIG_VERSION,
    MAX_CANVAS_HEIGHT, MAX_CANVAS_WIDTH, MIN_CANVAS_HEIGHT, MIN_CANVAS_WIDTH,
};
use crate::layout::collision::find_overlaps;

const MAX_PROFILE_NAME_LENGTH: usize = 120;
const MAX_GRID_COLUMNS: u32 = 64;
const MAX_GRID_ROWS: u32 = 64;
const MAX_GRID_GAP: u32 = 512;
const MAX_GRID_MARGIN: u32 = 1_024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationError {
    pub issues: Vec<String>,
}

impl ValidationError {
    fn new(issues: Vec<String>) -> Self {
        Self { issues }
    }
}

impl fmt::Display for ValidationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.issues.is_empty() {
            return formatter.write_str("未知配置错误");
        }

        formatter.write_str(&self.issues.join("；"))
    }
}

impl std::error::Error for ValidationError {}

pub fn validate_config(config: &AppConfig) -> Result<(), ValidationError> {
    let mut issues = Vec::new();

    if config.version != CURRENT_CONFIG_VERSION {
        issues.push(format!(
            "版本必须为 {}，实际为 {}",
            CURRENT_CONFIG_VERSION, config.version
        ));
    }

    let profile_name = config.profile_name.trim();
    if profile_name.is_empty() {
        issues.push("方案名称不能为空".to_owned());
    } else if profile_name.chars().count() > MAX_PROFILE_NAME_LENGTH {
        issues.push(format!(
            "方案名称不能超过 {} 个字符",
            MAX_PROFILE_NAME_LENGTH
        ));
    }

    validate_resolution(&config.resolution, &mut issues);
    validate_style(&config.appearance.style, "全局样式", &mut issues);
    if config.appearance.dim > 100 {
        issues.push("背景压暗应在 0 到 100 之间".to_owned());
    }
    if matches!(&config.appearance.wallpaper, super::Wallpaper::File(path) if path.as_os_str().is_empty())
    {
        issues.push("请选择背景图片".to_owned());
    }
    validate_grid(&config.grid, &config.resolution)
        .err()
        .into_iter()
        .flat_map(|error| error.issues)
        .for_each(|issue| issues.push(issue));
    validate_areas(config, &mut issues);
    validate_schedule(&config.schedule, &mut issues);

    if issues.is_empty() {
        Ok(())
    } else {
        Err(ValidationError::new(issues))
    }
}

pub fn validate_grid(grid: &GridConfig, resolution: &Resolution) -> Result<(), ValidationError> {
    let mut issues = Vec::new();

    if !(1..=MAX_GRID_COLUMNS).contains(&grid.columns) {
        issues.push(format!("网格列数必须在 1 到 {} 之间", MAX_GRID_COLUMNS));
    }
    if !(1..=MAX_GRID_ROWS).contains(&grid.rows) {
        issues.push(format!("网格行数必须在 1 到 {} 之间", MAX_GRID_ROWS));
    }
    if grid.gap > MAX_GRID_GAP {
        issues.push(format!("网格间距不能超过 {}", MAX_GRID_GAP));
    }
    if grid.margin > MAX_GRID_MARGIN {
        issues.push(format!("外边距不能超过 {}", MAX_GRID_MARGIN));
    }

    let required_width = u64::from(grid.margin) * 2
        + u64::from(grid.gap) * u64::from(grid.columns.saturating_sub(1));
    let required_height =
        u64::from(grid.margin) * 2 + u64::from(grid.gap) * u64::from(grid.rows.saturating_sub(1));
    if required_width >= u64::from(resolution.width) {
        issues.push("网格横向边距和间距必须小于画布宽度".to_owned());
    }
    if required_height >= u64::from(resolution.height) {
        issues.push("网格纵向边距和间距必须小于画布高度".to_owned());
    }

    if issues.is_empty() {
        Ok(())
    } else {
        Err(ValidationError::new(issues))
    }
}

fn validate_resolution(resolution: &Resolution, issues: &mut Vec<String>) {
    if !(MIN_CANVAS_WIDTH..=MAX_CANVAS_WIDTH).contains(&resolution.width) {
        issues.push(format!(
            "画布宽度必须在 {} 到 {} 之间",
            MIN_CANVAS_WIDTH, MAX_CANVAS_WIDTH
        ));
    }
    if !(MIN_CANVAS_HEIGHT..=MAX_CANVAS_HEIGHT).contains(&resolution.height) {
        issues.push(format!(
            "画布高度必须在 {} 到 {} 之间",
            MIN_CANVAS_HEIGHT, MAX_CANVAS_HEIGHT
        ));
    }
}

pub(crate) fn validate_style(style: &super::CardStyle, name: &str, issues: &mut Vec<String>) {
    if !(60..=160).contains(&style.font_scale) {
        issues.push(format!("{name} 的字号比例应为 60% 至 160%"));
    }
    if style.opacity > 100 || !(1..=80).contains(&style.blur_px) {
        issues.push(format!(
            "{name} 的不透明度应为 0 至 100%，模糊半径应为 1 至 80 px"
        ));
    }
}

fn validate_areas(config: &AppConfig, issues: &mut Vec<String>) {
    if config.areas.iter().all(|area| !area.enabled) {
        issues.push("至少需要一个启用区域".to_owned());
    }

    let mut ids = std::collections::HashSet::new();
    for area in &config.areas {
        if area.id.trim().is_empty() {
            issues.push("区域 ID 不能为空".to_owned());
        } else if !ids.insert(area.id.as_str()) {
            issues.push(format!("区域 ID 重复，{}", area.id));
        }

        if area.title.trim().is_empty() {
            issues.push(format!("区域 {} 的标题不能为空", area.id));
        }
        if let Some(style) = &area.source.widget.style {
            validate_style(style, &area.title, issues);
        }
        if area
            .source
            .widget
            .font_px
            .is_some_and(|px| !(8..=1024).contains(&px))
        {
            issues.push(format!("{} 的字号应为 8 至 1024 px", area.title));
        }
        match (area.source.kind, area.source.widget.custom.as_deref()) {
            (SourceKind::Custom, Some(def)) => {
                if let Err(error) = def.validate() {
                    issues.push(format!("{} · {error}", area.title));
                }
            }
            (SourceKind::Custom, None) => issues.push(format!("{} 缺少自定义组件", area.title)),
            (_, Some(_)) => issues.push(format!("{} 的组件类型不匹配", area.title)),
            _ => {}
        }
        if area.source.kind == SourceKind::Weather
            && area
                .source
                .widget
                .location
                .as_ref()
                .is_some_and(|location| !location.is_valid())
        {
            issues.push(format!("{} 的城市名称或经纬度无效", area.title));
        }
        if area.source.kind == SourceKind::Countdown
            && area
                .source
                .widget
                .target_date
                .parse::<chrono::NaiveDate>()
                .is_err()
        {
            issues.push(format!("{} 的目标日期无效，请填写年-月-日", area.title));
        }
        if area.source.kind == SourceKind::Progress && area.source.widget.percent > 100 {
            issues.push(format!("{} 的进度不能超过 100%", area.title));
        }
        if matches!(
            area.source.kind,
            SourceKind::HttpJson | SourceKind::HttpText | SourceKind::HttpImage
        ) && area.source.url.trim().is_empty()
        {
            issues.push(format!("区域 {} 的数据源 URL 不能为空", area.id));
        }
        if area.rect.col_span == 0 || area.rect.row_span == 0 {
            issues.push(format!("区域 {} 的跨度必须大于 0", area.id));
            continue;
        }

        let right = u64::from(area.rect.col) + u64::from(area.rect.col_span);
        let bottom = u64::from(area.rect.row) + u64::from(area.rect.row_span);
        if right > u64::from(config.grid.columns) || bottom > u64::from(config.grid.rows) {
            issues.push(format!("区域 {} 不能超出网格边界", area.id));
        }
    }

    for (first, second) in find_overlaps(&config.areas) {
        issues.push(format!("区域 {} 与 {} 重叠", first, second));
    }
}

fn validate_schedule(schedule: &ScheduleSettings, issues: &mut Vec<String>) {
    let parts: Vec<&str> = schedule.time.split(':').collect();
    if parts.len() != 2
        || parts[0]
            .parse::<u8>()
            .ok()
            .filter(|hour| *hour < 24)
            .is_none()
        || parts[1]
            .parse::<u8>()
            .ok()
            .filter(|minute| *minute < 60)
            .is_none()
    {
        issues.push("计划时间必须使用 HH:MM 格式".to_owned());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_is_valid() {
        assert!(validate_config(&AppConfig::default()).is_ok());
    }

    #[test]
    fn invalid_grid_reports_multiple_issues() {
        let config = AppConfig {
            profile_name: String::new(),
            resolution: Resolution {
                width: 640,
                height: 480,
            },
            grid: GridConfig {
                columns: 0,
                rows: 0,
                gap: 600,
                margin: 1_100,
            },
            ..AppConfig::default()
        };

        let error = validate_config(&config).expect_err("invalid config should fail");
        assert!(error.issues.len() >= 6);
    }

    #[test]
    fn grid_must_fit_inside_canvas() {
        let error = validate_grid(
            &GridConfig {
                columns: 10,
                rows: 10,
                gap: 100,
                margin: 100,
            },
            &Resolution {
                width: 800,
                height: 600,
            },
        )
        .expect_err("grid should not fit");

        assert!(error.issues.iter().any(|issue| issue.contains("画布宽度")));
        assert!(error.issues.iter().any(|issue| issue.contains("画布高度")));
    }

    #[test]
    fn rejects_overlapping_or_out_of_bounds_areas() {
        let config = AppConfig {
            areas: vec![
                crate::config::AreaConfig::default(),
                crate::config::AreaConfig {
                    id: "area-2".to_owned(),
                    title: "第二个区域".to_owned(),
                    enabled: true,
                    rect: crate::config::AreaRect {
                        col: 5,
                        row: 2,
                        col_span: 8,
                        row_span: 2,
                    },
                    source: crate::config::SourceConfig::default(),
                },
            ],
            ..AppConfig::default()
        };

        let error = validate_config(&config).expect_err("invalid areas should fail");
        assert!(error.issues.iter().any(|issue| issue.contains("重叠")));
        assert!(error.issues.iter().any(|issue| issue.contains("网格边界")));
    }
}

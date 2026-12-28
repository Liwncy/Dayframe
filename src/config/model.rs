use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub const CURRENT_CONFIG_VERSION: u32 = 2;
pub const MIN_CANVAS_WIDTH: u32 = 800;
pub const MIN_CANVAS_HEIGHT: u32 = 600;
pub const MAX_CANVAS_WIDTH: u32 = 7_680;
pub const MAX_CANVAS_HEIGHT: u32 = 4_320;

/// Persisted settings for one wallpaper profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppConfig {
    pub version: u32,
    pub profile_name: String,
    pub resolution: Resolution,
    pub grid: GridConfig,
    #[serde(default = "default_areas")]
    pub areas: Vec<AreaConfig>,
    #[serde(default)]
    pub schedule: ScheduleSettings,
    #[serde(default)]
    pub appearance: Appearance,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            version: CURRENT_CONFIG_VERSION,
            profile_name: "默认方案".to_owned(),
            resolution: Resolution {
                width: 2_560,
                height: 1_440,
            },
            grid: GridConfig::default(),
            areas: default_areas(),
            schedule: ScheduleSettings::default(),
            appearance: Appearance::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Resolution {
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GridConfig {
    pub columns: u32,
    pub rows: u32,
    pub gap: u32,
    pub margin: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AreaConfig {
    pub id: String,
    pub title: String,
    pub enabled: bool,
    pub rect: AreaRect,
    #[serde(default)]
    pub source: SourceConfig,
}

impl Default for AreaConfig {
    fn default() -> Self {
        Self {
            id: "area-1".to_owned(),
            title: "示例区域".to_owned(),
            enabled: true,
            rect: AreaRect {
                col: 0,
                row: 0,
                col_span: 6,
                row_span: 3,
            },
            source: SourceConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AreaRect {
    pub col: u32,
    pub row: u32,
    pub col_span: u32,
    pub row_span: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SourceKind {
    #[default]
    Empty,
    FixedText,
    Date,
    Calendar,
    Checklist,
    Progress,
    Countdown,
    Weather,
    Lunar,
    Holiday,
    DailyQuote,
    Custom,
    HttpJson,
    HttpText,
    HttpImage,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceConfig {
    #[serde(default)]
    pub kind: SourceKind,
    #[serde(default)]
    pub widget: WidgetSettings,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub query: BTreeMap<String, String>,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    #[serde(default = "default_timeout_ms")]
    pub timeout_ms: u64,
    #[serde(default = "default_retry_count")]
    pub retry: u32,
    #[serde(default = "default_cache_enabled")]
    pub cache: bool,
    #[serde(default = "default_cache_ttl_minutes")]
    pub cache_ttl_minutes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduleSettings {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_schedule_time")]
    pub time: String,
    #[serde(default)]
    pub on_unlock: bool,
}

impl Default for ScheduleSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            time: default_schedule_time(),
            on_unlock: true,
        }
    }
}

impl Default for SourceConfig {
    fn default() -> Self {
        Self {
            kind: SourceKind::Empty,
            widget: WidgetSettings::default(),
            url: String::new(),
            query: BTreeMap::new(),
            headers: BTreeMap::new(),
            timeout_ms: default_timeout_ms(),
            retry: default_retry_count(),
            cache: default_cache_enabled(),
            cache_ttl_minutes: default_cache_ttl_minutes(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Wallpaper {
    #[default]
    Solid,
    Lake,
    Forest,
    Dunes,
    Paper,
    Mint,
    Indigo,
    Dawn,
    File(std::path::PathBuf),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Appearance {
    pub wallpaper: Wallpaper,
    pub dim: u8,
    // Preserve the flat opacity/accent keys of existing profiles.
    #[serde(flatten)]
    pub style: CardStyle,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CardStyle {
    pub font: Option<std::path::PathBuf>,
    pub font_scale: u16,
    pub text_color: [u8; 3],
    pub panel_color: [u8; 3],
    pub opacity: u8,
    pub accent: [u8; 3],
    pub glass: bool,
    pub blur_px: u8,
}

impl Default for CardStyle {
    fn default() -> Self {
        Self {
            font: None,
            font_scale: 100,
            text_color: [255, 255, 255],
            panel_color: [12, 16, 36],
            opacity: 62,
            accent: [172, 196, 255],
            glass: false,
            blur_px: 24,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WidgetSettings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom: Option<Box<super::custom::Definition>>,
    pub panel: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style: Option<Box<CardStyle>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_px: Option<u16>,
    pub text: String,
    pub target_date: String,
    pub year_progress: bool,
    pub percent: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<WeatherLocation>,
    pub quote_offset: u32,
    pub show_zodiac: bool,
    pub show_holidays: bool,
}

impl Default for WidgetSettings {
    fn default() -> Self {
        Self {
            custom: None,
            panel: true,
            style: None,
            font_px: None,
            text: String::new(),
            target_date: String::new(),
            year_progress: false,
            percent: 65,
            location: None,
            quote_offset: 0,
            show_zodiac: true,
            show_holidays: false,
        }
    }
}

/// City centre in ten-thousandths of a degree. The weather response is
/// transient and never becomes part of the profile or undo history.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct WeatherLocation {
    pub name: String,
    pub latitude_e4: i32,
    pub longitude_e4: i32,
}

impl Default for WeatherLocation {
    fn default() -> Self {
        Self {
            name: "北京".into(),
            latitude_e4: 399075,
            longitude_e4: 1163972,
        }
    }
}

impl WeatherLocation {
    pub fn is_valid(&self) -> bool {
        !self.name.trim().is_empty()
            && self.name.chars().count() <= 100
            && (-900000..=900000).contains(&self.latitude_e4)
            && (-1800000..=1800000).contains(&self.longitude_e4)
    }
}

fn default_areas() -> Vec<AreaConfig> {
    vec![AreaConfig::default()]
}

fn default_timeout_ms() -> u64 {
    20_000
}

fn default_retry_count() -> u32 {
    3
}

fn default_cache_enabled() -> bool {
    true
}

fn default_cache_ttl_minutes() -> u64 {
    60
}

fn default_schedule_time() -> String {
    "06:00".to_owned()
}

impl Default for GridConfig {
    fn default() -> Self {
        Self {
            columns: 12,
            rows: 8,
            gap: 20,
            margin: 40,
        }
    }
}

pub mod api;
pub mod custom;
pub mod load;
pub mod migrate;
pub mod model;
pub mod save;
pub mod validate;

use std::io;
use std::path::PathBuf;

use thiserror::Error;

pub use load::{
    default_profile_path, import_json, load_from_path, load_or_default, parse_json, profile_path,
};
pub use model::{
    AppConfig, Appearance, AreaConfig, AreaRect, CardStyle, GridConfig, Resolution,
    ScheduleSettings, SourceConfig, SourceKind, Wallpaper, WeatherLocation, WidgetSettings,
    CURRENT_CONFIG_VERSION,
};
pub use save::{export_json, save_to_path};
pub use validate::{validate_config, validate_grid, ValidationError};

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("无法读取配置文件 {path}: {source}")]
    Read {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("配置 JSON 无效: {0}")]
    Json(#[from] serde_json::Error),

    #[error("配置根节点必须是 JSON 对象")]
    InvalidRoot,

    #[error("配置版本字段无效")]
    InvalidVersion,

    #[error("配置版本 {0} 高于当前版本")]
    UnsupportedVersion(u32),

    #[error("配置校验失败: {0}")]
    Validation(#[from] ValidationError),

    #[error("当前配置没有关联文件路径")]
    NoProfilePath,

    #[error("无法创建配置目录 {path}: {source}")]
    CreateDirectory {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("无法写入临时配置文件 {path}: {source}")]
    WriteTemporary {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("无法替换配置文件 {path}: {source}")]
    AtomicReplace {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}

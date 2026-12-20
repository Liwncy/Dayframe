pub mod monitors;
pub mod scheduler;
pub mod wallpaper;

pub use monitors::{combined_bounds, detect_monitors, MonitorInfo};
pub use scheduler::{ScheduleConfig, TaskScheduler, TaskStatus};
pub use wallpaper::{WallpaperManager, WallpaperMode};

use std::io;
use std::path::PathBuf;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum WindowsIntegrationError {
    #[error("当前平台不支持 Windows 集成功能")]
    UnsupportedPlatform,

    #[error("Windows API 调用失败 {operation}，错误码 {code}")]
    Api { operation: String, code: u32 },

    #[error("外部命令失败 {program}，退出码 {code:?}，错误信息 {stderr}")]
    Command {
        program: String,
        code: Option<i32>,
        stderr: String,
    },

    #[error("Windows 集成文件操作失败 {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("计划时间无效，应使用 HH:MM 格式")]
    InvalidScheduleTime,

    #[error("计划任务名称无效")]
    InvalidTaskName,
}

pub(crate) fn explain_access_denied(message: String) -> String {
    let lower = message.to_ascii_lowercase();
    if lower.contains("access is denied") || message.contains("拒绝访问") {
        format!("{message}。当前进程权限不足，请从正常桌面进程启动 Dayframe 后再试")
    } else {
        message
    }
}

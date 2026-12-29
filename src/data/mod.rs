pub mod api;
pub mod cache;
pub mod client;
pub mod daily;
pub mod fields;
pub mod image;
pub mod json_path;
pub mod probe;
pub mod weather;

pub use cache::{default_cache_dir, CacheKey, CacheStore};
pub use client::{
    download_image, expand_date_variable, CacheOptions, FetchRequest, FetchResult, HttpClient,
    MAX_JSON_BYTES,
};
pub use image::{inspect_image, ImageInfo, MAX_IMAGE_BYTES};
pub use json_path::{format_value, get_path, parse_path, PathSegment};
pub use probe::{probe, ProbeResult, ResponseKind};

use std::io;
use std::path::PathBuf;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum DataError {
    #[error("不支持的 URL 协议 {0}，只允许 HTTP 和 HTTPS")]
    UnsupportedScheme(String),

    #[error("URL 无效: {0}")]
    InvalidUrl(String),

    #[error("HTTP 请求失败: {0}")]
    Request(#[from] reqwest::Error),

    #[error("HTTP 请求返回状态码 {0}")]
    HttpStatus(u16),

    #[error("响应超过大小限制，限制为 {limit} 字节")]
    ResponseTooLarge { limit: usize },

    #[error("无效的请求头 {name}: {reason}")]
    InvalidHeader { name: String, reason: String },

    #[error("JSON 解析失败: {0}")]
    Json(#[from] serde_json::Error),

    #[error("图片解码失败: {0}")]
    Image(#[from] ::image::ImageError),

    #[error("图片格式探测失败: {0}")]
    ImageFormat(#[from] io::Error),

    #[error("数据文件操作失败 {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("缓存元数据无效: {0}")]
    InvalidCacheMetadata(String),

    #[error("JSON 路径无效: {0}")]
    InvalidJsonPath(String),

    #[error("后台运行时创建失败: {0}")]
    Runtime(String),
}

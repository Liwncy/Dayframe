//! Validated widget data. Rendering only receives immutable JSON, never a client.
use super::{CacheOptions, DataError, FetchRequest, HttpClient};
use crate::config::{api::Binding, AppConfig};
use chrono::{DateTime, Local};
mod response;
pub(crate) use response::image_path;
#[cfg(test)]
mod tests;
use futures_util::{stream, StreamExt};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshots {
    pub primary: BTreeMap<String, Arc<Value>>,
    pub linked: BTreeMap<String, Arc<Value>>,
}
pub const REPO_EXAMPLE: &str = "https://api.github.com/repos/Liwncy/Dayframe";
pub const MAX_BYTES: usize = 512 * 1024;
pub const PARALLEL: usize = 4;

#[derive(Clone, Debug)]
pub struct Report {
    pub data: Option<Arc<Value>>,
    pub updated: Option<DateTime<Local>>,
    pub error: Option<String>,
    pub status: Option<u16>,
    pub elapsed_ms: u128,
    pub attempts: u32,
    pub disk_warning: bool,
}

impl Report {
    pub fn failed(msg: impl Into<String>) -> Self {
        Self {
            data: None,
            updated: None,
            error: Some(msg.into()),
            status: None,
            elapsed_ms: 0,
            attempts: 0,
            disk_warning: false,
        }
    }

    pub fn summary(&self) -> String {
        let time = self
            .updated
            .map(|t| t.format("%m-%d %H:%M:%S").to_string())
            .unwrap_or_default();
        match (&self.error, &self.data) {
            (None, _) => format!(
                "实时 · {time}{}",
                if self.disk_warning {
                    " · 缓存写入失败"
                } else {
                    ""
                }
            ),
            (Some(_), Some(_)) => format!("使用缓存 · {time}"),
            (Some(_), None) => "接口不可用 · 无可用数据".into(),
        }
    }
}

fn widgets(cfg: &AppConfig) -> impl Iterator<Item = (&str, &crate::config::custom::Definition)> {
    cfg.areas
        .iter()
        .filter(|a| a.enabled)
        .filter_map(|a| Some((a.id.as_str(), a.source.widget.custom.as_deref()?)))
}

pub fn bindings(cfg: &AppConfig) -> impl Iterator<Item = (&str, &Binding)> {
    widgets(cfg).flat_map(|(id, def)| def.connections().map(move |b| (id, b)))
}

pub fn linked_source<'a>(cfg: &'a AppConfig, id: &str) -> Option<&'a Binding> {
    widgets(cfg).find(|(key, _)| *key == id)?.1.api.as_ref()
}

pub fn snapshots<'a>(
    cfg: &AppConfig,
    mut lookup: impl FnMut(&Binding) -> Option<&'a Report>,
) -> Snapshots {
    let mut out = Snapshots::default();
    for (id, def) in widgets(cfg) {
        for (binding, values) in [
            (&def.api, &mut out.primary),
            (&def.linked_api, &mut out.linked),
        ] {
            if let Some(data) = binding
                .as_ref()
                .and_then(&mut lookup)
                .and_then(|r| r.data.as_ref())
            {
                values.insert(id.to_owned(), data.clone());
            }
        }
    }
    out
}

fn cache_root() -> PathBuf {
    crate::paths::app_data_dir()
        .join("cache")
        .join("custom-api")
}

fn filename(root: &Path, binding: &Binding, url: &str) -> PathBuf {
    // Structured keys keep separators in user parameters unambiguous.
    let key = if binding.plain_text || binding.image.is_some() {
        serde_json::to_vec(&(
            url,
            &binding.query,
            &binding.headers,
            binding.plain_text,
            &binding.image,
        ))
    } else {
        serde_json::to_vec(&(url, &binding.query, &binding.headers))
    }
    .expect("string maps");
    let hash = Sha256::digest(key);
    root.join(format!("{hash:x}.json"))
}

fn decode(bytes: &[u8]) -> Result<Value, String> {
    if bytes.len() > MAX_BYTES {
        return Err("JSON 响应超过 512 KB".into());
    }
    let value: Value = serde_json::from_slice(bytes)
        .map_err(|e| format!("响应不是有效 JSON，第 {} 行第 {} 列", e.line(), e.column()))?;
    if !value.is_object() && !value.is_array() {
        return Err("响应根节点必须是 JSON 对象或数组".into());
    }
    Ok(value)
}

fn failure(error: DataError) -> String {
    match error {
        DataError::HttpStatus(code @ 300..=399) => {
            format!("HTTP {code} · 请填写重定向后的最终地址")
        }
        DataError::HttpStatus(401) => "HTTP 401 · 请检查身份验证信息".into(),
        DataError::HttpStatus(403) => "HTTP 403 · 请检查访问权限或接口请求额度".into(),
        DataError::HttpStatus(429) => "HTTP 429 · 请求过于频繁，请稍后重试或延长刷新间隔".into(),
        DataError::HttpStatus(code) => format!("HTTP {code}"),
        DataError::ResponseTooLarge { .. } => "响应超过 512 KB".into(),
        DataError::Request(e) if e.is_timeout() => "请求超时".into(),
        DataError::Request(e) if e.is_connect() => "无法连接接口".into(),
        _ => "请求失败，请检查网络和接口配置".into(),
    }
}

fn read_copy(path: &Path) -> Option<(Arc<Value>, DateTime<Local>)> {
    let file = std::fs::File::open(path).ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.len() > MAX_BYTES as u64 {
        return None;
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    std::io::Read::read_to_end(&mut &file, &mut bytes).ok()?;
    Some((Arc::new(decode(&bytes).ok()?), meta.modified().ok()?.into()))
}

async fn request(client: &HttpClient, root: &Path, binding: &Binding) -> Report {
    if let Err(msg) = binding.validate() {
        return Report::failed(msg);
    }
    let day = Local::now().date_naive();
    let url = response::expand(&binding.url, day);
    // Keep a single last-good copy for a daily feed, including its image.
    let path = filename(
        root,
        binding,
        if binding.refresh_daily || binding.image.is_some() {
            &binding.url
        } else {
            &url
        },
    );
    let req = FetchRequest {
        url,
        query: binding
            .query
            .iter()
            .map(|(k, v)| (k.clone(), response::expand(v, day)))
            .collect(),
        headers: binding.headers.clone(),
        timeout: Duration::from_millis(binding.timeout_ms),
        retries: binding.retries,
        // Never cache a 200 HTML error page. Only commit validated JSON below.
        cache: CacheOptions {
            enabled: false,
            ttl: Duration::ZERO,
        },
        max_response_bytes: MAX_BYTES,
    };
    let started = std::time::Instant::now();
    let mut report = match client.fetch(req).await {
        Ok(r) => match response::read(client, binding, &path, &r.body).await {
            Ok(data) => {
                let disk_warning = binding.cache && {
                    let bytes = serde_json::to_vec(&data).expect("JSON value");
                    bytes.len() > MAX_BYTES
                        || crate::config::save::write_atomic(&path, &bytes).is_err()
                };
                Report {
                    data: Some(Arc::new(data)),
                    updated: Some(Local::now()),
                    status: Some(r.status),
                    elapsed_ms: 0,
                    error: None,
                    attempts: r.attempts,
                    disk_warning,
                }
            }
            Err(msg) => Report {
                status: Some(r.status),
                attempts: r.attempts,
                ..Report::failed(msg)
            },
        },
        Err(e) => Report::failed(failure(e)),
    };
    report.elapsed_ms = started.elapsed().as_millis();
    if binding.cache && report.error.is_some() {
        if let Some((data, when)) = read_copy(&path) {
            report.data = Some(data);
            report.updated = Some(when);
        }
    }

    report
}

fn run(root: &Path, bindings: BTreeSet<Binding>) -> BTreeMap<Binding, Report> {
    if bindings.is_empty() {
        return BTreeMap::new();
    }
    let (Ok(rt), Ok(client)) = (
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build(),
        HttpClient::for_widget(root),
    ) else {
        return bindings
            .into_iter()
            .map(|b| (b, Report::failed("无法初始化网络服务")))
            .collect();
    };
    rt.block_on(async {
        stream::iter(bindings)
            .map(|b| async {
                let report = request(&client, root, &b).await;
                (b, report)
            })
            .buffer_unordered(PARALLEL)
            .collect()
            .await
    })
}

pub fn load(binding: &Binding) -> Report {
    run(&cache_root(), BTreeSet::from([binding.clone()]))
        .remove(binding)
        .expect("one binding")
}

/// Used by the CLI and Windows scheduled tasks. A failed source is isolated.
pub fn scheduled(cfg: &AppConfig) -> Snapshots {
    let sources = bindings(cfg).map(|(_, b)| b.clone()).collect();
    let results = run(&cache_root(), sources);
    for report in results.values().filter(|r| r.error.is_some()) {
        tracing::warn!(cached = report.data.is_some(), "custom API refresh failed");
    }
    snapshots(cfg, |b| results.get(b))
}

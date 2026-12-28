//! A local GET binding. Neither request settings nor replies belong in shared templates.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(default)]
pub struct Binding {
    pub url: String,
    pub query: BTreeMap<String, String>,
    pub headers: BTreeMap<String, String>,
    pub timeout_ms: u64,
    pub retries: u32,
    /// Zero disables periodic editor refreshes, not explicit tests or scheduled generation.
    pub refresh_minutes: u32,
    pub cache: bool,
}

impl Default for Binding {
    fn default() -> Self {
        Self {
            url: String::new(),
            query: BTreeMap::new(),
            headers: BTreeMap::new(),
            timeout_ms: 8000,
            retries: 1,
            refresh_minutes: 15,
            cache: true,
        }
    }
}

impl Binding {
    pub fn validate(&self) -> Result<(), String> {
        use reqwest::header::{HeaderName, HeaderValue};
        let url = reqwest::Url::parse(&self.url).map_err(|_| "请填写完整的 HTTP 或 HTTPS 地址")?;
        if !matches!(url.scheme(), "http" | "https")
            || url.host().is_none()
            || self.url.len() > 4096
            || self.url.trim() != self.url
            || url.fragment().is_some()
        {
            return Err("请使用不带 # 片段的 HTTP 或 HTTPS 地址".into());
        }
        if !url.username().is_empty() || url.password().is_some() {
            return Err("请勿将用户名或密码写入地址，请改用请求头".into());
        }
        if !(100..=30000).contains(&self.timeout_ms)
            || self.retries > 3
            || self.refresh_minutes > 1440
        {
            return Err("超时应为 100 至 30000 ms，重试最多 3 次，刷新间隔上限 1440 分钟".into());
        }
        for entries in [&self.headers, &self.query] {
            if entries.len() > 32
                || entries.iter().any(|(k, v)| {
                    k.trim().is_empty()
                        || k.len() > 256
                        || v.len() > 4096
                        || k.contains(['\r', '\n', '='])
                        || v.contains(['\r', '\n'])
                })
            {
                return Err("参数或请求头无效，每组最多 32 项".into());
            }
        }
        let mut seen = HashSet::new();
        for (key, val) in &self.headers {
            let name = HeaderName::from_bytes(key.as_bytes()).map_err(|_| "请求头名称无效")?;
            if matches!(
                name.as_str(),
                "host" | "content-length" | "transfer-encoding" | "connection"
            ) || !seen.insert(name)
            {
                return Err("请求头重复或包含由 HTTP 客户端管理的字段".into());
            }
            HeaderValue::from_str(val).map_err(|_| "请求头内容无效")?;
        }
        Ok(())
    }
}

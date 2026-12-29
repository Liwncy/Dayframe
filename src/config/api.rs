//! GET bindings. Template sharing validates public bindings separately and excludes replies.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

/// Presentation for a query value. The current value lives only in Binding::query.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Parameter {
    pub label: String,
    /// Empty for free text, otherwise one display label or label=value per line.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub choices: String,
}

impl Parameter {
    pub fn options(&self) -> impl Iterator<Item = (&str, &str)> {
        self.choices
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(|line| match line.split_once('=') {
                Some((label, value)) => (label.trim(), value.trim()),
                None => (line, line),
            })
    }

    pub fn valid_text(value: &str) -> bool {
        !value.is_empty()
            && value.trim() == value
            && value.chars().count() <= 128
            && !value.chars().any(char::is_control)
    }

    pub fn validate(&self, current: &str) -> Result<(), String> {
        if !Self::valid_text(&self.label) || self.label.chars().count() > 40 {
            return Err("组件参数名称应为 1 至 40 个字符".into());
        }
        if self.choices.len() > 8192 {
            return Err(format!("「{}」选项文本过长", self.label));
        }
        let mut names = HashSet::new();
        let mut values = HashSet::new();
        for (label, value) in self.options() {
            if !Self::valid_text(label)
                || !Self::valid_text(value)
                || !names.insert(label)
                || !values.insert(value)
                || names.len() > 64
            {
                return Err(format!(
                    "「{}」最多 64 个选项，名称和值须非空且不重复，每项最多 128 字",
                    self.label
                ));
            }
        }
        if !Self::valid_text(current) {
            return Err(format!("请填写「{}」，限 1 至 128 个字符", self.label));
        }
        if !values.is_empty() && !values.contains(current) {
            return Err(format!(
                "「{}」当前值不在选项中，请核对查询参数",
                self.label
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct RemoteImage {
    pub path: String,
    pub origin: String,
}

impl RemoteImage {
    pub fn allowed_url(&self, raw: &str) -> Result<String, String> {
        let origin = reqwest::Url::parse(&self.origin)
            .map_err(|_| "请指定图片来源，例如 https://cdn.example.com")?;
        let url = reqwest::Url::parse(raw).map_err(|_| "无效的图片 URL")?;
        if origin.scheme() != "https"
            || origin.path() != "/"
            || origin.query().is_some()
            || origin.fragment().is_some()
            || !origin.username().is_empty()
            || origin.password().is_some()
            || url.origin() != origin.origin()
            || !url.username().is_empty()
            || url.password().is_some()
            || url.fragment().is_some()
            || raw.len() > 4096
        {
            return Err("图片须来自指定的 HTTPS 来源，不能携带身份信息或片段".into());
        }
        Ok(url.into())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(default)]
pub struct Binding {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<RemoteImage>,
    pub plain_text: bool,
    pub refresh_daily: bool,
    pub url: String,
    pub query: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub parameters: BTreeMap<String, Parameter>,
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
            image: None,
            plain_text: false,
            refresh_daily: false,
            url: String::new(),
            query: BTreeMap::new(),
            parameters: BTreeMap::new(),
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
        if let Some(image) = &self.image {
            if self.plain_text || !self.cache {
                return Err("联网图片需要 JSON 响应和本地缓存".into());
            }
            if image.path.trim().is_empty()
                || image.path.len() > 512
                || crate::data::parse_path(&image.path).is_err()
            {
                return Err("请选择返回图片网址的 JSON 字段".into());
            }
            image.allowed_url(&image.origin)?;
        }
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
        let mut labels = HashSet::new();
        for (key, parameter) in &self.parameters {
            let value = self.query.get(key).ok_or("组件参数缺少对应的查询参数")?;
            parameter.validate(value)?;
            if !labels.insert(&parameter.label) {
                return Err("组件参数名称不能重复".into());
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labeled_values_must_belong_to_an_existing_query_key_and_round_trip() {
        let mut b = Binding {
            url: "https://example.org/read".into(),
            query: [("lang".into(), "zh".into())].into(),
            ..Default::default()
        };
        assert!(serde_json::to_value(&b)
            .unwrap()
            .get("parameters")
            .is_none());
        b.parameters.insert(
            "lang".into(),
            Parameter {
                label: "语言".into(),
                choices: "中文=zh\n英文=en\n默认".into(),
            },
        );
        b.validate().unwrap();
        assert_eq!(
            b.parameters["lang"].options().last(),
            Some(("默认", "默认"))
        );
        let restored: Binding = serde_json::from_value(serde_json::to_value(&b).unwrap()).unwrap();
        assert_eq!(restored, b);
        b.query.insert("lang".into(), "invalid".into());
        assert!(b.validate().is_err());
        b.query.clear();
        assert!(b.validate().is_err());
    }

    #[test]
    fn malformed_or_ambiguous_controls_are_rejected() {
        let mut p = Parameter {
            label: "地区".into(),
            ..Default::default()
        };
        p.validate("上海").unwrap();
        for text in ["", " ", "a\nb", &"x".repeat(129)] {
            assert!(p.validate(text).is_err());
        }
        for choices in ["=x", "x=", "地区=x\n地区=y", "东=x\n西=x"] {
            p.choices = choices.into();
            assert!(p.validate("x").is_err());
        }
    }
}

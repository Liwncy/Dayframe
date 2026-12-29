//! Self-contained, declarative widget snapshots. No requests or scripts.
use crate::data::json_path::parse_path;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::HashSet, path::PathBuf};

pub const MAX_ELEMENTS: usize = 32;
pub const MAX_SAMPLE: usize = 32768;
pub const MIN_EDGE: u32 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Text,
    Progress,
    List,
    Image,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Text => "文字",
            Self::Progress => "进度条",
            Self::List => "列表",
            Self::Image => "图片",
        }
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bounds {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

impl Bounds {
    pub fn constrain(&mut self, width: u32, height: u32) {
        self.w = self.w.clamp(MIN_EDGE, width);
        self.h = self.h.clamp(MIN_EDGE, height);
        self.x = self.x.min(width - self.w);
        self.y = self.y.min(height - self.h);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Element {
    pub id: u32,
    pub kind: Kind,
    pub rect: Bounds,
    pub size: u32,
    pub color: Option<[u8; 3]>,
    pub text: String,
    pub path: String,
    pub fallback: String,
    pub prefix: String,
    pub suffix: String,
    pub group_digits: bool,
    pub maximum: u32,
    pub image: Option<PathBuf>,
}

impl Element {
    pub fn new(id: u32, kind: Kind) -> Self {
        let (text, w, h) = match kind {
            Kind::Text => ("新的文字", 280, 64),
            Kind::Progress => ("65", 400, 24),
            Kind::List => ("第一项\n第二项\n第三项", 320, 150),
            Kind::Image => ("", 144, 144),
        };
        Self {
            id,
            kind,
            rect: Bounds { x: 40, y: 40, w, h },
            size: 36,
            color: None,
            text: text.into(),
            path: String::new(),
            fallback: "—".into(),
            prefix: String::new(),
            suffix: String::new(),
            group_digits: false,
            maximum: 100,
            image: None,
        }
    }

    fn bound<'a>(&self, data: &'a Value) -> Option<std::borrow::Cow<'a, Value>> {
        crate::data::fields::resolve(data, &self.path)
    }

    pub fn progress(&self, data: &Value) -> Option<f32> {
        if self.maximum == 0 {
            return None;
        }
        let parse = |s: &str| {
            let s = s.trim();
            let (s, scale) = match s.strip_suffix(['%', '％']) {
                Some(percent) => (percent.trim_end(), 100.0),
                None => (s, f64::from(self.maximum)),
            };
            Some(s.parse::<f64>().ok()? / scale)
        };
        let ratio = if self.path.is_empty() {
            parse(&self.text)?
        } else {
            let v = self.bound(data)?;
            if let Some(s) = v.as_str() {
                parse(s)?
            } else {
                v.as_f64()? / f64::from(self.maximum)
            }
        };
        ratio.is_finite().then(|| ratio.clamp(0., 1.) as f32)
    }

    fn format(&self, value: &str) -> String {
        let body = if self.group_digits && value.parse::<i128>().is_ok() {
            let digits = value.trim_start_matches(['-', '+']);
            let mut result = String::from(&value[..value.len() - digits.len()]);
            for (i, c) in digits.chars().enumerate() {
                if i != 0 && (digits.len() - i).is_multiple_of(3) {
                    result.push(',');
                }
                result.push(c);
            }
            result
        } else {
            value.to_owned()
        };
        format!("{}{}{}", self.prefix, body, self.suffix)
    }

    pub fn lines(&self, data: &Value) -> Vec<String> {
        let mut lines = Vec::new();
        let limit = if self.kind == Kind::List { 12 } else { 1 };
        if self.path.is_empty() {
            lines.extend(self.text.lines().take(limit).map(|line| self.format(line)));
        } else if let Some(value) = self.bound(data) {
            let value = value.as_ref();
            let values = match value {
                Value::Array(items) if self.kind == Kind::List => items.as_slice(),
                _ => std::slice::from_ref(value),
            };
            for item in values.iter().take(limit) {
                let value = match item {
                    Value::String(v) if !v.is_empty() => {
                        v.lines().next().unwrap_or_default().to_owned()
                    }
                    Value::Bool(_) | Value::Number(_) => item.to_string(),
                    _ => self.fallback.clone(),
                };
                lines.push(self.format(&value));
            }
        }
        if lines.is_empty() && !self.path.is_empty() {
            lines.push(self.format(&self.fallback));
        }
        lines
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Merge {
    pub paths: String,
    pub field: String,
    pub sort: String,
    pub descending: bool,
    pub distinct: bool,
    pub limit: usize,
}

impl Default for Merge {
    fn default() -> Self {
        Self {
            paths: String::new(),
            field: String::new(),
            sort: String::new(),
            descending: true,
            distinct: true,
            limit: 7,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Definition {
    pub version: u32,
    pub id: String,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub elements: Vec<Element>,
    pub sample: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub merge: Option<Merge>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub linked_area: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api: Option<super::api::Binding>,
    /// Portable copy of the response source when sharing a card without its linked layer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linked_api: Option<super::api::Binding>,
}

impl Definition {
    pub fn connections(&self) -> impl Iterator<Item = &super::api::Binding> {
        self.api.iter().chain(&self.linked_api)
    }

    pub fn offline(&mut self) {
        self.api = None;
        self.linked_api = None;
    }

    pub fn blank() -> Self {
        Self {
            version: 1,
            id: "draft".into(),
            name: "新组件".into(),
            width: 640,
            height: 320,
            elements: vec![],
            sample: serde_json::json!({}),
            merge: None,
            linked_area: String::new(),
            api: None,
            linked_api: None,
        }
    }

    pub fn example() -> Self {
        let mut card = Self {
            name: "仓库统计".into(),
            sample: serde_json::json!({"name":"Dayframe","stargazers_count":1286,"forks_count":326}),
            ..Self::blank()
        };
        for (i, (path, suffix, x, y, w, h, size)) in [
            ("name", "", 48, 32, 544, 76, 64),
            ("stargazers_count", " Stars", 48, 126, 286, 65, 46),
            ("forks_count", " Forks", 344, 126, 248, 65, 42),
            ("stargazers_count", "", 48, 238, 544, 26, 24),
        ]
        .into_iter()
        .enumerate()
        {
            let kind = if i == 3 { Kind::Progress } else { Kind::Text };
            let mut item = Element::new(i as u32 + 1, kind);
            item.rect = Bounds { x, y, w, h };
            item.size = size;
            item.path = path.into();
            item.suffix = suffix.into();
            item.maximum = 2000;
            item.group_digits = i > 0;
            if i == 0 {
                item.fallback = "未命名仓库".into();
            }
            card.elements.push(item);
        }
        card
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.version != 1 {
            return Err(format!("不支持组件版本 {}", self.version));
        }
        if self.id.is_empty()
            || self.id.len() > 64
            || !self
                .id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-')
        {
            return Err("组件 ID 无效".into());
        }
        if self.name.trim().is_empty()
            || self.name.chars().count() > 40
            || self.name.chars().any(char::is_control)
        {
            return Err("请填写 1 至 40 字的组件名称".into());
        }
        if !(128..=2048).contains(&self.width) || !(128..=2048).contains(&self.height) {
            return Err("设计宽高应在 128 至 2048 之间".into());
        }
        if self.elements.is_empty() || self.elements.len() > MAX_ELEMENTS {
            return Err(format!("请保留 1 至 {MAX_ELEMENTS} 个元素"));
        }
        for api in self.connections() {
            api.validate()?;
        }
        if self.linked_api.is_some() && !self.linked_area.is_empty() {
            return Err("请只选择一个关联数据来源".into());
        }
        if self.linked_area.len() > 256 {
            return Err("关联区域 ID 过长".into());
        }
        if let Some(m) = &self.merge {
            if !(1..=12).contains(&m.limit)
                || m.paths.len() > 2048
                || m.paths.lines().count() > 32
                || m.paths
                    .lines()
                    .map(str::trim)
                    .chain([m.sort.as_str(), m.field.as_str()])
                    .any(|p| p.len() > 512 || parse_path(p).is_err())
            {
                return Err("列表最多合并 32 个字段，显示 1 至 12 条，请检查字段路径".into());
            }
        }
        if !self.sample.is_array() && !self.sample.is_object() {
            return Err("示例数据应为 JSON 对象或数组".into());
        }
        if self.sample.to_string().len() > MAX_SAMPLE {
            return Err("示例数据不能超过 32 KB".into());
        }
        let mut ids = HashSet::new();
        for item in &self.elements {
            if item.id == 0 || !ids.insert(item.id) {
                return Err("元素 ID 重复或无效".into());
            }
            let mut rect = item.rect;
            rect.constrain(self.width, self.height);
            if rect != item.rect {
                return Err(format!("元素 {} 超出画布或小于 8 px", item.id));
            }
            if item.maximum == 0 || !(8..=512).contains(&item.size) {
                return Err("目标值必须大于 0，字号范围 8 至 512".into());
            }
            if item.text.len() > 4096
                || [&item.path, &item.prefix, &item.suffix, &item.fallback]
                    .iter()
                    .any(|s| s.len() > 512)
            {
                return Err("文本或绑定字段过长".into());
            }
            if !crate::data::fields::valid(&item.path) {
                return Err(format!("元素 {} 的字段路径无效", item.id));
            }
            if item.kind == Kind::Image {
                if item
                    .image
                    .as_ref()
                    .and_then(|path| path.extension()?.to_str())
                    .is_none_or(|ext| {
                        !matches!(
                            ext.to_ascii_lowercase().as_str(),
                            "jpg" | "jpeg" | "png" | "webp" | "gif"
                        )
                    })
                {
                    return Err("请为图片元素选择本地 PNG、JPEG、WebP 或 GIF 文件".into());
                }
            } else if item.image.is_some() {
                return Err("仅图片元素可以引用文件".into());
            }
            if item.kind == Kind::Progress
                && item.path.is_empty()
                && item.progress(&self.sample).is_none()
            {
                return Err("进度值必须是有效数字".into());
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn bindings_and_missing_values() {
        let d = Definition::example();
        d.validate().unwrap();
        let counter = &d.elements[1];
        assert_eq!(counter.lines(&d.sample), ["1,286 Stars"]);
        assert_eq!(counter.lines(&json!({"stargazers_count":0})), ["0 Stars"]);
        assert_eq!(
            counter.lines(&json!({"stargazers_count":false})),
            ["false Stars"]
        );
        let bar = &d.elements[3];
        assert_eq!(bar.progress(&d.sample), Some(0.643));
        for missing in [
            json!({}),
            json!({"stargazers_count":null}),
            json!({"stargazers_count":{}}),
        ] {
            assert_eq!(counter.lines(&missing), ["— Stars"]);
            assert_eq!(bar.progress(&missing), None);
        }
        assert_eq!(bar.progress(&json!({"stargazers_count":9999})), Some(1.));
        assert_eq!(bar.progress(&json!({"stargazers_count":-1})), Some(0.));
        let mut list = Element::new(1, Kind::List);
        list.path = "items.0.tags".into();
        assert_eq!(
            list.lines(&json!({"items":[{"tags":["One","Two"]}]})),
            ["One", "Two"]
        );
    }

    #[test]
    fn invalid_definitions_are_rejected() {
        for invalid in [
            |d: &mut Definition| d.version = 2,
            |d: &mut Definition| d.width = 0,
            |d: &mut Definition| d.elements[0].rect.x = u32::MAX,
            |d: &mut Definition| d.elements[0].id = 2,
            |d: &mut Definition| d.elements[3].maximum = 0,
            |d: &mut Definition| d.elements[0].path = "a..b".into(),
            |d: &mut Definition| {
                d.elements
                    .resize(MAX_ELEMENTS + 1, Element::new(8, Kind::Text))
            },
        ] {
            let mut d = Definition::example();
            invalid(&mut d);
            assert!(d.validate().is_err());
        }
    }
}

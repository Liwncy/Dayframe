use serde_json::Value;

use super::client::{FetchRequest, FetchResult, HttpClient, MAX_JSON_BYTES};
use super::image::{inspect_image, is_image_content_type, ImageInfo, MAX_IMAGE_BYTES};
use super::DataError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResponseKind {
    Json,
    Text,
    Image,
    Binary,
}

#[derive(Debug, Clone)]
pub struct ProbeResult {
    pub response: FetchResult,
    pub kind: ResponseKind,
    pub preview: String,
    pub json: Option<Value>,
    pub image: Option<ImageInfo>,
}

pub async fn probe(client: &HttpClient, request: FetchRequest) -> Result<ProbeResult, DataError> {
    let response = client.fetch(request).await?;
    let content_type = response.content_type.clone().unwrap_or_default();

    if is_image_content_type(Some(&content_type)) {
        let image = inspect_image(&response.body, MAX_IMAGE_BYTES)?;
        return Ok(ProbeResult {
            preview: format!("{} × {} {}", image.width, image.height, image.format),
            response,
            kind: ResponseKind::Image,
            json: None,
            image: Some(image),
        });
    }

    if !content_type.starts_with("text/") && !content_type.contains("json") {
        if let Ok(image) = inspect_image(&response.body, MAX_IMAGE_BYTES) {
            return Ok(ProbeResult {
                preview: format!("{} × {} {}", image.width, image.height, image.format),
                response,
                kind: ResponseKind::Image,
                json: None,
                image: Some(image),
            });
        }
    }

    if content_type.contains("json") || looks_like_json(&response.body) {
        if response.body.len() > MAX_JSON_BYTES {
            return Err(DataError::ResponseTooLarge {
                limit: MAX_JSON_BYTES,
            });
        }
        let json: Value = serde_json::from_slice(&response.body)?;
        let preview = serde_json::to_string_pretty(&json)?;
        return Ok(ProbeResult {
            response,
            kind: ResponseKind::Json,
            preview: truncate(&preview, 8_000),
            json: Some(json),
            image: None,
        });
    }

    let is_text = content_type.starts_with("text/") || content_type.is_empty();
    let preview = String::from_utf8_lossy(&response.body).to_string();
    Ok(ProbeResult {
        response,
        kind: if is_text {
            ResponseKind::Text
        } else {
            ResponseKind::Binary
        },
        preview: truncate(&preview, 8_000),
        json: None,
        image: None,
    })
}

fn looks_like_json(body: &[u8]) -> bool {
    body.iter()
        .copied()
        .find(|byte| !byte.is_ascii_whitespace())
        .is_some_and(|byte| byte == b'{' || byte == b'[')
}

fn truncate(value: &str, max_chars: usize) -> String {
    let mut chars = value.chars();
    let result: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{result}\n…")
    } else {
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_json_shape_without_content_type() {
        assert!(looks_like_json(br"  {"));
        assert!(looks_like_json(br"[1]"));
        assert!(!looks_like_json(b"plain text"));
    }
}

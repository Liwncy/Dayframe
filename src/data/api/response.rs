//! Only the worker downloads images. Cache file names never come from a response.
use super::{cache_root, decode, failure, filename, Binding, FetchRequest, HttpClient, MAX_BYTES};
use crate::data::{get_path, MAX_IMAGE_BYTES};
use chrono::NaiveDate;
use serde_json::{json, Value};
use std::{
    io::Cursor,
    path::{Path, PathBuf},
    time::Duration,
};

pub(super) fn expand(s: &str, day: NaiveDate) -> String {
    s.replace("{date}", &day.to_string())
        .replace("{yyyymmdd}", &day.format("%Y%m%d").to_string())
}

pub(crate) fn image_path(b: &Binding, field: &str) -> Option<PathBuf> {
    let image = b.image.as_ref()?;
    (b.cache && !field.is_empty() && field == image.path)
        .then(|| filename(&cache_root(), b, &b.url).with_extension("png"))
}

fn plain(bytes: &[u8]) -> Result<Value, String> {
    let text = std::str::from_utf8(bytes)
        .map_err(|_| "响应不是 UTF-8 文本")?
        .trim_start_matches('\u{feff}')
        .trim();
    if text.is_empty() || text.starts_with('<') || text.contains('\0') {
        return Err("未返回有效纯文本".into());
    }
    let result = json!({"text":text,"lines":text.lines().take(12).collect::<Vec<_>>()});
    if serde_json::to_vec(&result).expect("text").len() > MAX_BYTES {
        return Err("文本转换后超过 512 KB".into());
    }
    Ok(result)
}

fn png(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| "无法识别图片")?;
    let (w, h) = reader.into_dimensions().map_err(|_| "无法读取图片尺寸")?;
    if w == 0 || h == 0 || w > 8192 || h > 8192 || u64::from(w) * u64::from(h) > 16_000_000 {
        return Err("图片尺寸超限".into());
    }
    let img = image::load_from_memory(bytes)
        .map_err(|_| "图片解码失败")?
        .into_rgba8();
    let mut png = Cursor::new(Vec::new());
    img.write_to(&mut png, image::ImageFormat::Png)
        .map_err(|_| "图片转换失败")?;
    Ok(png.into_inner())
}

pub(super) async fn read(
    client: &HttpClient,
    b: &Binding,
    path: &Path,
    body: &[u8],
) -> Result<Value, String> {
    if b.plain_text {
        return plain(body);
    }
    let data = decode(body)?;
    let Some(image) = &b.image else {
        return Ok(data);
    };
    let raw = get_path(&data, &image.path)
        .ok()
        .flatten()
        .and_then(Value::as_str)
        .ok_or("没有找到图片网址字段")?;
    // No redirects, API headers, credentials or query parameters on the second request.
    let mut req = FetchRequest {
        url: image.allowed_url(raw)?,
        timeout: Duration::from_millis(b.timeout_ms),
        retries: b.retries,
        max_response_bytes: MAX_IMAGE_BYTES,
        ..Default::default()
    };
    req.cache.enabled = false;
    let r = client.fetch(req).await.map_err(|e| match e {
        crate::data::DataError::ResponseTooLarge { .. } => "图片超过 20 MiB".into(),
        _ => format!("图片下载失败 · {}", failure(e)),
    })?;
    let bytes = png(&r.body)?;
    crate::config::save::write_atomic(&path.with_extension("png"), &bytes)
        .map_err(|_| "图片缓存写入失败")?;
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::api::RemoteImage;
    #[test]
    fn text_and_dates() {
        assert_eq!(
            expand(
                "{date}/{yyyymmdd}",
                NaiveDate::from_ymd_opt(2027, 1, 2).unwrap()
            ),
            "2027-01-02/20270102"
        );
        assert_eq!(
            plain("第一行\r\n第二行".as_bytes()).unwrap()["lines"][1],
            "第二行"
        );
        assert!(plain(b"<html>error").is_err());
        assert!(plain(&[255]).is_err());
    }
    #[test]
    fn images_only_from_the_configured_origin() {
        let mut b = Binding {
            url: "https://api.example.org/story".into(),
            image: Some(RemoteImage {
                path: "cover.src".into(),
                origin: "https://images.example.org".into(),
            }),
            ..Default::default()
        };
        b.validate().unwrap();
        let img = b.image.as_ref().unwrap();
        assert!(img
            .allowed_url("https://images.example.org/a.png?size=120")
            .is_ok());
        for raw in [
            "https://other.test/a.png",
            "https://images.example.org:444/a",
            "file:///a.png",
            "http://images.example.org/a",
            "https://user@images.example.org/a",
        ] {
            assert!(img.allowed_url(raw).is_err());
        }
        b.cache = false;
        assert!(b.validate().is_err());
        assert!(png(b"bad").is_err());
        assert!(png(include_bytes!("../../../assets/dayframe-icon.png")).is_ok());
    }
}

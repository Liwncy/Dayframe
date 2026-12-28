use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use chrono::Local;
use futures_util::StreamExt;
use reqwest::header::{HeaderName, HeaderValue, CONTENT_TYPE};
use reqwest::Url;

use crate::config::SourceConfig;

use super::cache::{default_cache_dir, CacheKey, CacheStore};
use super::image::{inspect_image, is_image_content_type, ImageInfo, MAX_IMAGE_BYTES};
use super::DataError;

pub const MAX_JSON_BYTES: usize = 5 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct CacheOptions {
    pub enabled: bool,
    pub ttl: Duration,
}

impl Default for CacheOptions {
    fn default() -> Self {
        Self {
            enabled: true,
            ttl: Duration::from_secs(60 * 60),
        }
    }
}

#[derive(Debug, Clone)]
pub struct FetchRequest {
    pub url: String,
    pub query: BTreeMap<String, String>,
    pub headers: BTreeMap<String, String>,
    pub timeout: Duration,
    pub retries: u32,
    pub cache: CacheOptions,
    pub max_response_bytes: usize,
}

impl Default for FetchRequest {
    fn default() -> Self {
        Self {
            url: String::new(),
            query: BTreeMap::new(),
            headers: BTreeMap::new(),
            timeout: Duration::from_secs(20),
            retries: 3,
            cache: CacheOptions::default(),
            max_response_bytes: MAX_IMAGE_BYTES,
        }
    }
}

impl FetchRequest {
    pub fn from_source(source: &SourceConfig) -> Self {
        Self {
            url: source.url.clone(),
            query: source.query.clone(),
            headers: source.headers.clone(),
            timeout: Duration::from_millis(source.timeout_ms.max(1)),
            retries: source.retry,
            cache: CacheOptions {
                enabled: source.cache,
                ttl: Duration::from_secs(source.cache_ttl_minutes.saturating_mul(60)),
            },
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone)]
pub struct FetchResult {
    pub status: u16,
    pub content_type: Option<String>,
    pub body: Vec<u8>,
    pub elapsed: Duration,
    pub attempts: u32,
    pub from_cache: bool,
    pub stale: bool,
}

#[derive(Clone)]
pub struct HttpClient {
    client: reqwest::Client,
    cache: CacheStore,
}

impl HttpClient {
    pub fn new(cache_dir: impl Into<std::path::PathBuf>) -> Result<Self, DataError> {
        Self::build(cache_dir, reqwest::Client::builder())
    }

    // Custom headers may include API keys. Never forward them to a redirect target.
    pub(super) fn for_widget(cache_dir: &std::path::Path) -> Result<Self, DataError> {
        Self::build(
            cache_dir,
            reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()),
        )
    }

    fn build(
        cache_dir: impl Into<std::path::PathBuf>,
        builder: reqwest::ClientBuilder,
    ) -> Result<Self, DataError> {
        let client = builder
            .user_agent(concat!("Dayframe/", env!("CARGO_PKG_VERSION")))
            .build()?;
        Ok(Self {
            client,
            cache: CacheStore::new(cache_dir),
        })
    }

    pub fn with_default_cache() -> Result<Self, DataError> {
        Self::new(default_cache_dir())
    }

    pub async fn fetch(&self, request: FetchRequest) -> Result<FetchResult, DataError> {
        let expanded_url = expand_date_variable(&request.url);
        let url =
            Url::parse(&expanded_url).map_err(|error| DataError::InvalidUrl(error.to_string()))?;
        validate_scheme(&url)?;
        let cache_key = CacheKey::from_request(&expanded_url, &request.query, &request.headers);

        if request.cache.enabled {
            match self.cache.read_fresh(&cache_key, request.cache.ttl) {
                Ok(Some(cached)) => {
                    return Ok(FetchResult {
                        status: cached.status,
                        content_type: cached.content_type,
                        body: cached.body,
                        elapsed: Duration::ZERO,
                        attempts: 0,
                        from_cache: true,
                        stale: false,
                    });
                }
                Ok(None) => {}
                Err(error) => tracing::warn!(%error, "failed to read fresh response cache"),
            }
        }

        let total_attempts = request.retries.saturating_add(1);
        let mut last_error = None;
        for attempt in 1..=total_attempts {
            match self.fetch_once(&url, &request).await {
                Ok(mut result) if (200..300).contains(&result.status) => {
                    result.attempts = attempt;
                    if request.cache.enabled {
                        if let Err(error) = self.cache.write(
                            &cache_key,
                            result.status,
                            result.content_type.clone(),
                            &result.body,
                        ) {
                            tracing::warn!(%error, "failed to write response cache");
                        }
                    }
                    return Ok(result);
                }
                Ok(result) => {
                    let error = DataError::HttpStatus(result.status);
                    if !is_retryable_status(result.status) || attempt == total_attempts {
                        last_error = Some(error);
                        break;
                    }
                    last_error = Some(error);
                }
                Err(error) => {
                    let retry = attempt < total_attempts;
                    last_error = Some(error);
                    if !retry {
                        break;
                    }
                }
            }
            let delay = Duration::from_millis(250_u64.saturating_mul(2_u64.pow(attempt.min(4))));
            tokio::time::sleep(delay).await;
        }

        if request.cache.enabled {
            match self.cache.read_stale(&cache_key) {
                Ok(Some(cached)) => {
                    return Ok(FetchResult {
                        status: cached.status,
                        content_type: cached.content_type,
                        body: cached.body,
                        elapsed: Duration::ZERO,
                        attempts: total_attempts,
                        from_cache: true,
                        stale: true,
                    });
                }
                Ok(None) => {}
                Err(error) => tracing::warn!(%error, "failed to read stale response cache"),
            }
        }

        Err(last_error.unwrap_or_else(|| DataError::Runtime("请求没有执行".to_owned())))
    }

    async fn fetch_once(
        &self,
        url: &Url,
        request: &FetchRequest,
    ) -> Result<FetchResult, DataError> {
        let started = Instant::now();
        let mut builder = self.client.get(url.clone()).query(&request.query);
        for (name, value) in &request.headers {
            let header_name = HeaderName::from_bytes(name.as_bytes()).map_err(|error| {
                DataError::InvalidHeader {
                    name: name.clone(),
                    reason: error.to_string(),
                }
            })?;
            let header_value =
                HeaderValue::from_str(value).map_err(|error| DataError::InvalidHeader {
                    name: name.clone(),
                    reason: error.to_string(),
                })?;
            builder = builder.header(header_name, header_value);
        }

        let response = builder.timeout(request.timeout).send().await?;
        let status = response.status().as_u16();
        let content_type = response
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .map(ToOwned::to_owned);
        let limit = if is_image_content_type(content_type.as_deref()) {
            MAX_IMAGE_BYTES.min(request.max_response_bytes)
        } else {
            MAX_JSON_BYTES.min(request.max_response_bytes)
        };
        if response
            .content_length()
            .is_some_and(|length| length > limit as u64)
        {
            return Err(DataError::ResponseTooLarge { limit });
        }

        let mut stream = response.bytes_stream();
        let mut body = Vec::new();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk?;
            if body.len().saturating_add(chunk.len()) > limit {
                return Err(DataError::ResponseTooLarge { limit });
            }
            body.extend_from_slice(&chunk);
        }

        Ok(FetchResult {
            status,
            content_type,
            body,
            elapsed: started.elapsed(),
            attempts: 1,
            from_cache: false,
            stale: false,
        })
    }
}

pub async fn download_image(
    client: &HttpClient,
    request: FetchRequest,
) -> Result<(FetchResult, ImageInfo), DataError> {
    let response = client.fetch(request).await?;
    let info = inspect_image(&response.body, MAX_IMAGE_BYTES)?;
    Ok((response, info))
}

fn validate_scheme(url: &Url) -> Result<(), DataError> {
    match url.scheme() {
        "http" | "https" => Ok(()),
        scheme => Err(DataError::UnsupportedScheme(scheme.to_owned())),
    }
}

fn is_retryable_status(status: u16) -> bool {
    matches!(status, 408 | 425 | 429 | 500..=599)
}

pub fn expand_date_variable(url: &str) -> String {
    url.replace("{date}", &Local::now().format("%Y-%m-%d").to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_date_variable() {
        let expanded = expand_date_variable("https://example.com/{date}");
        assert!(!expanded.contains("{date}"));
        assert!(expanded.starts_with("https://example.com/20"));
    }

    #[test]
    fn rejects_non_http_scheme() {
        let url = Url::parse("file:///tmp/data").expect("url should parse");
        assert!(validate_scheme(&url).is_err());
    }
}

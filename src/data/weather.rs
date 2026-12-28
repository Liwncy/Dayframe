//! Open-Meteo lookups for city centres only. No device coordinates or IP geolocation.
use std::{
    collections::{BTreeMap, BTreeSet},
    time::Duration,
};

use super::{CacheOptions, FetchRequest, HttpClient};
use crate::config::{AppConfig, SourceKind, WeatherLocation};
use futures_util::{stream, StreamExt};
use serde::Deserialize;

pub const REFRESH_INTERVAL: Duration = Duration::from_secs(15 * 60);
const FORECAST: &str = "https://api.open-meteo.com/v1/forecast";
const GEOCODE: &str = "https://geocoding-api.open-meteo.com/v1/search";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conditions {
    pub temperature: i16,
    pub low: i16,
    pub high: i16,
    pub code: u8,
    pub daytime: bool,
    /// ISO local time at the chosen city, independent of the PC time zone.
    pub time: chrono::NaiveDateTime,
    pub stale: bool,
}

impl Conditions {
    pub fn summary(&self) -> &'static str {
        match self.code {
            0 => "晴",
            1 => "晴间多云",
            2 => "多云",
            3 => "阴",
            45 | 48 => "雾",
            51 | 53 | 55 => "毛毛雨",
            56 | 57 | 66 | 67 => "冻雨",
            61 => "小雨",
            63 => "中雨",
            65 => "大雨",
            71 => "小雪",
            73 => "中雪",
            75 => "大雪",
            77 => "雪粒",
            80..=82 => "阵雨",
            85 | 86 => "阵雪",
            95 => "雷雨",
            96 | 99 => "雷雨冰雹",
            _ => "未知天气",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Report {
    Ready(Conditions),
    OnApply,
    Unavailable,
}

pub type Reports = BTreeMap<WeatherLocation, Report>;
pub type Locations = BTreeSet<WeatherLocation>;

pub fn locations(config: &AppConfig) -> Locations {
    config
        .areas
        .iter()
        .filter(|a| a.enabled && a.source.kind == SourceKind::Weather)
        .map(|a| a.source.widget.location.clone().unwrap_or_default())
        .filter(WeatherLocation::is_valid)
        .collect()
}

fn request(url: &str, query: &[(&str, &str)], ttl: Duration) -> FetchRequest {
    FetchRequest {
        url: url.into(),
        query: query
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
        timeout: Duration::from_secs(6),
        retries: 1,
        max_response_bytes: 128 * 1024,
        cache: CacheOptions { enabled: true, ttl },
        ..FetchRequest::default()
    }
}

fn forecast_request(place: &WeatherLocation, force: bool) -> FetchRequest {
    request(
        FORECAST,
        &[
            ("latitude", &(place.latitude_e4 as f64 / 10000.).to_string()),
            (
                "longitude",
                &(place.longitude_e4 as f64 / 10000.).to_string(),
            ),
            ("current", "temperature_2m,weather_code,is_day"),
            ("daily", "temperature_2m_max,temperature_2m_min"),
            ("forecast_days", "1"),
            ("timezone", "auto"),
        ],
        if force {
            Duration::ZERO
        } else {
            REFRESH_INTERVAL
        },
    )
}

#[derive(Deserialize)]
struct Forecast {
    current: Current,
    daily: Daily,
}
#[derive(Deserialize)]
struct Current {
    temperature_2m: f64,
    weather_code: u8,
    is_day: u8,
    time: String,
}
#[derive(Deserialize)]
struct Daily {
    temperature_2m_max: [f64; 1],
    temperature_2m_min: [f64; 1],
}

fn parse_weather(body: &[u8], stale: bool) -> anyhow::Result<Conditions> {
    let Forecast { current, daily } = serde_json::from_slice(body)?;
    Ok(Conditions {
        temperature: current.temperature_2m.round() as i16,
        low: daily.temperature_2m_min[0].round() as i16,
        high: daily.temperature_2m_max[0].round() as i16,
        code: current.weather_code,
        daytime: current.is_day == 1,
        time: chrono::NaiveDateTime::parse_from_str(&current.time, "%Y-%m-%dT%H:%M")?,
        stale,
    })
}

async fn forecast(
    client: &HttpClient,
    place: &WeatherLocation,
    force: bool,
) -> anyhow::Result<Conditions> {
    let response = client.fetch(forecast_request(place, force)).await?;
    parse_weather(&response.body, response.stale)
}

/// Run on a worker or the scheduled task's CLI thread. Reuse a single client
/// and limit concurrent requests even for profiles with multiple weather cards.
pub fn load(places: &Locations, force: bool) -> Reports {
    if places.is_empty() {
        return Reports::new();
    }
    let mut reports: Reports = places
        .iter()
        .cloned()
        .map(|p| (p, Report::Unavailable))
        .collect();
    let result = with_client(|client| async move {
        let pending = stream::iter(places.iter())
            .map(|place| forecast(&client, place, force))
            .buffered(4);
        Ok(pending.collect::<Vec<_>>().await)
    });
    match result {
        Ok(values) => {
            for (entry, result) in reports.values_mut().zip(values) {
                match result {
                    Ok(data) => *entry = Report::Ready(data),
                    Err(e) => tracing::warn!("weather unavailable: {e}"),
                }
            }
        }
        Err(e) => tracing::warn!("weather client unavailable: {e}"),
    }
    reports
}

fn with_client<F, T>(run: impl FnOnce(HttpClient) -> F) -> anyhow::Result<T>
where
    F: std::future::Future<Output = anyhow::Result<T>>,
{
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(run(HttpClient::with_default_cache()?))
}

#[derive(Debug)]
pub struct City {
    pub location: WeatherLocation,
    pub region: String,
}

#[derive(Deserialize)]
struct Search {
    #[serde(default)]
    results: Vec<Place>,
}
#[derive(Deserialize)]
struct Place {
    name: String,
    latitude: f64,
    longitude: f64,
    #[serde(default)]
    country: String,
    #[serde(default)]
    admin1: String,
}

fn parse_cities(body: &[u8]) -> anyhow::Result<Vec<City>> {
    let data: Search = serde_json::from_slice(body)?;
    Ok(data
        .results
        .into_iter()
        .filter_map(|p| {
            let location = WeatherLocation {
                name: p.name,
                latitude_e4: (p.latitude * 10000.).round() as i32,
                longitude_e4: (p.longitude * 10000.).round() as i32,
            };
            let region = [p.admin1, p.country]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" · ");
            location.is_valid().then_some(City { location, region })
        })
        .collect())
}

pub fn search(name: &str) -> anyhow::Result<Vec<City>> {
    let req = request(
        GEOCODE,
        &[
            ("name", name.trim()),
            ("language", "zh"),
            ("format", "json"),
            ("count", "6"),
        ],
        Duration::from_secs(7 * 86400),
    );
    with_client(|client| async move {
        let response = client.fetch(req).await?;
        parse_cities(&response.body)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    const SAMPLE:&[u8]=br#"{"current":{"time":"2026-12-28T11:45","temperature_2m":0.3,"weather_code":2,"is_day":1},"daily":{"temperature_2m_max":[1.9],"temperature_2m_min":[-4.7]}}"#;

    #[test]
    fn weather_keeps_city_time_and_flags_cached_forecast() {
        let v = parse_weather(SAMPLE, true).unwrap();
        assert_eq!((v.temperature, v.low, v.high), (0, -5, 2));
        assert_eq!(v.summary(), "多云");
        assert_eq!(v.time.format("%H:%M").to_string(), "11:45");
        assert!(v.stale);
        assert!(parse_weather(b"{}", false).is_err());
    }

    #[test]
    fn offline_refresh_uses_only_the_selected_city_cache() {
        use crate::data::{CacheKey, CacheStore};
        let root =
            std::env::temp_dir().join(format!("dayframe-weather-offline-{}", std::process::id()));
        let mut req = forecast_request(&WeatherLocation::default(), true);
        req.url = "http://127.0.0.1:0/weather".into();
        req.retries = 0;
        req.timeout = Duration::from_millis(100);
        let key = CacheKey::from_request(&req.url, &req.query, &req.headers);
        CacheStore::new(&root)
            .write(&key, 200, Some("application/json".into()), SAMPLE)
            .unwrap();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let client = HttpClient::new(&root).unwrap();
        let response = runtime.block_on(client.fetch(req.clone())).unwrap();
        assert!(response.from_cache && response.stale);
        let cached = parse_weather(&response.body, response.stale).unwrap();
        assert!(cached.stale);
        req.query.insert("latitude".into(), "31.23".into());
        assert!(runtime.block_on(client.fetch(req)).is_err());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn search_results_preserve_regional_context() {
        let cities=parse_cities(r#"{"results":[{"name":"北京","latitude":39.9075,"longitude":116.39723,"country":"中国","admin1":"北京市"}]}"#.as_bytes()).unwrap();
        assert_eq!(cities[0].location, WeatherLocation::default());
        assert!(cities[0].region.contains("北京市"));
        assert!(parse_cities(b"{}").unwrap().is_empty());
    }

    #[test]
    fn ignores_hidden_widgets_and_deduplicates_cities() {
        let mut cfg = AppConfig::default();
        assert!(locations(&cfg).is_empty());
        cfg.areas[0].source.kind = SourceKind::Weather;
        cfg.areas[0].enabled = false;
        assert!(locations(&cfg).is_empty());
        cfg.areas[0].enabled = true;
        cfg.areas.push(cfg.areas[0].clone());
        assert_eq!(locations(&cfg).len(), 1);
    }

    #[test]
    #[ignore = "opt-in Open-Meteo integration check"]
    fn live_city_and_forecast() {
        let cities = search("北京").unwrap();
        assert!(!cities.is_empty());
        let places = Locations::from([cities[0].location.clone()]);
        let reports = load(&places, true);
        let Report::Ready(data) = &reports[&cities[0].location] else {
            panic!("no weather received");
        };
        assert!(!data.stale);
        println!(
            "{} {} {}°C {}",
            cities[0].location.name,
            data.time,
            data.temperature,
            data.summary()
        );
    }
}

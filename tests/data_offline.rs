use std::collections::BTreeMap;
use std::fs;
use std::time::Duration;

use dayframe::data::{CacheKey, CacheOptions, CacheStore, FetchRequest, HttpClient};

#[test]
fn failed_request_falls_back_to_stale_cache() {
    let cache_directory =
        std::env::temp_dir().join(format!("dayframe-phase7-offline-{}", std::process::id()));
    let url = "http://127.0.0.1:0/dayframe-offline-test";
    let query = BTreeMap::new();
    let headers = BTreeMap::new();
    let key = CacheKey::from_request(url, &query, &headers);
    CacheStore::new(&cache_directory)
        .write(
            &key,
            200,
            Some("application/json".to_owned()),
            br#"{"cached":true}"#,
        )
        .expect("cache seed should be written");

    std::thread::sleep(Duration::from_millis(1_200));
    let client = HttpClient::new(&cache_directory).expect("http client should initialize");
    let request = FetchRequest {
        url: url.to_owned(),
        timeout: Duration::from_millis(100),
        retries: 0,
        cache: CacheOptions {
            enabled: true,
            ttl: Duration::ZERO,
        },
        ..FetchRequest::default()
    };
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("test runtime should initialize");
    let result = runtime
        .block_on(client.fetch(request))
        .expect("stale cache should satisfy the failed request");

    assert_eq!(result.status, 200);
    assert_eq!(result.body, br#"{"cached":true}"#);
    assert!(result.from_cache);
    assert!(result.stale);
    let _ = fs::remove_dir_all(cache_directory);
}

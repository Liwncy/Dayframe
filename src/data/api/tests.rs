use super::*;
use std::{
    io::{Read, Write},
    net::TcpListener,
    thread,
    time::Instant,
};

#[test]
#[ignore = "requires network access to the public Dayframe repository endpoint"]
fn live_github_example_has_required_fields() {
    let tmp = tempfile::tempdir().unwrap();
    let binding = Binding {
        url: REPO_EXAMPLE.into(),
        cache: false,
        ..Default::default()
    };
    let report = once(tmp.path(), &binding);
    assert!(report.error.is_none(), "{:?}", report.error);
    let data = report.data.unwrap();
    assert!(data["name"].is_string());
    assert!(data["stargazers_count"].is_number());
    assert!(data["forks_count"].is_number());
    assert!(tmp.path().read_dir().unwrap().next().is_none());
}

#[test]
#[ignore = "opt-in HTTPS check with public Open-Meteo data for Beijing"]
fn live_weather_binding_resolves_nested_fields() {
    let tmp = tempfile::tempdir().unwrap();
    let b = Binding {
        url: "https://api.open-meteo.com/v1/forecast".into(),
        query: BTreeMap::from([
            ("latitude".into(), "39.90".into()),
            ("longitude".into(), "116.40".into()),
            (
                "current".into(),
                "temperature_2m,relative_humidity_2m".into(),
            ),
        ]),
        ..Binding::default()
    };
    let report = once(tmp.path(), &b);
    assert!(report.error.is_none(), "{:?}", report.error);
    let data = report.data.unwrap();
    for field in ["current.temperature_2m", "current.relative_humidity_2m"] {
        assert!(crate::data::get_path(&data, field)
            .unwrap()
            .unwrap()
            .is_number());
    }
    assert_eq!(
        read_copy(&filename(tmp.path(), &b, &b.url)).unwrap().0,
        data
    );
}

fn listener() -> (TcpListener, Binding) {
    let sock = TcpListener::bind("127.0.0.1:0").unwrap();
    sock.set_nonblocking(true).unwrap();
    let binding = Binding {
        url: format!("http://{}/stats", sock.local_addr().unwrap()),
        query: BTreeMap::from([("page".into(), "2".into())]),
        headers: BTreeMap::from([("X-Demo".into(), "demo-only".into())]),
        timeout_ms: 1500,
        retries: 0,
        ..Default::default()
    };
    (sock, binding)
}

fn serve(
    sock: TcpListener,
    replies: Vec<(u16, &'static str, u64)>,
) -> thread::JoinHandle<Vec<String>> {
    thread::spawn(move || {
        let mut requests = vec![];
        for (code, body, delay) in replies {
            let deadline = Instant::now() + Duration::from_secs(6);
            let mut stream = loop {
                match sock.accept() {
                    Ok((s, _)) => break s,
                    Err(e)
                        if e.kind() == std::io::ErrorKind::WouldBlock
                            && Instant::now() < deadline =>
                    {
                        thread::sleep(Duration::from_millis(4))
                    }
                    Err(e) => panic!("mock server did not accept request: {e}"),
                }
            };
            stream.set_nonblocking(false).unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut buf = [0; 2048];
            let mut text = String::new();
            while !text.contains("\r\n\r\n") {
                let n = stream.read(&mut buf).unwrap();
                if n == 0 {
                    break;
                }
                text.push_str(&String::from_utf8_lossy(&buf[..n]));
            }
            requests.push(text);
            thread::sleep(Duration::from_millis(delay));
            let _ = write!(
                stream,
                "HTTP/1.1 {code} Reply\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        }
        requests
    })
}

fn once(dir: &Path, b: &Binding) -> Report {
    run(dir, BTreeSet::from([b.clone()])).remove(b).unwrap()
}

#[test]
fn unavailable_quota_does_not_replace_cached_data_or_echo_the_response() {
    let tmp = tempfile::tempdir().unwrap();
    let (sock, b) = listener();
    let server = serve(
        sock,
        vec![
            (200, r#"{"n":1}"#, 0),
            (403, "private reason", 0),
            (429, "private reason", 0),
        ],
    );
    let ok = once(tmp.path(), &b);
    assert!(ok.data.is_some());
    for (code, advice) in [("403", "额度"), ("429", "刷新间隔")] {
        let r = once(tmp.path(), &b);
        let msg = r.error.unwrap();
        assert!(msg.contains(code) && msg.contains(advice));
        assert!(!msg.contains("private reason"));
        assert_eq!(r.data, ok.data);
    }
    server.join().unwrap();
}

#[test]
fn validated_cache_survives_bad_json_timeout_http_failure_and_restores_live_data() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let (sock, b) = listener();
    let server = serve(
        sock,
        vec![
            (200, r#"{"items":[{"name":"First"}]}"#, 0),
            (200, "<html>upstream failed</html>", 0),
            (503, "unavailable", 0),
            (200, r#"{"items":[]}"#, 350),
            (200, r#"{"items":[{"name":"Second"}]}"#, 0),
        ],
    );
    let first = once(root, &b);
    assert_eq!(first.status, Some(200));
    assert_eq!(first.data.as_ref().unwrap()["items"][0]["name"], "First");
    let bad = once(root, &b);
    assert!(bad.error.as_ref().unwrap().contains("JSON"));
    assert_eq!(first.data, bad.data);
    let outage = once(root, &b);
    assert_eq!(outage.error.as_deref(), Some("HTTP 503"));
    assert_eq!(outage.data, first.data);
    let timeout = once(
        root,
        &Binding {
            timeout_ms: 120,
            ..b.clone()
        },
    );
    assert_eq!(timeout.error.as_deref(), Some("请求超时"));
    assert_eq!(timeout.data, first.data);
    let restored = once(root, &b);
    assert!(restored.error.is_none());
    assert_eq!(
        restored.data.as_ref().unwrap()["items"][0]["name"],
        "Second"
    );
    let requests = server.join().unwrap();
    assert_eq!(requests.len(), 5);
    assert!(requests
        .iter()
        .all(|q| q.starts_with("GET /stats?page=2 ")
            && q.to_lowercase().contains("x-demo: demo-only")));
    // Listener has closed. A new client can recover from disk.
    let offline = once(root, &b);
    assert!(offline.error.is_some() && offline.updated.is_some());
    assert_eq!(offline.data, restored.data);
    assert!(offline.summary().contains("缓存"));
    assert!(once(
        root,
        &Binding {
            cache: false,
            ..b.clone()
        }
    )
    .data
    .is_none());
    let mut different = b.clone();
    different.headers.insert("X-Demo".into(), "other".into());
    assert!(once(root, &different).data.is_none());
    different = b.clone();
    different.query.insert("page".into(), "3".into());
    assert!(once(root, &different).data.is_none());
    let path = filename(root, &b, &b.url);
    assert!(!path.to_string_lossy().contains("demo-only"));
    std::fs::write(path, b"broken").unwrap();
    assert!(once(root, &b).data.is_none());
}

#[test]
fn identical_bindings_share_one_request_and_disabled_areas_are_skipped() {
    let temp = tempfile::tempdir().unwrap();
    let (sock, b) = listener();
    let server = serve(sock, vec![(503, "retry", 0), (200, r#"{"count":0}"#, 0)]);
    let b = Binding { retries: 1, ..b };
    let mut cfg = AppConfig::default();
    let mut area = cfg.areas.remove(0);
    area.source.kind = crate::config::SourceKind::Custom;
    let mut def = crate::config::custom::Definition::example();
    def.api = Some(b.clone());
    area.source.widget.custom = Some(Box::new(def));
    for (i, id) in ["one", "two", "hidden"].into_iter().enumerate() {
        area.id = id.into();
        area.enabled = i != 2;
        cfg.areas.push(area.clone());
    }
    let sources = bindings(&cfg).map(|(_, b)| b.clone()).collect();
    let results = run(temp.path(), sources);
    assert_eq!(results.len(), 1);
    assert_eq!(results[&b].attempts, 2);
    let data = snapshots(&cfg, |b| results.get(b));
    assert_eq!(data.primary.len(), 2);
    assert!(Arc::ptr_eq(&data.primary["one"], &data.primary["two"]));
    assert_eq!(server.join().unwrap().len(), 2);
}

#[test]
fn invalid_requests_and_oversized_payloads_are_rejected() {
    for url in [
        "file:///test",
        "not-url",
        "https://user:pw@localhost",
        "ftp://localhost/",
    ] {
        assert!(Binding {
            url: url.into(),
            ..Default::default()
        }
        .validate()
        .is_err());
    }
    assert!(decode(b"true").is_err());
    assert!(decode(&vec![b' '; MAX_BYTES + 1]).is_err());
    assert!(decode(b"[]").is_ok());
    let mut b = Binding {
        url: "https://example.com/{date}".into(),
        ..Binding::default()
    };
    b.validate().unwrap();
    b.headers.insert("Host".into(), "test".into());
    assert!(b.validate().is_err());
    b.headers.clear();
    b.refresh_minutes = 1441;
    assert!(b.validate().is_err());
}

#[test]
fn text_queries_expand_dates_and_do_not_share_the_json_cache() {
    let temp = tempfile::tempdir().unwrap();
    let (sock, mut b) = listener();
    b.query.insert("day".into(), "{yyyymmdd}".into());
    b.plain_text = true;
    let server = serve(
        sock,
        vec![(200, "hello\nworld", 0), (200, "<html>failed", 0)],
    );
    let first = once(temp.path(), &b);
    assert_eq!(first.data.as_ref().unwrap()["lines"][1], "world");
    let bad = once(temp.path(), &b);
    assert!(bad.error.is_some());
    assert_eq!(bad.data, first.data);
    let requests = server.join().unwrap();
    let day = chrono::Local::now().format("%Y%m%d").to_string();
    assert!(requests[0].contains(&format!("day={day}")));
    b.plain_text = false;
    assert!(once(temp.path(), &b).data.is_none());
}

use std::fs;
use std::path::PathBuf;

use dayframe::config::{
    load_from_path, parse_json, save_to_path, validate_config, AppConfig, CURRENT_CONFIG_VERSION,
};

fn test_directory(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("dayframe-phase7-{name}-{}", std::process::id()))
}

#[test]
fn first_v2_write_preserves_v1_bytes_and_refuses_future_profiles() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("default.json");
    let mut v1 = serde_json::to_value(AppConfig::default()).unwrap();
    v1["version"] = 1.into();
    let old = serde_json::to_vec(&v1).unwrap();
    fs::write(&path, &old).unwrap();
    let upgraded = load_from_path(&path).unwrap();
    assert_eq!(upgraded.version, 2);
    assert_eq!(fs::read(&path).unwrap(), old);
    save_to_path(&upgraded, &path).unwrap();
    save_to_path(&upgraded, &path).unwrap();
    assert_eq!(fs::read(path.with_extension("v1.bak")).unwrap(), old);
    let future = br#"{"version":500}"#;
    fs::write(&path, future).unwrap();
    assert!(save_to_path(&upgraded, &path).is_err());
    assert_eq!(fs::read(&path).unwrap(), future);
}

#[test]
fn default_config_round_trips_through_json() {
    let config = AppConfig::default();
    let json = serde_json::to_string_pretty(&config).expect("default config should serialize");
    let loaded = parse_json(&json).expect("serialized config should parse");

    assert_eq!(loaded, config);
    assert_eq!(loaded.version, CURRENT_CONFIG_VERSION);
}

#[test]
fn legacy_config_is_migrated_before_validation() {
    let config = parse_json(
        r#"{
            "name": "测试旧方案",
            "resolution": [1920, 1080],
            "grid": {"cols": 12, "rows": 8, "spacing": 20, "outer_margin": 40}
        }"#,
    )
    .expect("legacy config should migrate");

    assert_eq!(config.version, CURRENT_CONFIG_VERSION);
    assert_eq!(config.profile_name, "测试旧方案");
    assert_eq!(config.resolution.width, 1_920);
    assert_eq!(config.grid.columns, 12);
}

#[test]
fn save_and_reload_uses_the_atomic_file_path() {
    let directory = test_directory("atomic");
    let path = directory.join("profiles/default.json");
    let config = AppConfig::default();

    save_to_path(&config, &path).expect("config should save");
    let loaded = load_from_path(&path).expect("saved config should reload");

    assert_eq!(loaded, config);
    assert!(path.is_file());
    let temporary_files = fs::read_dir(path.parent().expect("profile parent"))
        .expect("profile directory should exist")
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().ends_with(".tmp"))
        .count();
    assert_eq!(temporary_files, 0);
    let _ = fs::remove_dir_all(directory);
}

#[test]
fn overlapping_areas_are_rejected() {
    let mut config = AppConfig::default();
    let duplicate = config.areas[0].clone();
    config.areas.push(duplicate);

    let error = validate_config(&config).expect_err("overlapping areas should fail validation");
    assert!(error.issues.iter().any(|issue| issue.contains("重叠")));
}

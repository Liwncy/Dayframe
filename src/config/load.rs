use std::fs;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;

use super::migrate::migrate_value;
use super::model::AppConfig;
use super::validate::validate_config;
use super::{ConfigError, CURRENT_CONFIG_VERSION};

pub fn load_from_path(path: impl AsRef<Path>) -> Result<AppConfig, ConfigError> {
    let path = path.as_ref();
    let bytes = fs::read(path).map_err(|source| ConfigError::Read {
        path: path.to_path_buf(),
        source,
    })?;
    parse_json_bytes(&bytes)
}

pub fn load_or_default(path: impl AsRef<Path>) -> Result<AppConfig, ConfigError> {
    let path = path.as_ref();
    if !path.exists() {
        return Ok(AppConfig::default());
    }

    load_from_path(path)
}

pub fn import_json(path: impl AsRef<Path>) -> Result<AppConfig, ConfigError> {
    load_from_path(path)
}

pub fn default_profile_path() -> PathBuf {
    profile_path("default")
}

pub fn profile_path(profile: &str) -> PathBuf {
    let safe_name = if profile.trim().is_empty()
        || profile.contains('/')
        || profile.contains('\\')
        || profile.contains("..")
    {
        "default"
    } else {
        profile.trim()
    };
    ProjectDirs::from("com", "Dayframe", "Dayframe")
        .map(|project_dirs| {
            project_dirs
                .data_local_dir()
                .join("profiles")
                .join(format!("{safe_name}.json"))
        })
        .unwrap_or_else(|| PathBuf::from(format!(".dayframe/profiles/{safe_name}.json")))
}

pub fn parse_json(contents: &str) -> Result<AppConfig, ConfigError> {
    parse_json_bytes(contents.as_bytes())
}

fn parse_json_bytes(bytes: &[u8]) -> Result<AppConfig, ConfigError> {
    let value: serde_json::Value = serde_json::from_slice(bytes)?;
    let config = migrate_value(value)?;

    if config.version != CURRENT_CONFIG_VERSION {
        return Err(ConfigError::UnsupportedVersion(config.version));
    }
    validate_config(&config)?;
    Ok(config)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_migrates_json() {
        let config = parse_json(
            r#"{
                "name": "导入方案",
                "resolution": [1920, 1080],
                "grid": {"cols": 12, "rows": 8, "spacing": 20, "outer_margin": 40}
            }"#,
        )
        .expect("json should parse");

        assert_eq!(config.version, CURRENT_CONFIG_VERSION);
        assert_eq!(config.profile_name, "导入方案");
    }
}

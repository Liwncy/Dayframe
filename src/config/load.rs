use std::fs;
use std::path::{Path, PathBuf};

use super::migrate::migrate_value;
use super::model::AppConfig;
use super::validate::validate_config;
use super::{ConfigError, CURRENT_CONFIG_VERSION};
use crate::paths::app_data_dir;

pub fn load_from_path(path: impl AsRef<Path>) -> Result<AppConfig, ConfigError> {
    let path = path.as_ref();
    let bytes = fs::read(path).map_err(|source| ConfigError::Read {
        path: path.to_path_buf(),
        source,
    })?;
    parse_json_bytes(&bytes)
}

pub fn load_or_default(path: impl AsRef<Path>) -> Result<AppConfig, ConfigError> {
    Ok(load_if_present(path.as_ref())?.unwrap_or_default())
}

// A failed read is not a first launch. Decide from the same read that loads the file.
pub(crate) fn load_if_present(path: &Path) -> Result<Option<AppConfig>, ConfigError> {
    match load_from_path(path) {
        Ok(profile) => Ok(Some(profile)),
        Err(ConfigError::Read { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => {
            Ok(None)
        }
        Err(error) => Err(error),
    }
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
    app_data_dir()
        .join("profiles")
        .join(format!("{safe_name}.json"))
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

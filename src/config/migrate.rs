use serde_json::{Map, Value};

use super::model::{AppConfig, CURRENT_CONFIG_VERSION};
use super::ConfigError;

/// Migrates a JSON configuration value into the current schema.
///
/// Version zero represents the early draft format. It did not have a version
/// field, used `name` for the profile name, allowed a resolution array, and
/// called grid columns `cols`.
pub fn migrate_value(mut value: Value) -> Result<AppConfig, ConfigError> {
    let object = value.as_object_mut().ok_or(ConfigError::InvalidRoot)?;
    let version = read_version(object)?;

    if version > CURRENT_CONFIG_VERSION {
        return Err(ConfigError::UnsupportedVersion(version));
    }

    if version == 0 {
        migrate_v0_to_v1(object);
    }
    if version < 2 {
        // Custom widgets are opt-in. No fields change on built-in widgets.
        object.insert("version".to_owned(), Value::from(2));
    }

    let config = serde_json::from_value(value)?;
    Ok(config)
}

fn read_version(object: &Map<String, Value>) -> Result<u32, ConfigError> {
    match object.get("version") {
        None => Ok(0),
        Some(value) => value
            .as_u64()
            .and_then(|version| u32::try_from(version).ok())
            .ok_or(ConfigError::InvalidVersion),
    }
}

fn migrate_v0_to_v1(object: &mut Map<String, Value>) {
    if !object.contains_key("profile_name") {
        if let Some(name) = object.remove("name") {
            object.insert("profile_name".to_owned(), name);
        }
    }

    if let Some(Value::Array(values)) = object.get("resolution").cloned() {
        if values.len() == 2 {
            if let (Some(width), Some(height)) = (values[0].as_u64(), values[1].as_u64()) {
                object.insert(
                    "resolution".to_owned(),
                    serde_json::json!({"width": width, "height": height}),
                );
            }
        }
    }

    if let Some(Value::Object(grid)) = object.get_mut("grid") {
        rename_key(grid, "cols", "columns");
        rename_key(grid, "spacing", "gap");
        rename_key(grid, "outer_margin", "margin");
    }

    object.insert("version".to_owned(), Value::from(1));
}

fn rename_key(object: &mut Map<String, Value>, old_key: &str, new_key: &str) {
    if !object.contains_key(new_key) {
        if let Some(value) = object.remove(old_key) {
            object.insert(new_key.to_owned(), value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_unversioned_draft_config() {
        let value = serde_json::json!({
            "name": "旧方案",
            "resolution": [1920, 1080],
            "grid": {
                "cols": 10,
                "rows": 6,
                "spacing": 12,
                "outer_margin": 24
            }
        });

        let config = migrate_value(value).expect("draft config should migrate");

        assert_eq!(config.version, CURRENT_CONFIG_VERSION);
        assert_eq!(config.profile_name, "旧方案");
        assert_eq!(config.resolution.width, 1_920);
        assert_eq!(config.grid.columns, 10);
        assert_eq!(config.grid.gap, 12);
    }

    #[test]
    fn rejects_newer_config_version() {
        let value = serde_json::json!({"version": CURRENT_CONFIG_VERSION + 1});
        let error = migrate_value(value).expect_err("newer config should fail");

        assert!(matches!(error, ConfigError::UnsupportedVersion(_)));
    }
}

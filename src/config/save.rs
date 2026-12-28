use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use super::model::AppConfig;
use super::validate::validate_config;
use super::ConfigError;

pub fn save_to_path(config: &AppConfig, path: impl AsRef<Path>) -> Result<(), ConfigError> {
    validate_config(config)?;

    let path = path.as_ref();
    // Create a byte-for-byte rollback file on first write of an older profile.
    // An unreadable or newer file is never silently replaced.
    match fs::read(path) {
        Ok(bytes) => {
            let value: serde_json::Value = serde_json::from_slice(&bytes)?;
            let old = value
                .get("version")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0);
            let previous = super::migrate::migrate_value(value)?;
            validate_config(&previous)?;
            if old < u64::from(super::CURRENT_CONFIG_VERSION) {
                let backup = path.with_extension(format!("v{old}.bak"));
                if backup.try_exists().map_err(|source| ConfigError::Read {
                    path: backup.clone(),
                    source,
                })? {
                    let existing = fs::read(&backup).map_err(|source| ConfigError::Read {
                        path: backup.clone(),
                        source,
                    })?;
                    if existing != bytes {
                        let stamp = SystemTime::now()
                            .duration_since(UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_nanos();
                        write_atomic(&path.with_extension(format!("v{old}.{stamp}.bak")), &bytes)?;
                    }
                } else {
                    write_atomic(&backup, &bytes)?;
                }
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(source) => {
            return Err(ConfigError::Read {
                path: path.to_owned(),
                source,
            })
        }
    }
    write_atomic(path, &serde_json::to_vec_pretty(config)?)
}

pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), ConfigError> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|source| ConfigError::CreateDirectory {
        path: parent.to_path_buf(),
        source,
    })?;

    let temporary_path = temporary_path(path);
    let write_result = write_temporary_file(&temporary_path, bytes);
    if let Err(error) = write_result {
        let _ = fs::remove_file(&temporary_path);
        return Err(error);
    }

    if let Err(source) = atomic_replace(&temporary_path, path) {
        let _ = fs::remove_file(&temporary_path);
        return Err(ConfigError::AtomicReplace {
            path: path.to_path_buf(),
            source,
        });
    }

    Ok(())
}

pub fn export_json(config: &AppConfig, path: impl AsRef<Path>) -> Result<(), ConfigError> {
    save_to_path(config, path)
}

fn temporary_path(path: &Path) -> PathBuf {
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("dayframe-config.json");
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    let unique_name = format!(".{file_name}.{}.{}.tmp", std::process::id(), timestamp);
    path.with_file_name(unique_name)
}

fn write_temporary_file(path: &Path, bytes: &[u8]) -> Result<(), ConfigError> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|source| ConfigError::WriteTemporary {
            path: path.to_path_buf(),
            source,
        })?;
    file.write_all(bytes)
        .and_then(|_| file.sync_all())
        .map_err(|source| ConfigError::WriteTemporary {
            path: path.to_path_buf(),
            source,
        })
}

#[cfg(windows)]
fn atomic_replace(from: &Path, to: &Path) -> std::io::Result<()> {
    use std::iter;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{
        MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
    };

    // std::fs supports long Windows paths, while a raw MoveFileExW call
    // needs an extended-length path on machines with MAX_PATH enabled.
    // Resolve the existing directory only. The destination may not exist.
    let from = std::path::absolute(from)?;
    let to = std::path::absolute(to)?;
    let (from, to) = if from.as_os_str().encode_wide().count() >= 260
        || to.as_os_str().encode_wide().count() >= 260
    {
        let invalid = || std::io::Error::from(std::io::ErrorKind::InvalidInput);
        let directory = fs::canonicalize(to.parent().ok_or_else(invalid)?)?;
        (
            directory.join(from.file_name().ok_or_else(invalid)?),
            directory.join(to.file_name().ok_or_else(invalid)?),
        )
    } else {
        (from, to)
    };
    let from: Vec<u16> = from
        .as_os_str()
        .encode_wide()
        .chain(iter::once(0))
        .collect();
    let to: Vec<u16> = to.as_os_str().encode_wide().chain(iter::once(0)).collect();
    let result = unsafe {
        MoveFileExW(
            from.as_ptr(),
            to.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if result == 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(())
    }
}

#[cfg(not(windows))]
fn atomic_replace(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::rename(from, to)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::load::load_from_path;

    #[test]
    fn saves_and_reloads_json_atomically() {
        let directory =
            std::env::temp_dir().join(format!("dayframe-config-test-{}", std::process::id()));
        let path = directory.join("profile.json");
        let config = AppConfig::default();

        save_to_path(&config, &path).expect("config should save");
        let loaded = load_from_path(&path).expect("config should load");

        assert_eq!(loaded, config);
        assert!(path.exists());
        let _ = fs::remove_dir_all(directory);
    }

    #[cfg(windows)]
    #[test]
    fn replaces_template_files_beyond_legacy_windows_path_limit() {
        let root = std::env::temp_dir().join(format!("dayframe-long-{}", std::process::id()));
        let nested = root.join("a".repeat(100));
        let folder = nested.join("b".repeat(100));
        let path = folder.join(format!("{}.json", "f".repeat(64)));
        let mut cfg = AppConfig::default();
        save_to_path(&cfg, &path).unwrap();
        cfg.profile_name = "新模板".into();
        save_to_path(&cfg, &path).unwrap();
        assert_eq!(load_from_path(&path).unwrap(), cfg);
        fs::remove_file(path).unwrap();
        for dir in [folder, nested, root] {
            fs::remove_dir(dir).unwrap();
        }
    }

    #[test]
    fn rejects_invalid_config_before_writing() {
        let directory = std::env::temp_dir().join(format!(
            "dayframe-config-invalid-test-{}",
            std::process::id()
        ));
        let path = directory.join("profile.json");
        let mut config = AppConfig::default();
        config.grid.columns = 0;

        let error = save_to_path(&config, &path).expect_err("invalid config should fail");

        assert!(matches!(error, ConfigError::Validation(_)));
        assert!(!path.exists());
        let _ = fs::remove_dir_all(directory);
    }
}

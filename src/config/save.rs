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
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|source| ConfigError::CreateDirectory {
        path: parent.to_path_buf(),
        source,
    })?;

    let bytes = serde_json::to_vec_pretty(config)?;
    let temporary_path = temporary_path(path);
    let write_result = write_temporary_file(&temporary_path, &bytes);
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

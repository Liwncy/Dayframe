use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};

use directories::ProjectDirs;

/// Returns a writable directory for Dayframe's mutable data.
///
/// Normal Windows installations use the per-user Local AppData directory. A
/// restricted launcher can expose a virtual Local AppData path that child
/// processes cannot write to, so we verify the directory and fall back to a
/// local or temporary directory instead of surfacing ERROR_ACCESS_DENIED from
/// otherwise ordinary buttons.
pub fn app_data_dir() -> PathBuf {
    let mut candidates = Vec::new();
    if let Some(explicit) = std::env::var_os("DAYFRAME_DATA_DIR") {
        candidates.push(PathBuf::from(explicit));
    }
    if let Some(project_dirs) = ProjectDirs::from("com", "Dayframe", "Dayframe") {
        let directory = project_dirs.data_local_dir().to_path_buf();
        if !is_restricted_launcher_path(&directory) {
            candidates.push(directory);
        }
    }
    let temporary_directory = std::env::temp_dir().join("Dayframe");
    if !is_restricted_launcher_path(&temporary_directory) {
        candidates.push(temporary_directory);
    }
    if let Ok(current_directory) = std::env::current_dir() {
        candidates.push(current_directory.join(".dayframe"));
    }

    candidates
        .into_iter()
        .find(is_writable_directory)
        .unwrap_or_else(|| PathBuf::from(".dayframe"))
}

fn is_restricted_launcher_path(path: &Path) -> bool {
    path.to_string_lossy().contains("#!sandbox.")
}

fn is_writable_directory(path: &PathBuf) -> bool {
    if fs::create_dir_all(path).is_err() {
        return false;
    }

    for child in ["profiles", "output", "cache\\response", "logs"] {
        let directory = path.join(child);
        if fs::create_dir_all(&directory).is_err() {
            return false;
        }
        let probe = directory.join(format!(".write-test-{}", std::process::id()));
        match OpenOptions::new().write(true).create_new(true).open(&probe) {
            Ok(_) => {
                let _ = fs::remove_file(probe);
            }
            Err(_) => return false,
        }
    }
    true
}

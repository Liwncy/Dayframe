use std::path::{Path, PathBuf};

use crate::config::{
    default_profile_path, load::load_if_present, load_from_path, profile_path, save_to_path,
    AppConfig, ConfigError,
};

pub use crate::config::{
    AreaConfig, AreaRect, GridConfig, Resolution, ScheduleSettings, SourceConfig, SourceKind,
};

/// Short-lived state owned by the editor UI.
#[derive(Debug, Clone)]
pub struct EditorState {
    pub selected_area: Option<String>,
    pub show_grid: bool,
    pub status_message: String,
}

impl Default for EditorState {
    fn default() -> Self {
        Self {
            selected_area: None,
            show_grid: true,
            status_message: "就绪".to_owned(),
        }
    }
}

/// State associated with background work and diagnostics.
#[derive(Debug, Default, Clone)]
pub struct RuntimeState {
    pub is_generating: bool,
    pub last_error: Option<String>,
}

/// State for the loaded profile and pending edits.
#[derive(Debug, Clone, Default)]
pub struct ConfigState {
    pub profile: AppConfig,
    pub is_dirty: bool,
    /// The configured file was missing at startup and has not been saved yet.
    pub is_new: bool,
    pub path: Option<PathBuf>,
}

impl ConfigState {
    pub fn load_from_path(path: impl AsRef<Path>) -> Result<Self, ConfigError> {
        let path = path.as_ref();
        Ok(Self {
            profile: load_from_path(path)?,
            is_dirty: false,
            is_new: false,
            path: Some(path.to_path_buf()),
        })
    }

    pub fn load_or_default(path: impl AsRef<Path>) -> Result<Self, ConfigError> {
        let path = path.as_ref();
        let profile = load_if_present(path)?;
        Ok(Self {
            is_new: profile.is_none(),
            profile: profile.unwrap_or_default(),
            is_dirty: false,
            path: Some(path.to_path_buf()),
        })
    }

    pub fn load_default() -> Result<Self, ConfigError> {
        Self::load_or_default(default_profile_path())
    }

    pub fn load_profile(profile: &str) -> Result<Self, ConfigError> {
        Self::load_or_default(profile_path(profile))
    }

    pub fn save(&mut self) -> Result<(), ConfigError> {
        let path = self.path.clone().ok_or(ConfigError::NoProfilePath)?;
        self.save_to_path(path)
    }

    pub fn save_to_path(&mut self, path: impl AsRef<Path>) -> Result<(), ConfigError> {
        let path = path.as_ref();
        save_to_path(&self.profile, path)?;
        self.is_dirty = false;
        self.is_new = false;
        self.path = Some(path.to_path_buf());
        Ok(())
    }

    pub fn mark_dirty(&mut self) {
        self.is_dirty = true;
    }
}

/// Top-level application state shared by the UI and future background tasks.
#[derive(Debug, Default, Clone)]
pub struct AppState {
    pub config: ConfigState,
    pub editor: EditorState,
    pub runtime: RuntimeState,
}

impl AppState {
    pub fn load_default() -> Result<Self, ConfigError> {
        Self::load_profile("default")
    }

    pub fn load_profile(profile: &str) -> Result<Self, ConfigError> {
        Ok(Self {
            config: ConfigState::load_profile(profile)?,
            ..Self::default()
        })
    }

    pub fn reset_to_defaults(&mut self) {
        let profile_path = self.config.path.clone();
        self.config = ConfigState::default();
        self.config.path = profile_path;
        self.editor = EditorState::default();
        self.runtime = RuntimeState::default();
    }

    pub fn set_status(&mut self, message: impl Into<String>) {
        self.editor.status_message = message.into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_state_has_expected_canvas() {
        let state = AppState::default();

        assert_eq!(state.config.profile.resolution.width, 2_560);
        assert_eq!(state.config.profile.resolution.height, 1_440);
        assert!(!state.config.is_dirty);
        assert!(state.editor.show_grid);
    }

    #[test]
    fn reset_clears_runtime_and_editor_state() {
        let mut state = AppState::default();
        state.config.is_dirty = true;
        state.editor.selected_area = Some("weather".to_owned());
        state.runtime.is_generating = true;

        state.reset_to_defaults();

        assert!(!state.config.is_dirty);
        assert!(state.editor.selected_area.is_none());
        assert!(!state.runtime.is_generating);
    }
}

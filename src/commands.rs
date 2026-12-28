use anyhow::{Context, Result};

use crate::config::validate_config;
use crate::data::weather;
use crate::render::{default_output_path, render_to_path, RenderModel};
use crate::state::AppState;
use crate::windows::wallpaper::{WallpaperManager, WallpaperMode};

pub fn generate_and_set_wallpaper(profile: &str) -> Result<()> {
    if profile.trim().is_empty()
        || profile.contains('/')
        || profile.contains('\\')
        || profile.contains("..")
    {
        anyhow::bail!("invalid profile name");
    }
    let state = AppState::load_profile(profile).context("load profile")?;
    validate_config(&state.config.profile).context("validate profile")?;
    let mut model = RenderModel::from_config(&state.config.profile);
    model.weather = weather::load(&weather::locations(&state.config.profile), false);
    model.api = crate::data::api::scheduled(&state.config.profile);
    let output = render_to_path(&model, default_output_path()).context("render wallpaper")?;
    WallpaperManager
        .set_wallpaper(&output, WallpaperMode::Fill)
        .context("set Windows wallpaper")?;
    Ok(())
}

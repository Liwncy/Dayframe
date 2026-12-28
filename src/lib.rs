pub mod app;
pub mod commands;
pub mod config;
pub mod data;
pub mod layout;
pub mod logging;
pub mod paths;
pub mod render;
pub mod state;
pub mod ui;
pub mod windows;

/// Starts the Dayframe editor window.
pub fn run() -> eframe::Result<()> {
    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title("Dayframe")
        .with_inner_size([1_320.0, 790.0])
        .with_min_inner_size([800.0, 600.0]);
    if let Some(icon) = window_icon() {
        viewport = viewport.with_icon(icon);
    }

    let native_options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    let initial_state = match state::AppState::load_default() {
        Ok(state) => state,
        Err(error) => {
            tracing::error!(%error, "failed to load the default profile, using defaults");
            let mut state = state::AppState::default();
            // Keep the unreadable file intact even if the user presses Ctrl+S.
            state.config.mark_dirty();
            state.runtime.last_error = Some(error.to_string());
            state.set_status(format!("方案读取失败，已暂停保存以保护原文件。{error}"));
            state
        }
    };

    eframe::run_native(
        "Dayframe",
        native_options,
        Box::new(move |creation_context| {
            Ok(Box::new(app::DayframeApp::new(
                creation_context,
                initial_state,
            )))
        }),
    )
}

fn window_icon() -> Option<eframe::egui::IconData> {
    let image = image::load_from_memory(include_bytes!("../assets/dayframe-icon.png"))
        .ok()?
        .into_rgba8();
    let (width, height) = image.dimensions();
    Some(eframe::egui::IconData {
        rgba: image.into_raw(),
        width,
        height,
    })
}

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
    let native_options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Dayframe")
            .with_inner_size([1_200.0, 800.0])
            .with_min_inner_size([800.0, 600.0]),
        ..Default::default()
    };

    let initial_state = match state::AppState::load_default() {
        Ok(state) => state,
        Err(error) => {
            tracing::error!(%error, "failed to load the default profile, using defaults");
            let mut state = state::AppState::default();
            state.config.path = Some(config::default_profile_path());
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

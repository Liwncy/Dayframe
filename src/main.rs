#![cfg_attr(windows, windows_subsystem = "windows")]

fn main() {
    let _logging_guard = match dayframe::logging::initialize() {
        Ok(guard) => Some(guard),
        Err(error) => {
            eprintln!("failed to initialize logging: {error:#}");
            None
        }
    };

    let arguments: Vec<String> = std::env::args().collect();
    if arguments.get(1).map(String::as_str) == Some("generate") {
        let profile = arguments
            .windows(2)
            .find(|pair| pair[0] == "--profile")
            .map(|pair| pair[1].as_str())
            .unwrap_or("default");
        if let Err(error) = dayframe::commands::generate_and_set_wallpaper(profile) {
            tracing::error!(%error, "background wallpaper generation failed");
            eprintln!("background wallpaper generation failed: {error:#}");
            std::process::exit(1);
        }
        return;
    }

    tracing::info!(version = env!("CARGO_PKG_VERSION"), "starting Dayframe");

    if let Err(error) = dayframe::run() {
        tracing::error!(%error, "Dayframe exited with an error");
        eprintln!("Dayframe exited with an error: {error}");
        std::process::exit(1);
    }
}

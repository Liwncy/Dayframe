use std::path::{Path, PathBuf};

use super::{explain_access_denied, WindowsIntegrationError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WallpaperMode {
    Fill,
    Fit,
    Stretch,
    Tile,
    Center,
    Span,
}

impl WallpaperMode {
    fn registry_values(self) -> (&'static str, &'static str) {
        match self {
            Self::Fill => ("10", "0"),
            Self::Fit => ("6", "0"),
            Self::Stretch => ("2", "0"),
            Self::Tile => ("0", "1"),
            Self::Center => ("0", "0"),
            Self::Span => ("22", "0"),
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct WallpaperManager;

impl WallpaperManager {
    pub fn set_wallpaper(
        &self,
        path: impl AsRef<Path>,
        mode: WallpaperMode,
    ) -> Result<PathBuf, WindowsIntegrationError> {
        let path = path.as_ref();
        if !path.is_file() {
            return Err(WindowsIntegrationError::Io {
                path: path.to_path_buf(),
                source: std::io::Error::new(std::io::ErrorKind::NotFound, "壁纸文件不存在"),
            });
        }

        #[cfg(windows)]
        {
            set_display_mode(mode)?;
            set_wallpaper_api(path)?;
            Ok(path.to_path_buf())
        }

        #[cfg(not(windows))]
        {
            let _ = mode;
            Err(WindowsIntegrationError::UnsupportedPlatform)
        }
    }
}

#[cfg(windows)]
fn set_wallpaper_api(path: &Path) -> Result<(), WindowsIntegrationError> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SPI_SETDESKWALLPAPER,
    };

    let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    wide.push(0);
    let result = unsafe {
        SystemParametersInfoW(
            SPI_SETDESKWALLPAPER,
            0,
            wide.as_mut_ptr().cast(),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        )
    };
    if result == 0 {
        let code = std::io::Error::last_os_error()
            .raw_os_error()
            .unwrap_or_default() as u32;
        let operation = if code == 5 {
            "SystemParametersInfoW(SPI_SETDESKWALLPAPER)，当前进程权限不足".to_owned()
        } else {
            "SystemParametersInfoW(SPI_SETDESKWALLPAPER)".to_owned()
        };
        Err(WindowsIntegrationError::Api { operation, code })
    } else {
        Ok(())
    }
}

#[cfg(windows)]
fn set_display_mode(mode: WallpaperMode) -> Result<(), WindowsIntegrationError> {
    let (style, tile) = mode.registry_values();
    for (name, value) in [("WallpaperStyle", style), ("TileWallpaper", tile)] {
        let output = std::process::Command::new("reg")
            .args([
                "add",
                r"HKCU\Control Panel\Desktop",
                "/v",
                name,
                "/t",
                "REG_SZ",
                "/d",
                value,
                "/f",
            ])
            .output()
            .map_err(|source| WindowsIntegrationError::Io {
                path: PathBuf::from("reg.exe"),
                source,
            })?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
            if stderr.to_ascii_lowercase().contains("access is denied")
                || stderr.contains("拒绝访问")
            {
                tracing::warn!(name, "could not update wallpaper display mode, continuing");
                continue;
            }
            return Err(WindowsIntegrationError::Command {
                program: "reg.exe".to_owned(),
                code: output.status.code(),
                stderr: explain_access_denied(stderr),
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_modes_have_windows_registry_values() {
        assert_eq!(WallpaperMode::Fill.registry_values(), ("10", "0"));
        assert_eq!(WallpaperMode::Tile.registry_values(), ("0", "1"));
        assert_eq!(WallpaperMode::Span.registry_values(), ("22", "0"));
    }
}

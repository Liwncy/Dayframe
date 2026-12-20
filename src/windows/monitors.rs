use super::WindowsIntegrationError;

#[derive(Debug, Clone, PartialEq)]
pub struct MonitorInfo {
    pub id: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub work_x: i32,
    pub work_y: i32,
    pub work_width: u32,
    pub work_height: u32,
    pub dpi_scale: f32,
    pub primary: bool,
}

/// Returns the bounding rectangle of a monitor layout.
///
/// Coordinates may be negative when a display is positioned to the left or
/// above the primary monitor. The returned tuple is `(x, y, width, height)`.
pub fn combined_bounds(monitors: &[MonitorInfo]) -> Option<(i32, i32, u32, u32)> {
    let first = monitors.first()?;
    let mut left = i64::from(first.x);
    let mut top = i64::from(first.y);
    let mut right = left + i64::from(first.width);
    let mut bottom = top + i64::from(first.height);

    for monitor in &monitors[1..] {
        let monitor_left = i64::from(monitor.x);
        let monitor_top = i64::from(monitor.y);
        left = left.min(monitor_left);
        top = top.min(monitor_top);
        right = right.max(monitor_left + i64::from(monitor.width));
        bottom = bottom.max(monitor_top + i64::from(monitor.height));
    }

    let width = u32::try_from((right - left).max(0)).unwrap_or(u32::MAX);
    let height = u32::try_from((bottom - top).max(0)).unwrap_or(u32::MAX);
    Some((left as i32, top as i32, width, height))
}

pub fn detect_monitors() -> Result<Vec<MonitorInfo>, WindowsIntegrationError> {
    #[cfg(windows)]
    {
        detect_primary_monitor().map(|monitor| vec![monitor])
    }

    #[cfg(not(windows))]
    {
        Err(WindowsIntegrationError::UnsupportedPlatform)
    }
}

#[cfg(windows)]
fn detect_primary_monitor() -> Result<MonitorInfo, WindowsIntegrationError> {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::HiDpi::GetDpiForSystem;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, SystemParametersInfoW, SM_CXSCREEN, SM_CYSCREEN, SM_XVIRTUALSCREEN,
        SM_YVIRTUALSCREEN, SPI_GETWORKAREA,
    };

    let width = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let height = unsafe { GetSystemMetrics(SM_CYSCREEN) };
    if width <= 0 || height <= 0 {
        return Err(WindowsIntegrationError::Api {
            operation: "GetSystemMetrics".to_owned(),
            code: std::io::Error::last_os_error()
                .raw_os_error()
                .unwrap_or_default() as u32,
        });
    }

    let mut work_area = RECT {
        left: 0,
        top: 0,
        right: width,
        bottom: height,
    };
    let result = unsafe {
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut work_area as *mut RECT).cast(), 0)
    };
    if result == 0 {
        return Err(WindowsIntegrationError::Api {
            operation: "SystemParametersInfoW(SPI_GETWORKAREA)".to_owned(),
            code: std::io::Error::last_os_error()
                .raw_os_error()
                .unwrap_or_default() as u32,
        });
    }

    let dpi = unsafe { GetDpiForSystem() };
    Ok(MonitorInfo {
        id: "primary".to_owned(),
        x: unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) },
        y: unsafe { GetSystemMetrics(SM_YVIRTUALSCREEN) },
        width: width as u32,
        height: height as u32,
        work_x: work_area.left,
        work_y: work_area.top,
        work_width: (work_area.right - work_area.left).max(0) as u32,
        work_height: (work_area.bottom - work_area.top).max(0) as u32,
        dpi_scale: if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 },
        primary: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monitor(id: &str, x: i32, y: i32, width: u32, height: u32) -> MonitorInfo {
        MonitorInfo {
            id: id.to_owned(),
            x,
            y,
            width,
            height,
            work_x: x,
            work_y: y,
            work_width: width,
            work_height: height,
            dpi_scale: 1.0,
            primary: id == "primary",
        }
    }

    #[test]
    fn combines_adjacent_monitors_with_negative_coordinates() {
        let monitors = [
            monitor("left", -1_920, 0, 1_920, 1_080),
            monitor("primary", 0, 0, 2_560, 1_440),
            monitor("above", 0, -900, 1_280, 900),
        ];

        assert_eq!(
            combined_bounds(&monitors),
            Some((-1_920, -900, 4_480, 2_340))
        );
    }

    #[test]
    fn empty_monitor_layout_has_no_bounds() {
        assert_eq!(combined_bounds(&[]), None);
    }
}

use dayframe::windows::{combined_bounds, detect_monitors, MonitorInfo};

#[test]
fn synthetic_multi_screen_layout_has_expected_virtual_bounds() {
    let monitors = [
        MonitorInfo {
            id: "left".to_owned(),
            x: -1_920,
            y: 0,
            width: 1_920,
            height: 1_080,
            work_x: -1_920,
            work_y: 0,
            work_width: 1_920,
            work_height: 1_040,
            dpi_scale: 1.0,
            primary: false,
        },
        MonitorInfo {
            id: "primary".to_owned(),
            x: 0,
            y: 0,
            width: 2_560,
            height: 1_440,
            work_x: 0,
            work_y: 0,
            work_width: 2_560,
            work_height: 1_400,
            dpi_scale: 1.25,
            primary: true,
        },
    ];

    assert_eq!(combined_bounds(&monitors), Some((-1_920, 0, 4_480, 1_440)));
}

#[cfg(windows)]
#[test]
fn windows_can_query_at_least_one_monitor() {
    let monitors = detect_monitors().expect("Windows monitor query should succeed");
    assert!(!monitors.is_empty());
    assert!(monitors.iter().any(|monitor| monitor.primary));
}

#[cfg(not(windows))]
#[test]
fn non_windows_build_keeps_platform_guard() {
    assert!(matches!(
        detect_monitors(),
        Err(dayframe::windows::WindowsIntegrationError::UnsupportedPlatform)
    ));
}

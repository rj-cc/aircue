use ceremony::display::{list_monitors, parse_xrandr};

#[test]
fn list_monitors_returns_at_least_one_display() {
    let monitors = list_monitors();
    assert!(!monitors.is_empty(), "expected at least one display");
    assert!(monitors.iter().any(|m| m.primary), "expected a primary display");
    assert!(monitors[0].width > 0.0 && monitors[0].height > 0.0);
}

#[test]
fn parse_xrandr_detects_dual_displays() {
    let sample = "Screen 0: minimum 320 x 200, current 3840 x 1080\neDP-1 connected primary 1920x1080+0+0 (normal left) 344mm x 194mm\n   1920x1080     60.00*+\nHDMI-1 connected 1920x1080+1920+0 (normal left) 527mm x 296mm\n   1920x1080     60.00*+\nDP-1 disconnected\n";
    let monitors = parse_xrandr(sample);
    assert_eq!(monitors.len(), 2);
    assert_eq!(monitors[0].name, "eDP-1");
    assert!(monitors[0].primary);
    assert_eq!(monitors[1].name, "HDMI-1");
    assert!(!monitors[1].primary);
    assert_eq!(monitors[1].x, 1920.0);
    assert_eq!(monitors[1].width, 1920.0);
}

//! Display monitor enumeration for external presentation output.
//!
//! Uses Win32 EnumDisplayMonitors on Windows and xrandr on Linux, with a safe
//! single-monitor fallback when headless or when no display query tool exists.

#[derive(Debug, Clone, PartialEq)]
pub struct MonitorInfo {
    pub index: usize,
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub primary: bool,
}

impl MonitorInfo {
    pub fn label(&self) -> String {
        let tag = if self.primary { " (Primary)" } else { "" };
        format!(
            "{}: {} — {}x{}{}",
            self.index + 1,
            self.name,
            self.width.round() as i32,
            self.height.round() as i32,
            tag
        )
    }
}

pub fn list_monitors() -> Vec<MonitorInfo> {
    #[cfg(windows)]
    let found = list_monitors_windows();

    #[cfg(not(windows))]
    let found = list_monitors_linux();

    if found.is_empty() {
        vec![MonitorInfo {
            index: 0,
            name: "Primary display".into(),
            x: 0.0,
            y: 0.0,
            width: 1280.0,
            height: 720.0,
            primary: true,
        }]
    } else {
        found
    }
}

#[cfg(not(windows))]
fn list_monitors_linux() -> Vec<MonitorInfo> {
    let Ok(output) = std::process::Command::new("xrandr").arg("--query").output() else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&output.stdout);
    parse_xrandr(&text)
}

pub fn parse_xrandr(text: &str) -> Vec<MonitorInfo> {
    let mut monitors = Vec::new();
    for line in text.lines() {
        if !line.contains(" connected") {
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.is_empty() {
            continue;
        }
        let name = parts[0].to_string();
        let primary = parts.iter().any(|p| *p == "primary");
        let geom = parts.iter().find(|p| {
            let s = **p;
            s.contains('x') && s.contains('+') && s.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false)
        });
        if let Some(geom) = geom {
            if let Some((w, h, x, y)) = parse_geometry(geom) {
                let index = monitors.len();
                monitors.push(MonitorInfo {
                    index,
                    name,
                    x,
                    y,
                    width: w,
                    height: h,
                    primary,
                });
            }
        }
    }
    if !monitors.is_empty() && !monitors.iter().any(|m| m.primary) {
        monitors[0].primary = true;
    }
    monitors
}

fn parse_geometry(geom: &str) -> Option<(f32, f32, f32, f32)> {
    // Format: WxH+X+Y (e.g. 1920x1080+1920+0)
    let mut plus_split = geom.split('+');
    let wh = plus_split.next()?;
    let x: f32 = plus_split.next()?.parse().ok()?;
    let y: f32 = plus_split.next()?.parse().ok()?;
    let mut x_split = wh.split('x');
    let w: f32 = x_split.next()?.parse().ok()?;
    let h: f32 = x_split.next()?.parse().ok()?;
    if w > 0.0 && h > 0.0 {
        Some((w, h, x, y))
    } else {
        None
    }
}

#[cfg(windows)]
fn list_monitors_windows() -> Vec<MonitorInfo> {
    use std::ffi::c_void;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[repr(C)]
    struct MonitorInfoExW {
        cb_size: u32,
        rc_monitor: Rect,
        rc_work: Rect,
        dw_flags: u32,
        sz_device: [u16; 32],
    }

    const MONITORINFOF_PRIMARY: u32 = 1;

    extern "system" {
        fn EnumDisplayMonitors(
            hdc: *mut c_void,
            lprc_clip: *const Rect,
            lpfn_enum: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut Rect, isize) -> i32,
            dw_data: isize,
        ) -> i32;
        fn GetMonitorInfoW(hmonitor: *mut c_void, lpmi: *mut MonitorInfoExW) -> i32;
    }

    unsafe extern "system" fn callback(
        hmonitor: *mut c_void,
        _hdc: *mut c_void,
        _rect: *mut Rect,
        data: isize,
    ) -> i32 {
        let out = &mut *(data as *mut Vec<MonitorInfo>);
        let mut info = MonitorInfoExW {
            cb_size: std::mem::size_of::<MonitorInfoExW>() as u32,
            rc_monitor: Rect { left: 0, top: 0, right: 0, bottom: 0 },
            rc_work: Rect { left: 0, top: 0, right: 0, bottom: 0 },
            dw_flags: 0,
            sz_device: [0; 32],
        };
        if GetMonitorInfoW(hmonitor, &mut info) != 0 {
            let end = info.sz_device.iter().position(|c| *c == 0).unwrap_or(32);
            let raw_name = String::from_utf16_lossy(&info.sz_device[..end]);
            let name = raw_name.trim_start_matches(r#"\\.\"#).to_string();
            let index = out.len();
            out.push(MonitorInfo {
                index,
                name: if name.is_empty() { format!("Display {}", index + 1) } else { name },
                x: info.rc_monitor.left as f32,
                y: info.rc_monitor.top as f32,
                width: (info.rc_monitor.right - info.rc_monitor.left).max(1) as f32,
                height: (info.rc_monitor.bottom - info.rc_monitor.top).max(1) as f32,
                primary: (info.dw_flags & MONITORINFOF_PRIMARY) != 0,
            });
        }
        1
    }

    let mut monitors: Vec<MonitorInfo> = Vec::new();
    unsafe {
        EnumDisplayMonitors(
            std::ptr::null_mut(),
            std::ptr::null(),
            callback,
            (&mut monitors as *mut Vec<MonitorInfo>) as isize,
        );
    }
    monitors
}

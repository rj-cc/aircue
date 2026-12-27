//! Local video playback through libmpv.
//!
//! libmpv is loaded at runtime so the Windows build does not need an import
//! library, and so the DLL can sit beside Aircue.exe.
//! Frames come from the software render API, which later lets the compositor
//! blend video with slides instead of embedding a separate mpv window.

use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use libloading::Library;

const MPV_FORMAT_FLAG: c_int = 3;
const MPV_FORMAT_DOUBLE: c_int = 5;
const MPV_EVENT_NONE: c_int = 0;
const MPV_EVENT_END_FILE: c_int = 7;
const MPV_END_FILE_REASON_EOF: c_int = 0;
const MPV_END_FILE_REASON_ERROR: c_int = 4;
const MPV_RENDER_PARAM_API_TYPE: c_int = 1;
const MPV_RENDER_PARAM_SW_SIZE: c_int = 17;
const MPV_RENDER_PARAM_SW_FORMAT: c_int = 18;
const MPV_RENDER_PARAM_SW_STRIDE: c_int = 19;
const MPV_RENDER_PARAM_SW_POINTER: c_int = 20;

#[repr(C)]
struct MpvEvent {
    event_id: c_int,
    error: c_int,
    reply_userdata: u64,
    data: *mut c_void,
}

#[repr(C)]
struct MpvEventEndFile {
    reason: c_int,
    error: c_int,
}

#[repr(C)]
struct MpvRenderParam {
    type_: c_int,
    data: *mut c_void,
}

struct Api {
    _lib: Library,
    create: unsafe extern "C" fn() -> *mut c_void,
    initialize: unsafe extern "C" fn(*mut c_void) -> c_int,
    terminate_destroy: unsafe extern "C" fn(*mut c_void),
    set_option_string: unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char) -> c_int,
    command: unsafe extern "C" fn(*mut c_void, *const *const c_char) -> c_int,
    set_property: unsafe extern "C" fn(*mut c_void, *const c_char, c_int, *mut c_void) -> c_int,
    get_property: unsafe extern "C" fn(*mut c_void, *const c_char, c_int, *mut c_void) -> c_int,
    wait_event: unsafe extern "C" fn(*mut c_void, f64) -> *mut MpvEvent,
    error_string: unsafe extern "C" fn(c_int) -> *const c_char,
    render_context_create:
        unsafe extern "C" fn(*mut *mut c_void, *mut c_void, *mut MpvRenderParam) -> c_int,
    render_context_render: unsafe extern "C" fn(*mut c_void, *mut MpvRenderParam) -> c_int,
    render_context_free: unsafe extern "C" fn(*mut c_void),
}

static API: OnceLock<Result<Api, String>> = OnceLock::new();

fn library_candidates() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            #[cfg(windows)]
            paths.push(dir.join("libmpv-2.dll"));
            #[cfg(not(windows))]
            paths.push(dir.join("libmpv.so.2"));
        }
    }
    #[cfg(windows)]
    paths.push(PathBuf::from("libmpv-2.dll"));
    #[cfg(not(windows))]
    {
        paths.push(PathBuf::from("libmpv.so.2"));
        paths.push(PathBuf::from("libmpv.so"));
    }
    paths
}

unsafe fn sym<T: Copy>(lib: &Library, name: &[u8]) -> Result<T, String> {
    lib.get::<T>(name)
        .map(|s| *s)
        .map_err(|e| format!("libmpv is missing {}: {e}", String::from_utf8_lossy(name)))
}

fn load_api() -> Result<Api, String> {
    let mut errors = Vec::new();
    let mut lib = None;
    for candidate in library_candidates() {
        match unsafe { Library::new(&candidate) } {
            Ok(loaded) => {
                lib = Some(loaded);
                break;
            }
            Err(err) => errors.push(format!("{}: {err}", candidate.display())),
        }
    }
    let lib = lib.ok_or_else(|| {
        format!(
            "Could not load libmpv. Put libmpv next to the application. {}",
            errors.join("; ")
        )
    })?;

    unsafe {
        Ok(Api {
            create: sym(&lib, b"mpv_create\0")?,
            initialize: sym(&lib, b"mpv_initialize\0")?,
            terminate_destroy: sym(&lib, b"mpv_terminate_destroy\0")?,
            set_option_string: sym(&lib, b"mpv_set_option_string\0")?,
            command: sym(&lib, b"mpv_command\0")?,
            set_property: sym(&lib, b"mpv_set_property\0")?,
            get_property: sym(&lib, b"mpv_get_property\0")?,
            wait_event: sym(&lib, b"mpv_wait_event\0")?,
            error_string: sym(&lib, b"mpv_error_string\0")?,
            render_context_create: sym(&lib, b"mpv_render_context_create\0")?,
            render_context_render: sym(&lib, b"mpv_render_context_render\0")?,
            render_context_free: sym(&lib, b"mpv_render_context_free\0")?,
            _lib: lib,
        })
    }
}

fn api() -> Result<&'static Api, String> {
    match API.get_or_init(load_api) {
        Ok(api) => Ok(api),
        Err(err) => Err(err.clone()),
    }
}

fn set_c_numeric_locale() {
    #[cfg(windows)]
    const LC_ALL: c_int = 0;
    #[cfg(not(windows))]
    const LC_ALL: c_int = 6;
    unsafe {
        extern "C" {
            fn setlocale(category: c_int, locale: *const c_char) -> *mut c_char;
        }
        let c = CString::new("C").unwrap();
        setlocale(LC_ALL, c.as_ptr());
    }
}

fn err_text(api: &Api, code: c_int) -> String {
    unsafe {
        let ptr = (api.error_string)(code);
        if ptr.is_null() {
            format!("mpv error {code}")
        } else {
            CStr::from_ptr(ptr).to_string_lossy().into_owned()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackState {
    Empty,
    Playing,
    Paused,
    Stopped,
    Ended,
}

#[derive(Debug, Clone)]
pub struct VideoFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

pub struct VideoPlayer {
    mpv: *mut c_void,
    render: *mut c_void,
    path: Option<PathBuf>,
    state: PlaybackState,
    ended: bool,
    last_error: Option<String>,
    volume: f64,
}

unsafe impl Send for VideoPlayer {}

impl VideoPlayer {
    pub fn new() -> Result<Self, String> {
        set_c_numeric_locale();
        let api = api()?;
        unsafe {
            let mpv = (api.create)();
            if mpv.is_null() {
                return Err("mpv_create failed".into());
            }
            for (key, value) in [
                ("vo", "libmpv"),
                ("idle", "yes"),
                ("keep-open", "yes"),
                ("osc", "no"),
                ("input-default-bindings", "no"),
                ("input-vo-keyboard", "no"),
                ("terminal", "no"),
                ("audio-display", "no"),
            ] {
                let k = CString::new(key).unwrap();
                let v = CString::new(value).unwrap();
                let rc = (api.set_option_string)(mpv, k.as_ptr(), v.as_ptr());
                if rc < 0 {
                    let msg = err_text(api, rc);
                    (api.terminate_destroy)(mpv);
                    return Err(format!("Could not set {key}: {msg}"));
                }
            }
            let rc = (api.initialize)(mpv);
            if rc < 0 {
                let msg = err_text(api, rc);
                (api.terminate_destroy)(mpv);
                return Err(format!("mpv_initialize failed: {msg}"));
            }

            let mut render: *mut c_void = ptr::null_mut();
            let api_type = CString::new("sw").unwrap();
            let mut params = [
                MpvRenderParam {
                    type_: MPV_RENDER_PARAM_API_TYPE,
                    data: api_type.as_ptr() as *mut c_void,
                },
                MpvRenderParam {
                    type_: 0,
                    data: ptr::null_mut(),
                },
            ];
            let rc = (api.render_context_create)(&mut render, mpv, params.as_mut_ptr());
            if rc < 0 {
                let msg = err_text(api, rc);
                (api.terminate_destroy)(mpv);
                return Err(format!("Could not create the video renderer: {msg}"));
            }

            Ok(Self {
                mpv,
                render,
                path: None,
                state: PlaybackState::Empty,
                ended: false,
                last_error: None,
                volume: 100.0,
            })
        }
    }

    pub fn load_paused(&mut self, path: &Path) -> Result<(), String> {
        if !path.is_file() {
            return Err(format!("File not found: {}", path.display()));
        }
        let path_str = path
            .to_str()
            .ok_or_else(|| "The file path is not valid UTF-8".to_string())?;
        self.set_flag("pause", true)?;
        self.command(&["loadfile", path_str, "replace"])?;
        self.path = Some(path.to_path_buf());
        self.state = PlaybackState::Paused;
        self.ended = false;
        self.last_error = None;
        Ok(())
    }

    pub fn has_video_frame(&self) -> bool {
        self.get_flag("vo-configured") == Some(true) || self.get_double("time-pos").is_some()
    }

    pub fn load(&mut self, path: &Path) -> Result<(), String> {
        if !path.is_file() {
            return Err(format!("File not found: {}", path.display()));
        }
        let path_str = path
            .to_str()
            .ok_or_else(|| "The file path is not valid UTF-8".to_string())?;
        self.command(&["loadfile", path_str, "replace"])?;
        self.set_flag("pause", false)?;
        self.path = Some(path.to_path_buf());
        self.state = PlaybackState::Playing;
        self.ended = false;
        self.last_error = None;
        Ok(())
    }

    pub fn play(&mut self) -> Result<(), String> {
        if self.path.is_none() {
            return Err("No video is loaded".into());
        }
        if self.state == PlaybackState::Ended || self.state == PlaybackState::Stopped {
            if let Some(path) = self.path.clone() {
                return self.load(&path);
            }
        }
        self.set_flag("pause", false)?;
        self.state = PlaybackState::Playing;
        Ok(())
    }

    pub fn pause(&mut self) -> Result<(), String> {
        if self.path.is_none() || matches!(self.state, PlaybackState::Stopped | PlaybackState::Empty) {
            return Err("No video is playing".into());
        }
        self.set_flag("pause", true)?;
        self.state = PlaybackState::Paused;
        Ok(())
    }

    pub fn toggle_pause(&mut self) -> Result<(), String> {
        match self.state {
            PlaybackState::Playing => self.pause(),
            PlaybackState::Paused | PlaybackState::Ended | PlaybackState::Stopped => self.play(),
            PlaybackState::Empty => Err("No video is loaded".into()),
        }
    }

    pub fn stop(&mut self) -> Result<(), String> {
        if self.path.is_none() {
            return Ok(());
        }
        self.command(&["stop"])?;
        self.state = PlaybackState::Stopped;
        self.ended = false;
        Ok(())
    }

    pub fn seek(&mut self, seconds: f64) -> Result<(), String> {
        if self.path.is_none() {
            return Err("No video is loaded".into());
        }
        if matches!(self.state, PlaybackState::Stopped | PlaybackState::Ended) {
            if let Some(path) = self.path.clone() {
                self.load(&path)?;
                self.pause()?;
            }
        }
        let target = seconds.max(0.0);
        let text = format!("{target:.3}");
        self.command(&["seek", &text, "absolute"])?;
        Ok(())
    }

    pub fn set_volume(&mut self, volume: f64) -> Result<(), String> {
        let volume = volume.clamp(0.0, 100.0);
        let mut value = volume;
        self.set_property_double("volume", &mut value)?;
        self.volume = volume;
        Ok(())
    }

    pub fn volume(&self) -> f64 {
        self.volume
    }

    pub fn position(&self) -> f64 {
        self.get_double("time-pos").unwrap_or(0.0).max(0.0)
    }

    pub fn duration(&self) -> f64 {
        self.get_double("duration").unwrap_or(0.0).max(0.0)
    }

    pub fn state(&self) -> PlaybackState {
        self.state
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn take_ended(&mut self) -> bool {
        let ended = self.ended;
        self.ended = false;
        ended
    }

    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    pub fn poll(&mut self) {
        let Ok(api) = api() else { return };
        if self.state == PlaybackState::Playing && self.get_flag("eof-reached") == Some(true) {
            self.state = PlaybackState::Ended;
            self.ended = true;
        }
        loop {
            let event = unsafe { (api.wait_event)(self.mpv, 0.0) };
            if event.is_null() {
                break;
            }
            let event = unsafe { &*event };
            if event.event_id == MPV_EVENT_NONE {
                break;
            }
            if event.event_id == MPV_EVENT_END_FILE && !event.data.is_null() {
                let end = unsafe { &*(event.data as *const MpvEventEndFile) };
                if end.reason == MPV_END_FILE_REASON_EOF {
                    self.state = PlaybackState::Ended;
                    self.ended = true;
                } else if end.reason == MPV_END_FILE_REASON_ERROR {
                    self.state = PlaybackState::Stopped;
                    self.last_error = Some(err_text(api, end.error));
                }
            }
        }
    }

    pub fn render_frame(&mut self, width: u32, height: u32) -> Result<VideoFrame, String> {
        let width = width.clamp(2, 1920);
        let height = height.clamp(2, 1080);
        let api = api()?;
        let stride = ((width as usize * 4) + 63) & !63;
        let buf = AlignedBuffer::new(stride * height as usize + 64);
        let mut size = [width as c_int, height as c_int];
        let mut stride_c = stride;
        let format = CString::new("rgb0").unwrap();
        let mut params = [
            MpvRenderParam {
                type_: MPV_RENDER_PARAM_SW_SIZE,
                data: size.as_mut_ptr() as *mut c_void,
            },
            MpvRenderParam {
                type_: MPV_RENDER_PARAM_SW_FORMAT,
                data: format.as_ptr() as *mut c_void,
            },
            MpvRenderParam {
                type_: MPV_RENDER_PARAM_SW_STRIDE,
                data: &mut stride_c as *mut usize as *mut c_void,
            },
            MpvRenderParam {
                type_: MPV_RENDER_PARAM_SW_POINTER,
                data: buf.ptr as *mut c_void,
            },
            MpvRenderParam {
                type_: 0,
                data: ptr::null_mut(),
            },
        ];
        let rc = unsafe { (api.render_context_render)(self.render, params.as_mut_ptr()) };
        if rc < 0 {
            return Err(format!("Video render failed: {}", err_text(api, rc)));
        }
        let mut rgba = vec![0u8; width as usize * height as usize * 4];
        unsafe {
            for y in 0..height as usize {
                let src = buf.ptr.add(y * stride);
                for x in 0..width as usize {
                    let s = src.add(x * 4);
                    let d = (y * width as usize + x) * 4;
                    rgba[d] = *s;
                    rgba[d + 1] = *s.add(1);
                    rgba[d + 2] = *s.add(2);
                    rgba[d + 3] = 255;
                }
            }
        }
        Ok(VideoFrame {
            width,
            height,
            rgba,
        })
    }

    fn command(&mut self, args: &[&str]) -> Result<(), String> {
        let api = api()?;
        let owned: Result<Vec<CString>, _> = args.iter().map(|a| CString::new(*a)).collect();
        let owned = owned.map_err(|_| "Command contained an interior NUL".to_string())?;
        let mut ptrs: Vec<*const c_char> = owned.iter().map(|s| s.as_ptr()).collect();
        ptrs.push(ptr::null());
        let rc = unsafe { (api.command)(self.mpv, ptrs.as_ptr()) };
        if rc < 0 {
            Err(err_text(api, rc))
        } else {
            Ok(())
        }
    }

    fn set_flag(&mut self, name: &str, value: bool) -> Result<(), String> {
        let api = api()?;
        let name = CString::new(name).unwrap();
        let mut flag: c_int = if value { 1 } else { 0 };
        let rc = unsafe {
            (api.set_property)(
                self.mpv,
                name.as_ptr(),
                MPV_FORMAT_FLAG,
                &mut flag as *mut c_int as *mut c_void,
            )
        };
        if rc < 0 {
            Err(err_text(api, rc))
        } else {
            Ok(())
        }
    }

    fn set_property_double(&mut self, name: &str, value: &mut f64) -> Result<(), String> {
        let api = api()?;
        let name = CString::new(name).unwrap();
        let rc = unsafe {
            (api.set_property)(
                self.mpv,
                name.as_ptr(),
                MPV_FORMAT_DOUBLE,
                value as *mut f64 as *mut c_void,
            )
        };
        if rc < 0 {
            Err(err_text(api, rc))
        } else {
            Ok(())
        }
    }

    fn get_flag(&self, name: &str) -> Option<bool> {
        let api = api().ok()?;
        let name = CString::new(name).ok()?;
        let mut value: c_int = 0;
        let rc = unsafe {
            (api.get_property)(
                self.mpv,
                name.as_ptr(),
                MPV_FORMAT_FLAG,
                &mut value as *mut c_int as *mut c_void,
            )
        };
        if rc < 0 {
            None
        } else {
            Some(value != 0)
        }
    }

    fn get_double(&self, name: &str) -> Option<f64> {
        let api = api().ok()?;
        let name = CString::new(name).ok()?;
        let mut value = 0.0f64;
        let rc = unsafe {
            (api.get_property)(
                self.mpv,
                name.as_ptr(),
                MPV_FORMAT_DOUBLE,
                &mut value as *mut f64 as *mut c_void,
            )
        };
        if rc < 0 {
            None
        } else {
            Some(value)
        }
    }
}

impl Drop for VideoPlayer {
    fn drop(&mut self) {
        if let Ok(api) = api() {
            unsafe {
                if !self.render.is_null() {
                    (api.render_context_free)(self.render);
                }
                if !self.mpv.is_null() {
                    (api.terminate_destroy)(self.mpv);
                }
            }
        }
    }
}

struct AlignedBuffer {
    ptr: *mut u8,
    layout: std::alloc::Layout,
}

impl AlignedBuffer {
    fn new(len: usize) -> Self {
        let layout = std::alloc::Layout::from_size_align(len.max(64), 64).unwrap();
        let ptr = unsafe { std::alloc::alloc_zeroed(layout) };
        assert!(!ptr.is_null());
        Self { ptr, layout }
    }
}

impl Drop for AlignedBuffer {
    fn drop(&mut self) {
        unsafe { std::alloc::dealloc(self.ptr, self.layout) }
    }
}

pub fn wait_until(
    player: &mut VideoPlayer,
    timeout: Duration,
    mut check: impl FnMut(&mut VideoPlayer) -> bool,
) -> bool {
    let start = Instant::now();
    while start.elapsed() < timeout {
        player.poll();
        if check(player) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    player.poll();
    check(player)
}

pub fn is_video_path(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .as_deref(),
        Some("mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" | "wmv" | "mpg" | "mpeg" | "ts")
    )
}

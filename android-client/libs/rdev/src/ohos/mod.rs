//! OpenHarmony（KaihongOS）后端。
//!
//! * 注入：`libohinput.so`（见 [`input`]）。
//! * 屏幕尺寸：`libnative_display_manager.so`。
//! * 本地按键监听 / 全局抓取：鸿蒙不允许普通应用挂全局钩子，退化为空实现，
//!   所以「被控端用 Ctrl+Alt+Del 之类的本机快捷键」在鸿蒙上不可用，这是平台限制。

pub mod input;
mod simulate;

pub use simulate::{simulate, simulate_char, simulate_unicode};

pub use input::{cancel_injection, injection_supported, is_authorized, request_authorization, request_authorization_code, injection_diagnostics, probe_native_inject, take_auth_reset};
pub use simulate::release_all;
pub use input::take_js_queued_events;

use crate::rdev::{DisplayError, Event, EventType, GrabError, KeyboardState, SimulateError, UnicodeInfo};

// 同样改走运行时 dlopen：显示管理库在 KaihongOS 5.0 (API 12) 上一般存在，
// 但万一缺失也不应该让整个 librustdesk.so 加载失败。
use std::ffi::{c_char, c_int, c_void};
use std::mem::transmute;
use std::sync::OnceLock;

const RTLD_LAZY: c_int = 1;

extern "C" {
    fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

struct DisplayApi {
    width: unsafe extern "C" fn(*mut i32) -> i32,
    height: unsafe extern "C" fn(*mut i32) -> i32,
    ratio: unsafe extern "C" fn(*mut f32) -> i32,
}

static DISPLAY_API: OnceLock<Option<DisplayApi>> = OnceLock::new();

fn display_api() -> Option<&'static DisplayApi> {
    DISPLAY_API
        .get_or_init(|| unsafe {
            let handle = dlopen(
                b"libnative_display_manager.so\0".as_ptr() as *const c_char,
                RTLD_LAZY,
            );
            if handle.is_null() {
                log::warn!("libnative_display_manager.so 不可用，无法读取屏幕尺寸");
                return None;
            }
            macro_rules! sym {
                ($name:literal) => {{
                    let p = dlsym(handle, concat!($name, "\0").as_ptr() as *const c_char);
                    if p.is_null() {
                        return None;
                    }
                    transmute(p)
                }};
            }
            Some(DisplayApi {
                width: sym!("OH_NativeDisplayManager_GetDefaultDisplayWidth"),
                height: sym!("OH_NativeDisplayManager_GetDefaultDisplayHeight"),
                ratio: sym!("OH_NativeDisplayManager_GetDefaultDisplayVirtualPixelRatio"),
            })
        })
        .as_ref()
}

/// 主屏物理分辨率（px）。失败时返回 `DisplayError::NoDisplay`。
pub fn display_size() -> Result<(u64, u64), DisplayError> {
    let Some(api) = display_api() else {
        return Err(DisplayError::NoDisplay);
    };
    let mut w: i32 = 0;
    let mut h: i32 = 0;
    unsafe {
        if (api.width)(&mut w) != 0 || (api.height)(&mut h) != 0 {
            return Err(DisplayError::NoDisplay);
        }
    }
    if w <= 0 || h <= 0 {
        return Err(DisplayError::NoDisplay);
    }
    Ok((w as u64, h as u64))
}

/// 屏幕像素比（vp → px），给上层做坐标换算。
pub fn pixel_ratio() -> f32 {
    let Some(api) = display_api() else {
        return 1.0;
    };
    let mut r: f32 = 1.0;
    unsafe {
        if (api.ratio)(&mut r) != 0 || r <= 0.0 {
            return 1.0;
        }
    }
    r
}

// ---- 全局输入监听 / 抓取：平台不支持，全部退化为 no-op ----

pub fn listen<T>(_callback: T) -> Result<(), crate::rdev::ListenError>
where
    T: FnMut(Event) + 'static,
{
    Err(crate::rdev::ListenError::MissingDisplayError)
}

pub fn enable_grab() {}

pub fn disable_grab() {}

pub fn is_grabbed() -> bool {
    false
}

pub fn start_grab_listen<T>(_callback: T) -> Result<(), GrabError>
where
    T: Fn(Event) -> Option<Event> + 'static,
{
    Err(GrabError::ListenError)
}

pub fn exit_grab_listen() {}

/// 鸿蒙侧不做本地字符解析（没有 XKB 之类），只保留接口形状。
pub struct Keyboard;

impl Keyboard {
    pub fn new() -> Result<Keyboard, DisplayError> {
        Ok(Keyboard)
    }
}

impl KeyboardState for Keyboard {
    fn add(&mut self, _event_type: &EventType) -> Option<UnicodeInfo> {
        None
    }
}

/// 供 `src/server/input_service.rs` 直接调用的简易入口，语义对齐 Windows 的 `simulate_code`。
pub fn simulate_code(_scan: Option<u32>, key: Option<crate::rdev::Key>, down: bool) -> Result<(), SimulateError> {
    match key {
        Some(key) => simulate(&if down {
            crate::rdev::EventType::KeyPress(key)
        } else {
            crate::rdev::EventType::KeyRelease(key)
        }),
        None => Err(SimulateError),
    }
}

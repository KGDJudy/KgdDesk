//! OpenHarmony（KaihongOS）后端。
//!
//! * 注入：`libohinput.so`（见 [`input`]）。
//! * 屏幕尺寸：`libnative_display_manager.so`。
//! * 本地按键监听 / 全局抓取：鸿蒙不允许普通应用挂全局钩子，退化为空实现，
//!   所以「被控端用 Ctrl+Alt+Del 之类的本机快捷键」在鸿蒙上不可用，这是平台限制。

pub mod input;
mod simulate;

pub use simulate::{simulate, simulate_char, simulate_unicode};

pub use input::{cancel_injection, is_authorized, request_authorization};

use crate::rdev::{DisplayError, Event, EventType, GrabError, KeyboardState, SimulateError, UnicodeInfo};

#[link(name = "native_display_manager")]
extern "C" {
    fn OH_NativeDisplayManager_GetDefaultDisplayWidth(displayWidth: *mut i32) -> i32;
    fn OH_NativeDisplayManager_GetDefaultDisplayHeight(displayHeight: *mut i32) -> i32;
    fn OH_NativeDisplayManager_GetDefaultDisplayVirtualPixelRatio(ratio: *mut f32) -> i32;
}

/// 主屏物理分辨率（px）。失败时返回 `DisplayError::Yes`。
pub fn display_size() -> Result<(u64, u64), DisplayError> {
    let mut w: i32 = 0;
    let mut h: i32 = 0;
    unsafe {
        if OH_NativeDisplayManager_GetDefaultDisplayWidth(&mut w) != 0
            || OH_NativeDisplayManager_GetDefaultDisplayHeight(&mut h) != 0
        {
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
    let mut r: f32 = 1.0;
    unsafe {
        if OH_NativeDisplayManager_GetDefaultDisplayVirtualPixelRatio(&mut r) != 0 || r <= 0.0 {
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

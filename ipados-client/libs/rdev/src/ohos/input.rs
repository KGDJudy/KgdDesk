//! OpenHarmony（KaihongOS）输入后端。
//!
//! 鸿蒙没有 X11/Wayland/uinput，注入走系统 NDK 的 `multimodalinput`：
//! `OH_Input_CreateKeyEvent` + `OH_Input_InjectKeyEvent`、
//! `OH_Input_CreateMouseEvent` + `OH_Input_InjectMouseEvent`（`libohinput.so`）。
//!
//! 第三方应用没有 `ohos.permission.CONTROL_DEVICE`，必须先调
//! `OH_Input_RequestInjection` 让用户在系统弹窗里授权，之后注入才生效；
//! 掩码为空时，注入接口返回 `INPUT_PERMISSION_DENIED(201)`。

use std::os::raw::c_int;

/// 不透明句柄，字段布局由系统库持有，我们只传指针。
#[repr(C)]
struct InputKeyEvent {
    _opaque: [u8; 0],
}

#[repr(C)]
struct InputMouseEvent {
    _opaque: [u8; 0],
}

pub const INPUT_SUCCESS: c_int = 0;
pub const INPUT_PERMISSION_DENIED: c_int = 201;

pub const KEY_ACTION_DOWN: c_int = 1;
pub const KEY_ACTION_UP: c_int = 2;

pub const MOUSE_ACTION_MOVE: c_int = 1;
pub const MOUSE_ACTION_BUTTON_DOWN: c_int = 2;
pub const MOUSE_ACTION_BUTTON_UP: c_int = 3;
pub const MOUSE_ACTION_AXIS_BEGIN: c_int = 4;
pub const MOUSE_ACTION_AXIS_UPDATE: c_int = 5;
pub const MOUSE_ACTION_AXIS_END: c_int = 6;

pub const MOUSE_BUTTON_LEFT: c_int = 0;
pub const MOUSE_BUTTON_MIDDLE: c_int = 1;
pub const MOUSE_BUTTON_RIGHT: c_int = 2;
pub const MOUSE_BUTTON_FORWARD: c_int = 3;
pub const MOUSE_BUTTON_BACK: c_int = 4;

/// 竖直滚动轴；水平滚动在 API 26 的头文件里没有独立枚举，沿用 0 由数值正负区分。
pub const MOUSE_AXIS_SCROLL_VERTICAL: c_int = 0;

#[link(name = "ohinput")]
extern "C" {
    fn OH_Input_InjectKeyEvent(keyEvent: *const InputKeyEvent) -> c_int;
    fn OH_Input_CreateKeyEvent() -> *mut InputKeyEvent;
    fn OH_Input_DestroyKeyEvent(keyEvent: *mut *mut InputKeyEvent);
    fn OH_Input_SetKeyEventAction(keyEvent: *mut InputKeyEvent, action: c_int);
    fn OH_Input_SetKeyEventKeyCode(keyEvent: *mut InputKeyEvent, keyCode: c_int);
    fn OH_Input_SetKeyEventActionTime(keyEvent: *mut InputKeyEvent, actionTime: i64);

    fn OH_Input_InjectMouseEvent(mouseEvent: *const InputMouseEvent) -> c_int;
    fn OH_Input_CreateMouseEvent() -> *mut InputMouseEvent;
    fn OH_Input_DestroyMouseEvent(mouseEvent: *mut *mut InputMouseEvent);
    fn OH_Input_SetMouseEventAction(mouseEvent: *mut InputMouseEvent, action: c_int);
    fn OH_Input_SetMouseEventDisplayX(mouseEvent: *mut InputMouseEvent, displayX: c_int);
    fn OH_Input_SetMouseEventDisplayY(mouseEvent: *mut InputMouseEvent, displayY: c_int);
    fn OH_Input_SetMouseEventButton(mouseEvent: *mut InputMouseEvent, button: c_int);
    fn OH_Input_SetMouseEventAxisType(mouseEvent: *mut InputMouseEvent, axisType: c_int);
    fn OH_Input_SetMouseEventAxisValue(mouseEvent: *mut InputMouseEvent, axisValue: f32);
    fn OH_Input_SetMouseEventActionTime(mouseEvent: *mut InputMouseEvent, actionTime: i64);

    fn OH_Input_RequestInjection(
        callback: Option<unsafe extern "C" fn(status: c_int)>,
    ) -> c_int;
    fn OH_Input_QueryAuthorizedStatus(status: *mut c_int) -> c_int;
    fn OH_Input_CancelInjection();
}

fn now_ms() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// 当前进程是否已拿到注入授权。
pub fn is_authorized() -> bool {
    let mut status: c_int = 0;
    // AUTHORIZED = 2
    unsafe { OH_Input_QueryAuthorizedStatus(&mut status) == INPUT_SUCCESS && status == 2 }
}

/// 触发系统授权弹窗。已经授权过会直接回调 AUTHORIZED。
pub fn request_authorization() -> bool {
    unsafe extern "C" fn on_result(status: c_int) {
        log::info!(
            "OHOS 注入授权结果: {}",
            match status {
                2 => "AUTHORIZED",
                1 => "AUTHORIZING",
                0 => "UNAUTHORIZED",
                _ => "UNKNOWN",
            }
        );
    }
    unsafe {
        let ret = OH_Input_RequestInjection(Some(on_result));
        log::info!("OH_Input_RequestInjection => {}", ret);
        ret == INPUT_SUCCESS || ret == 3900007 || ret == 3900005
    }
}

pub fn inject_key(key_code: u32, down: bool) -> c_int {
    unsafe {
        let ev = OH_Input_CreateKeyEvent();
        if ev.is_null() {
            return -1;
        }
        OH_Input_SetKeyEventAction(ev, if down { KEY_ACTION_DOWN } else { KEY_ACTION_UP });
        OH_Input_SetKeyEventKeyCode(ev, key_code as c_int);
        OH_Input_SetKeyEventActionTime(ev, now_ms());
        let ret = OH_Input_InjectKeyEvent(ev);
        let mut p = ev;
        OH_Input_DestroyKeyEvent(&mut p);
        ret
    }
}

pub fn inject_mouse(
    action: c_int,
    x: i32,
    y: i32,
    button: c_int,
    axis_type: c_int,
    axis_value: f32,
) -> c_int {
    unsafe {
        let ev = OH_Input_CreateMouseEvent();
        if ev.is_null() {
            return -1;
        }
        OH_Input_SetMouseEventAction(ev, action);
        OH_Input_SetMouseEventDisplayX(ev, x);
        OH_Input_SetMouseEventDisplayY(ev, y);
        OH_Input_SetMouseEventButton(ev, button);
        OH_Input_SetMouseEventAxisType(ev, axis_type);
        OH_Input_SetMouseEventAxisValue(ev, axis_value);
        OH_Input_SetMouseEventActionTime(ev, now_ms());
        let ret = OH_Input_InjectMouseEvent(ev);
        let mut p = ev;
        OH_Input_DestroyMouseEvent(&mut p);
        ret
    }
}

/// 释放注入占用（退出会话时调用）。
pub fn cancel_injection() {
    unsafe { OH_Input_CancelInjection() };
}

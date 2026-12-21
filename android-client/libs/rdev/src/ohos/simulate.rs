//! 把 rdev 的 `EventType` 翻译成鸿蒙注入事件。

use crate::keycodes::ohos::code_from_key;
use crate::ohos::input;
use crate::rdev::{Button, EventType, SimulateError};
use std::sync::atomic::{AtomicI32, Ordering};

static LAST_X: AtomicI32 = AtomicI32::new(0);
static LAST_Y: AtomicI32 = AtomicI32::new(0);
static PRESSED_KEYS: std::sync::Mutex<Vec<u32>> = std::sync::Mutex::new(Vec::new());
static PRESSED_BUTTONS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

fn note_key(code: u32, down: bool) {
    if let Ok(mut keys) = PRESSED_KEYS.lock() {
        if down {
            if !keys.contains(&code) {
                keys.push(code);
            }
        } else {
            keys.retain(|k| *k != code);
        }
    }
}

fn note_button(button: i32, down: bool) {
    let bit = 1u32 << ((button.max(0) as u32) & 31);
    if down {
        PRESSED_BUTTONS.fetch_or(bit, Ordering::Relaxed);
    } else {
        PRESSED_BUTTONS.fetch_and(!bit, Ordering::Relaxed);
    }
}

/// 会话结束时释放所有仍按住的键和鼠标按钮，避免本地输入被“粘键”卡死。
pub fn release_all() {
    let keys: Vec<u32> = PRESSED_KEYS.lock().map(|mut g| std::mem::take(&mut *g)).unwrap_or_default();
    for code in keys {
        let _ = input::inject_key(code, false);
    }
    let buttons = PRESSED_BUTTONS.swap(0, Ordering::Relaxed);
    for b in 0..5i32 {
        if buttons & (1u32 << b) != 0 {
            let _ = input::inject_mouse(
                input::MOUSE_ACTION_BUTTON_UP,
                LAST_X.load(Ordering::Relaxed),
                LAST_Y.load(Ordering::Relaxed),
                b,
                input::MOUSE_AXIS_SCROLL_VERTICAL,
                0.0,
            );
        }
    }
}

/// rdev 的 `MouseMove` 是绝对像素坐标，鸿蒙的 `displayX/displayY` 也是整屏绝对坐标，
/// 语义一致，直接投递即可（上层保证传的是被控端整屏分辨率坐标系）。
pub fn simulate(event_type: &EventType) -> Result<(), SimulateError> {
    let ret = match event_type {
        EventType::KeyPress(key) => {
            let code = code_from_key(*key).ok_or(SimulateError)?;
            note_key(code, true);
            input::inject_key(code, true)
        }
        EventType::KeyRelease(key) => {
            let code = code_from_key(*key).ok_or(SimulateError)?;
            note_key(code, false);
            input::inject_key(code, false)
        }
        EventType::ButtonPress(button) => {
            let b = button_of(*button);
            note_button(b, true);
            input::inject_mouse(
                input::MOUSE_ACTION_BUTTON_DOWN,
                LAST_X.load(Ordering::Relaxed),
                LAST_Y.load(Ordering::Relaxed),
                b,
                input::MOUSE_AXIS_SCROLL_VERTICAL,
                0.0,
            )
        }
        EventType::ButtonRelease(button) => {
            let b = button_of(*button);
            note_button(b, false);
            input::inject_mouse(
                input::MOUSE_ACTION_BUTTON_UP,
                LAST_X.load(Ordering::Relaxed),
                LAST_Y.load(Ordering::Relaxed),
                b,
                input::MOUSE_AXIS_SCROLL_VERTICAL,
                0.0,
            )
        }
        EventType::MouseMove { x, y } => {
            LAST_X.store(*x as i32, Ordering::Relaxed);
            LAST_Y.store(*y as i32, Ordering::Relaxed);
            input::inject_mouse(
                input::MOUSE_ACTION_MOVE,
                *x as i32,
                *y as i32,
                -1, // MOUSE_BUTTON_NONE
                input::MOUSE_AXIS_SCROLL_VERTICAL,
                0.0,
            )
        }
        EventType::Wheel { delta_x, delta_y } => {
            // 鸿蒙的轴事件没有「一次性转多少格」的概念，一次 AXIS_UPDATE 就是一次格，
            // 所以按格数逐次投递，方向和 rdev 一致（正数=上/右）。
            let mut ret = 0;
            if *delta_y != 0 {
                let steps = delta_y.abs().min(10);
                for _ in 0..steps {
                    ret = input::inject_mouse(
                        input::MOUSE_ACTION_AXIS_UPDATE,
                        LAST_X.load(Ordering::Relaxed),
                        LAST_Y.load(Ordering::Relaxed),
                        -1,
                        input::MOUSE_AXIS_SCROLL_VERTICAL,
                        if *delta_y > 0 { 1.0 } else { -1.0 },
                    );
                }
            }
            if *delta_x != 0 {
                let steps = delta_x.abs().min(10);
                for _ in 0..steps {
                    ret = input::inject_mouse(
                        input::MOUSE_ACTION_AXIS_UPDATE,
                        LAST_X.load(Ordering::Relaxed),
                        LAST_Y.load(Ordering::Relaxed),
                        -1,
                        input::MOUSE_AXIS_SCROLL_VERTICAL,
                        if *delta_x > 0 { 1.0 } else { -1.0 },
                    );
                }
            }
            ret
        }
    };
    if ret == input::INPUT_SUCCESS {
        Ok(())
    } else {
        if ret == input::INPUT_PERMISSION_DENIED {
            // 没授权时只提示一次，避免刷屏；授权弹窗由上层在会话开始时主动拉起。
            static WARNED: std::sync::atomic::AtomicBool =
                std::sync::atomic::AtomicBool::new(false);
            if !WARNED.swap(true, std::sync::atomic::Ordering::Relaxed) {
                log::warn!("OHOS 注入被拒（缺少授权），请在弹出的系统对话框中允许 KgdDesk 控制设备");
            }
        }
        Err(SimulateError)
    }
}

fn button_of(button: Button) -> i32 {
    match button {
        Button::Left => input::MOUSE_BUTTON_LEFT,
        Button::Right => input::MOUSE_BUTTON_RIGHT,
        Button::Middle => input::MOUSE_BUTTON_MIDDLE,
        Button::Unknown(_) => input::MOUSE_BUTTON_LEFT,
    }
}

/// 鸿蒙没有「按住某键输入 unicode」的通道，注入侧只能丢弃；
/// 真正的文字输入由上层用 `Keyboard`/多键序列完成。
pub fn simulate_char(_chr: char, _shift: bool) {
    log::debug!("OHOS 不支持直接注入字符，已忽略");
}

pub fn simulate_unicode(_chr: char) {
    log::debug!("OHOS 不支持直接注入 unicode，已忽略");
}

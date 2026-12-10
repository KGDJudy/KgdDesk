//! 把 rdev 的 `EventType` 翻译成鸿蒙注入事件。

use crate::keycodes::ohos::code_from_key;
use crate::ohos::input;
use crate::rdev::{Button, EventType, SimulateError};

/// rdev 的 `MouseMove` 是绝对像素坐标，鸿蒙的 `displayX/displayY` 也是整屏绝对坐标，
/// 语义一致，直接投递即可（上层保证传的是被控端整屏分辨率坐标系）。
pub fn simulate(event_type: &EventType) -> Result<(), SimulateError> {
    let ret = match event_type {
        EventType::KeyPress(key) => {
            let code = code_from_key(*key).ok_or(SimulateError)?;
            input::inject_key(code, true)
        }
        EventType::KeyRelease(key) => {
            let code = code_from_key(*key).ok_or(SimulateError)?;
            input::inject_key(code, false)
        }
        EventType::ButtonPress(button) => input::inject_mouse(
            input::MOUSE_ACTION_BUTTON_DOWN,
            0,
            0,
            button_of(*button),
            input::MOUSE_AXIS_SCROLL_VERTICAL,
            0.0,
        ),
        EventType::ButtonRelease(button) => input::inject_mouse(
            input::MOUSE_ACTION_BUTTON_UP,
            0,
            0,
            button_of(*button),
            input::MOUSE_AXIS_SCROLL_VERTICAL,
            0.0,
        ),
        EventType::MouseMove { x, y } => input::inject_mouse(
            input::MOUSE_ACTION_MOVE,
            *x as i32,
            *y as i32,
            -1, // MOUSE_BUTTON_NONE
            input::MOUSE_AXIS_SCROLL_VERTICAL,
            0.0,
        ),
        EventType::Wheel { delta_x, delta_y } => {
            // 鸿蒙的轴事件没有「一次性转多少格」的概念，一次 AXIS_UPDATE 就是一次格，
            // 所以按格数逐次投递，方向和 rdev 一致（正数=上/右）。
            let mut ret = 0;
            if *delta_y != 0 {
                let steps = delta_y.abs().min(10);
                for _ in 0..steps {
                    ret = input::inject_mouse(
                        input::MOUSE_ACTION_AXIS_UPDATE,
                        0,
                        0,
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
                        0,
                        0,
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

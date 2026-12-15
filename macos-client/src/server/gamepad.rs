//! Virtual gamepad injection on the controlled side.
//!
//! Raw [`GamepadEvent`]s forwarded by the controlling side are replayed through
//! a virtual controller so that games see a normal local device. Every backend
//! consumes the platform-neutral ids from [`crate::gamepad_ids`]:
//!
//! * Linux: a `/dev/uinput` device exposing the standard gamepad buttons and
//!   absolute axes. No extra driver is needed (`uinput` module, present on
//!   every desktop kernel).
//! * Windows: a ViGEm virtual Xbox 360 controller. Requires the ViGEmBus
//!   driver plus `ViGEmClient.dll` next to the executable; both are loaded at
//!   runtime so a machine without them only loses the gamepad feature.
//! * macOS: a virtual HID device created with `IOHIDUserDeviceCreate`. Apple
//!   restricts this API to builds signed with the
//!   `com.apple.developer.hid.virtual.device` entitlement, so it is only
//!   available when the product is signed with such a profile; otherwise the
//!   first event is dropped with an explanatory log line.

use base::message_proto::GamepadEvent;
use hbb_common::log;

use crate::gamepad_ids::{axis, btn, index_of, XINPUT_BITS};

/// 上一次收到的手柄快照，用来把「整份状态」还原成后端需要的「逐键 / 逐轴」。
///
/// 控制端发的是快照（与鸿蒙版一致的 `pad` / `buttons` / 轴 / 扳机），而后端
/// （uinput / ViGEm / HID）是按单个按键和轴更新的，所以这里做一次 diff。
#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Snapshot {
    buttons: u32,
    left_x: i32,
    left_y: i32,
    right_x: i32,
    right_y: i32,
    left_trigger: u32,
    right_trigger: u32,
}

impl Snapshot {
    fn of(evt: &GamepadEvent) -> Self {
        Self {
            buttons: evt.buttons,
            left_x: evt.left_x,
            left_y: evt.left_y,
            right_x: evt.right_x,
            right_y: evt.right_y,
            left_trigger: evt.left_trigger.min(axis::TRIGGER_WIRE_MAX),
            right_trigger: evt.right_trigger.min(axis::TRIGGER_WIRE_MAX),
        }
    }
}

lazy_static::lazy_static! {
    static ref LAST: std::sync::Mutex<std::collections::HashMap<u32, Snapshot>> =
        std::sync::Mutex::new(std::collections::HashMap::new());
}

/// 协议上的 0..=255 扳机值换算成后端用的 0..=32767。
fn trigger_to_axis(value: u32) -> i32 {
    (value.min(axis::TRIGGER_WIRE_MAX) as i32 * axis::TRIGGER_MAX
        / axis::TRIGGER_WIRE_MAX as i32)
        .clamp(0, axis::TRIGGER_MAX)
}

/// Handle a gamepad event received from the controlling side.
pub fn handle_gamepad(evt: &GamepadEvent) {
    let pad = evt.pad.max(0) as u32;
    let mut last = match LAST.lock() {
        Ok(guard) => guard,
        Err(_) => return,
    };

    if !evt.connected {
        let previous = last.remove(&pad).unwrap_or_default();
        release_snapshot(pad, &previous);
        return;
    }

    let now = Snapshot::of(evt);
    let previous = last.get(&pad).copied().unwrap_or_default();

    // 按钮位：只处理变过的位。
    for bit in XINPUT_BITS {
        if (previous.buttons ^ now.buttons) & bit == 0 {
            continue;
        }
        if let Some(index) = index_of(bit) {
            inject_button(pad, index, now.buttons & bit != 0);
        }
    }

    // 扳机：既作为模拟轴，也补一个数字键（有些游戏只认按钮）。
    if previous.left_trigger != now.left_trigger {
        inject_axis(pad, axis::LEFT_TRIGGER, trigger_to_axis(now.left_trigger));
        inject_button(pad, btn::LT, now.left_trigger > 0);
    }
    if previous.right_trigger != now.right_trigger {
        inject_axis(pad, axis::RIGHT_TRIGGER, trigger_to_axis(now.right_trigger));
        inject_button(pad, btn::RT, now.right_trigger > 0);
    }

    // 摇杆：逐轴比较，避免每帧都推一次。
    for (index, before, after) in [
        (axis::LEFT_X, previous.left_x, now.left_x),
        (axis::LEFT_Y, previous.left_y, now.left_y),
        (axis::RIGHT_X, previous.right_x, now.right_x),
        (axis::RIGHT_Y, previous.right_y, now.right_y),
    ] {
        if before != after {
            inject_axis(pad, index, after);
        }
    }

    last.insert(pad, now);
}

/// 把一份快照恢复成「什么都没按」的状态。
fn release_snapshot(pad: u32, snapshot: &Snapshot) {
    for bit in XINPUT_BITS {
        if snapshot.buttons & bit != 0 {
            if let Some(index) = index_of(bit) {
                inject_button(pad, index, false);
            }
        }
    }
    if snapshot.left_trigger > 0 {
        inject_axis(pad, axis::LEFT_TRIGGER, 0);
    }
    if snapshot.right_trigger > 0 {
        inject_axis(pad, axis::RIGHT_TRIGGER, 0);
    }
    for index in [axis::LEFT_X, axis::LEFT_Y, axis::RIGHT_X, axis::RIGHT_Y] {
        inject_axis(pad, index, axis::CENTER);
    }
}

/// Release every button / axis held by the virtual pad, called when the
/// session ends so nothing stays pressed on the controlled side.
pub fn reset_gamepad() {
    log::debug!("releasing the virtual gamepad");
    if let Ok(mut last) = LAST.lock() {
        last.clear();
    }
    #[cfg(linux_desktop)]
    linux::reset();
    #[cfg(target_os = "windows")]
    windows::reset();
    #[cfg(target_os = "macos")]
    macos::reset();
}

#[cfg(linux_desktop)]
fn inject_button(id: u32, index: u32, pressed: bool) {
    linux::inject_button(id, index, pressed);
}

#[cfg(linux_desktop)]
fn inject_axis(id: u32, index: u32, value: i32) {
    linux::inject_axis(id, index, value);
}

#[cfg(linux_desktop)]
pub mod linux;

#[cfg(target_os = "windows")]
fn inject_button(id: u32, index: u32, pressed: bool) {
    windows::inject_button(id, index, pressed);
}

#[cfg(target_os = "windows")]
fn inject_axis(id: u32, index: u32, value: i32) {
    windows::inject_axis(id, index, value);
}

#[cfg(target_os = "windows")]
pub mod windows;

#[cfg(target_os = "macos")]
fn inject_button(id: u32, index: u32, pressed: bool) {
    macos::inject_button(id, index, pressed);
}

#[cfg(target_os = "macos")]
fn inject_axis(id: u32, index: u32, value: i32) {
    macos::inject_axis(id, index, value);
}

#[cfg(target_os = "macos")]
pub mod macos;

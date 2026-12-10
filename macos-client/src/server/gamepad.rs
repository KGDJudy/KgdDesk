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

use base::message_proto::{gamepad_event, GamepadEvent};
use hbb_common::log;

/// Handle a gamepad event received from the controlling side.
pub fn handle_gamepad(evt: &GamepadEvent) {
    match &evt.union {
        Some(gamepad_event::Union::Button(button)) => {
            inject_button(evt.id, button.index, button.pressed);
        }
        Some(gamepad_event::Union::Axis(axis)) => {
            inject_axis(evt.id, axis.index, axis.value);
        }
        // `Union` is `#[non_exhaustive]`: newer peers may send variants this
        // build does not know yet, so ignore anything unknown.
        _ => {}
    }
}

/// Release every button / axis held by the virtual pad, called when the
/// session ends so nothing stays pressed on the controlled side.
pub fn reset_gamepad() {
    log::debug!("releasing the virtual gamepad");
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

//! Virtual gamepad passthrough.
//!
//! Control side: capture a physical gamepad with `gilrs` and forward its state to
//! the controlled side as `GamepadEvent` messages.
//!
//! Controlled side: inject the state through ViGEmBus as an Xbox 360 virtual pad.

use base::protos::message::GamepadEvent;
use hbb_common::log;

// XInput / XUSB_GAMEPAD_* button bits.
pub const GP_DPAD_UP: u32 = 0x0001;
pub const GP_DPAD_DOWN: u32 = 0x0002;
pub const GP_DPAD_LEFT: u32 = 0x0004;
pub const GP_DPAD_RIGHT: u32 = 0x0008;
pub const GP_START: u32 = 0x0010;
pub const GP_BACK: u32 = 0x0020;
pub const GP_LEFT_THUMB: u32 = 0x0040;
pub const GP_RIGHT_THUMB: u32 = 0x0080;
pub const GP_LEFT_SHOULDER: u32 = 0x0100;
pub const GP_RIGHT_SHOULDER: u32 = 0x0200;
pub const GP_GUIDE: u32 = 0x0400;
pub const GP_A: u32 = 0x1000;
pub const GP_B: u32 = 0x2000;
pub const GP_X: u32 = 0x4000;
pub const GP_Y: u32 = 0x8000;

#[cfg(all(not(target_os = "android"), not(target_os = "ios")))]
fn axis_i16(v: f32) -> i32 {
    (v.clamp(-1.0, 1.0) * 32767.0) as i32
}

#[cfg(all(not(target_os = "android"), not(target_os = "ios")))]
fn axis_u8(v: f32) -> u32 {
    (v.clamp(0.0, 1.0) * 255.0) as u32
}

/// Convert the current state of a physical gamepad into a `GamepadEvent`.
#[cfg(all(not(target_os = "android"), not(target_os = "ios")))]
pub fn state_to_event(pad: &gilrs::Gamepad<'_>) -> GamepadEvent {
    use gilrs::{Axis, Button};
    let mut evt = GamepadEvent::new();
    let mut buttons = 0u32;
    macro_rules! press {
        ($btn:expr, $bit:expr) => {
            if pad.is_pressed($btn) {
                buttons |= $bit;
            }
        };
    }
    press!(Button::DPadUp, GP_DPAD_UP);
    press!(Button::DPadDown, GP_DPAD_DOWN);
    press!(Button::DPadLeft, GP_DPAD_LEFT);
    press!(Button::DPadRight, GP_DPAD_RIGHT);
    press!(Button::Start, GP_START);
    press!(Button::Select, GP_BACK);
    press!(Button::LeftThumb, GP_LEFT_THUMB);
    press!(Button::RightThumb, GP_RIGHT_THUMB);
    press!(Button::LeftTrigger, GP_LEFT_SHOULDER);
    press!(Button::RightTrigger, GP_RIGHT_SHOULDER);
    press!(Button::Mode, GP_GUIDE);
    press!(Button::South, GP_A);
    press!(Button::East, GP_B);
    press!(Button::North, GP_X);
    press!(Button::West, GP_Y);
    evt.buttons = buttons;
    evt.left_x = axis_i16(pad.value(Axis::LeftStickX));
    evt.left_y = axis_i16(pad.value(Axis::LeftStickY));
    evt.right_x = axis_i16(pad.value(Axis::RightStickX));
    evt.right_y = axis_i16(pad.value(Axis::RightStickY));
    let lt = pad
        .value(Axis::LeftZ)
        .max(if pad.is_pressed(Button::LeftTrigger2) {
            1.0
        } else {
            0.0
        });
    let rt = pad
        .value(Axis::RightZ)
        .max(if pad.is_pressed(Button::RightTrigger2) {
            1.0
        } else {
            0.0
        });
    evt.left_trigger = axis_u8(lt);
    evt.right_trigger = axis_u8(rt);
    evt.connected = true;
    evt
}

/// Start a background thread that polls connected gamepads and calls `send`
/// whenever the state changes (about 100 Hz).
#[cfg(all(not(target_os = "android"), not(target_os = "ios")))]
pub fn start_capture<F>(send: F)
where
    F: Fn(GamepadEvent) + Send + 'static,
{
    std::thread::spawn(move || {
        let mut gilrs = match gilrs::Gilrs::new() {
            Ok(g) => g,
            Err(e) => {
                log::warn!("Gamepad: gilrs init failed: {e:?}");
                return;
            }
        };
        log::info!("Gamepad: capture started");
        let mut last: Option<GamepadEvent> = None;
        let mut had_pad = false;
        let mut logged_pad = false;
        loop {
            while gilrs.next_event().is_some() {}
            let mut any = false;
            for (_id, pad) in gilrs.gamepads() {
                if !logged_pad {
                    log::info!("Gamepad: detected {:?}, forwarding state", pad.name());
                    logged_pad = true;
                }
                any = true;
                let evt = state_to_event(&pad);
                if last.as_ref() != Some(&evt) {
                    send(evt.clone());
                    last = Some(evt);
                }
            }
            if any {
                had_pad = true;
            } else if had_pad {
                let mut evt = GamepadEvent::new();
                evt.connected = false;
                send(evt);
                last = None;
                had_pad = false;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    });
}

/// Stub for platforms without gamepad support.
#[cfg(any(target_os = "android", target_os = "ios"))]
pub fn start_capture<F>(_send: F)
where
    F: Fn(GamepadEvent) + Send + 'static,
{
}

/// ViGEmBus based injection of an Xbox 360 virtual pad (controlled side, Windows).
#[cfg(windows)]
pub mod inject {
    use super::*;

    pub struct Injector {
        target: vigem_client::Xbox360Wired<vigem_client::Client>,
    }

    impl Injector {
        pub fn new() -> Option<Self> {
            let client = vigem_client::Client::connect().ok()?;
            let mut target = vigem_client::Xbox360Wired::new(
                client,
                vigem_client::TargetId::XBOX360_WIRED,
            );
            if let Err(e) = target.plugin() {
                log::warn!("ViGEm: plug failed: {e:?}");
                return None;
            }
            let _ = target.wait_ready();
            log::info!("ViGEm: virtual Xbox 360 pad plugged in");
            Some(Self { target })
        }

        pub fn update(&mut self, evt: &GamepadEvent) -> bool {
            let report = vigem_client::XGamepad {
                buttons: vigem_client::XButtons(evt.buttons as u16),
                left_trigger: evt.left_trigger.min(255) as u8,
                right_trigger: evt.right_trigger.min(255) as u8,
                thumb_lx: evt.left_x.clamp(-32768, 32767) as i16,
                thumb_ly: evt.left_y.clamp(-32768, 32767) as i16,
                thumb_rx: evt.right_x.clamp(-32768, 32767) as i16,
                thumb_ry: evt.right_y.clamp(-32768, 32767) as i16,
            };
            self.target.update(&report).is_ok()
        }

        pub fn unplug(&mut self) {
            let _ = self.target.unplug();
        }
    }
}

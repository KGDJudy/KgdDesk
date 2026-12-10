//! Linux virtual gamepad backend using `/dev/uinput`.
//!
//! The kernel `uinput` module is present on every desktop distribution, so no
//! extra driver is needed: the process only has to be able to open
//! `/dev/uinput` (the `input` group, or root). The device advertises the usual
//! Xbox layout — ABXY, shoulders, analog triggers, sticks, D-pad, start/select
//! — so games detect it as a normal controller.
//!
//! The raw ioctl interface is used instead of a wrapper crate because the
//! vendored `evdev` fork does not expose absolute axis configuration.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::os::raw::{c_int, c_ulong};
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::io::AsRawFd;
use std::sync::Mutex;

use hbb_common::log;

use crate::gamepad_ids::{axis, btn};

const UINPUT_PATH: &str = "/dev/uinput";
const O_WRONLY: i32 = 0o1;
const O_NONBLOCK: i32 = 0o4000;

// Event types / codes.
const EV_SYN: u16 = 0x00;
const EV_KEY: u16 = 0x01;
const EV_ABS: u16 = 0x03;
const SYN_REPORT: u16 = 0x00;

const ABS_X: u16 = 0x00;
const ABS_Y: u16 = 0x01;
const ABS_Z: u16 = 0x02;
const ABS_RX: u16 = 0x03;
const ABS_RY: u16 = 0x04;
const ABS_RZ: u16 = 0x05;

const BTN_A: u16 = 0x130;
const BTN_B: u16 = 0x131;
const BTN_X: u16 = 0x132;
const BTN_Y: u16 = 0x133;
const BTN_C: u16 = 0x134;
const BTN_Z: u16 = 0x135;
const BTN_TL: u16 = 0x136;
const BTN_TR: u16 = 0x137;
const BTN_TL2: u16 = 0x138;
const BTN_TR2: u16 = 0x139;
const BTN_SELECT: u16 = 0x13a;
const BTN_START: u16 = 0x13b;
const BTN_MODE: u16 = 0x13c;
const BTN_THUMBL: u16 = 0x13d;
const BTN_THUMBR: u16 = 0x13e;
const BTN_DPAD_UP: u16 = 0x220;
const BTN_DPAD_DOWN: u16 = 0x221;
const BTN_DPAD_LEFT: u16 = 0x222;
const BTN_DPAD_RIGHT: u16 = 0x223;

/// Canonical button id -> evdev key code.
fn key_of(index: u32) -> Option<u16> {
    Some(match index {
        btn::A => BTN_A,
        btn::B => BTN_B,
        btn::X => BTN_X,
        btn::Y => BTN_Y,
        btn::LB => BTN_TL,
        btn::RB => BTN_TR,
        btn::LT => BTN_TL2,
        btn::RT => BTN_TR2,
        btn::BACK => BTN_SELECT,
        btn::START => BTN_START,
        btn::GUIDE => BTN_MODE,
        btn::L3 => BTN_THUMBL,
        btn::R3 => BTN_THUMBR,
        btn::DPAD_UP => BTN_DPAD_UP,
        btn::DPAD_DOWN => BTN_DPAD_DOWN,
        btn::DPAD_LEFT => BTN_DPAD_LEFT,
        btn::DPAD_RIGHT => BTN_DPAD_RIGHT,
        btn::C => BTN_C,
        btn::Z => BTN_Z,
        _ => return None,
    })
}

/// Canonical axis id -> evdev absolute axis.
fn abs_of(index: u32) -> Option<u16> {
    Some(match index {
        axis::LEFT_X => ABS_X,
        axis::LEFT_Y => ABS_Y,
        axis::RIGHT_X => ABS_RX,
        axis::RIGHT_Y => ABS_RY,
        axis::LEFT_TRIGGER => ABS_Z,
        axis::RIGHT_TRIGGER => ABS_RZ,
        _ => return None,
    })
}

const fn ioc(dir: u64, ty: u64, nr: u64, size: u64) -> u64 {
    (dir << 30) | (size << 16) | (ty << 8) | nr
}

const UI_SET_EVBIT: u64 = ioc(1, b'U' as u64, 100, 4);
const UI_SET_KEYBIT: u64 = ioc(1, b'U' as u64, 101, 4);
const UI_SET_ABSBIT: u64 = ioc(1, b'U' as u64, 103, 4);
const UI_DEV_SETUP: u64 = ioc(1, b'U' as u64, 3, std::mem::size_of::<UinputSetup>() as u64);
const UI_DEV_CREATE: u64 = ioc(0, b'U' as u64, 1, 0);
const UI_DEV_DESTROY: u64 = ioc(0, b'U' as u64, 2, 0);

#[repr(C)]
struct InputEvent {
    sec: i64,
    usec: i64,
    type_: u16,
    code: u16,
    value: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct AbsInfo {
    value: i32,
    minimum: i32,
    maximum: i32,
    fuzz: i32,
    flat: i32,
    resolution: i32,
}

#[repr(C)]
struct AbsSetup {
    code: u16,
    _pad: u16,
    absinfo: AbsInfo,
}

#[repr(C)]
struct InputId {
    bustype: u16,
    vendor: u16,
    product: u16,
    version: u16,
}

#[repr(C)]
struct UinputSetup {
    id: InputId,
    name: [u8; 80],
    ff_effects_max: u32,
}

extern "C" {
    fn ioctl(fd: c_int, request: c_ulong, ...) -> c_int;
}

struct Device {
    file: File,
}

impl Device {
    fn emit(&mut self, events: &[InputEvent]) {
        let bytes = unsafe {
            std::slice::from_raw_parts(
                events.as_ptr() as *const u8,
                std::mem::size_of_val(events),
            )
        };
        if let Err(e) = self.file.write_all(bytes) {
            log::debug!("uinput write failed: {}", e);
        }
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        unsafe {
            ioctl(self.file.as_raw_fd(), UI_DEV_DESTROY as c_ulong);
        }
    }
}

lazy_static::lazy_static! {
    static ref DEVICE: Mutex<Option<Device>> = Mutex::new(None);
    static ref CREATE_FAILED: Mutex<bool> = Mutex::new(false);
    /// Buttons currently held, so a session reset can release them.
    static ref PRESSED: Mutex<Vec<u32>> = Mutex::new(Vec::new());
}

fn create_device() -> Option<Device> {
    let file = match OpenOptions::new()
        .write(true)
        .custom_flags(O_WRONLY | O_NONBLOCK)
        .open(UINPUT_PATH)
    {
        Ok(file) => file,
        Err(e) => {
            log::warn!(
                "cannot open {}: {}. Add the user to the 'input' group to enable gamepad \
                 passthrough on this machine.",
                UINPUT_PATH,
                e
            );
            return None;
        }
    };

    let fd = file.as_raw_fd();
    unsafe {
        if ioctl(fd, UI_SET_EVBIT as c_ulong, EV_KEY as c_int) < 0
            || ioctl(fd, UI_SET_EVBIT as c_ulong, EV_ABS as c_int) < 0
            || ioctl(fd, UI_SET_EVBIT as c_ulong, EV_SYN as c_int) < 0
        {
            log::warn!("uinput: cannot enable event types");
            return None;
        }
        for index in 0..btn::COUNT as u32 {
            if let Some(code) = key_of(index) {
                if ioctl(fd, UI_SET_KEYBIT as c_ulong, code as c_int) < 0 {
                    log::warn!("uinput: cannot enable key {:#x}", code);
                    return None;
                }
            }
        }
        for index in 0..axis::COUNT as u32 {
            let code = match abs_of(index) {
                Some(code) => code,
                None => continue,
            };
            if ioctl(fd, UI_SET_ABSBIT as c_ulong, code as c_int) < 0 {
                log::warn!("uinput: cannot enable axis {:#x}", code);
                return None;
            }
            let trigger = matches!(index, axis::LEFT_TRIGGER | axis::RIGHT_TRIGGER);
            let setup = AbsSetup {
                code,
                _pad: 0,
                absinfo: AbsInfo {
                    value: 0,
                    minimum: if trigger { 0 } else { i16::MIN as i32 },
                    maximum: if trigger { 32767 } else { i16::MAX as i32 },
                    fuzz: 0,
                    flat: 128,
                    resolution: 0,
                },
            };
            // UI_ABS_SETUP = _IOW('U', 4, struct uinput_abs_setup)
            let request = ioc(1, b'U' as u64, 4, std::mem::size_of::<AbsSetup>() as u64);
            if ioctl(fd, request as c_ulong, &setup as *const AbsSetup) < 0 {
                log::warn!("uinput: cannot configure axis {:#x}", code);
                return None;
            }
        }

        let mut setup = UinputSetup {
            id: InputId {
                bustype: 0x03, // BUS_USB
                vendor: 0x2E8A,
                product: 0x1D0F,
                version: 0x0100,
            },
            name: [0; 80],
            ff_effects_max: 0,
        };
        let name = b"KgdDesk Virtual Gamepad";
        setup.name[..name.len()].copy_from_slice(name);
        if ioctl(fd, UI_DEV_SETUP as c_ulong, &setup as *const UinputSetup) < 0 {
            log::warn!("uinput: UI_DEV_SETUP failed");
            return None;
        }
        if ioctl(fd, UI_DEV_CREATE as c_ulong) < 0 {
            log::warn!("uinput: UI_DEV_CREATE failed");
            return None;
        }
    }

    // Give userspace (SDL, udev) a moment to pick the new device up before the
    // first report is written.
    std::thread::sleep(std::time::Duration::from_millis(80));
    log::info!("uinput virtual gamepad created");
    Some(Device { file })
}

fn with_device<F: FnOnce(&mut Device)>(f: F) {
    let mut guard = DEVICE.lock().unwrap();
    if guard.is_none() {
        if *CREATE_FAILED.lock().unwrap() {
            return;
        }
        match create_device() {
            Some(device) => *guard = Some(device),
            None => {
                *CREATE_FAILED.lock().unwrap() = true;
                return;
            }
        }
    }
    if let Some(ref mut device) = *guard {
        f(device);
    }
}

fn key_event(code: u16, value: i32) -> InputEvent {
    InputEvent {
        sec: 0,
        usec: 0,
        type_: EV_KEY,
        code,
        value,
    }
}

fn abs_event(code: u16, value: i32) -> InputEvent {
    InputEvent {
        sec: 0,
        usec: 0,
        type_: EV_ABS,
        code,
        value,
    }
}

fn syn_event() -> InputEvent {
    InputEvent {
        sec: 0,
        usec: 0,
        type_: EV_SYN,
        code: SYN_REPORT,
        value: 0,
    }
}

pub fn inject_button(_id: u32, index: u32, pressed: bool) {
    let code = match key_of(index) {
        Some(code) => code,
        None => return,
    };
    if pressed {
        let mut pressed_list = PRESSED.lock().unwrap();
        if !pressed_list.contains(&index) {
            pressed_list.push(index);
        }
    } else if let Ok(mut pressed_list) = PRESSED.lock() {
        pressed_list.retain(|&i| i != index);
    }

    with_device(|device| {
        let mut events = vec![key_event(code, if pressed { 1 } else { 0 })];
        // Digital triggers also move the matching analog axis.
        if index == btn::LT || index == btn::RT {
            let abs = if index == btn::LT { ABS_Z } else { ABS_RZ };
            events.push(abs_event(abs, if pressed { 32767 } else { 0 }));
        }
        events.push(syn_event());
        device.emit(&events);
    });
}

pub fn inject_axis(_id: u32, index: u32, value: i32) {
    let code = match abs_of(index) {
        Some(code) => code,
        None => return,
    };
    with_device(|device| {
        device.emit(&[abs_event(code, value), syn_event()]);
    });
}

pub fn reset() {
    let held: Vec<u32> = PRESSED.lock().map(|p| p.clone()).unwrap_or_default();
    let mut events: Vec<InputEvent> = held
        .iter()
        .filter_map(|&index| key_of(index).map(|code| key_event(code, 0)))
        .collect();
    for index in [
        axis::LEFT_X,
        axis::LEFT_Y,
        axis::RIGHT_X,
        axis::RIGHT_Y,
        axis::LEFT_TRIGGER,
        axis::RIGHT_TRIGGER,
    ] {
        if let Some(code) = abs_of(index) {
            events.push(abs_event(code, 0));
        }
    }
    events.push(syn_event());
    with_device(|device| device.emit(&events));
    if let Ok(mut pressed_list) = PRESSED.lock() {
        pressed_list.clear();
    }
}

//! Windows virtual gamepad backend built on ViGEm.
//!
//! Windows has no built-in API to create a virtual controller, the de-facto
//! standard is the ViGEmBus driver plus `ViGEmClient.dll`. Both are optional:
//! the DLL is loaded at runtime and, when it or the driver is missing, the
//! gamepad passthrough is simply disabled while everything else keeps working.
//!
//! The virtual device is an Xbox 360 pad, which every game and launcher on
//! Windows already understands (XInput).

use std::ffi::c_void;
use std::sync::Mutex;

use hbb_common::log;

use crate::gamepad_ids::{axis, btn};

/// `VIGEM_ERROR_NONE`
const VIGEM_ERROR_NONE: u32 = 0x2000_0000;

/// XInput button mask bits used by `XUSB_REPORT`.
const XUSB_GAMEPAD_DPAD_UP: u16 = 0x0001;
const XUSB_GAMEPAD_DPAD_DOWN: u16 = 0x0002;
const XUSB_GAMEPAD_DPAD_LEFT: u16 = 0x0004;
const XUSB_GAMEPAD_DPAD_RIGHT: u16 = 0x0008;
const XUSB_GAMEPAD_START: u16 = 0x0010;
const XUSB_GAMEPAD_BACK: u16 = 0x0020;
const XUSB_GAMEPAD_LEFT_THUMB: u16 = 0x0040;
const XUSB_GAMEPAD_RIGHT_THUMB: u16 = 0x0080;
const XUSB_GAMEPAD_LEFT_SHOULDER: u16 = 0x0100;
const XUSB_GAMEPAD_RIGHT_SHOULDER: u16 = 0x0200;
const XUSB_GAMEPAD_GUIDE: u16 = 0x0400;
const XUSB_GAMEPAD_A: u16 = 0x1000;
const XUSB_GAMEPAD_B: u16 = 0x2000;
const XUSB_GAMEPAD_X: u16 = 0x4000;
const XUSB_GAMEPAD_Y: u16 = 0x8000;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct XusbReport {
    buttons: u16,
    left_trigger: u8,
    right_trigger: u8,
    thumb_lx: i16,
    thumb_ly: i16,
    thumb_rx: i16,
    thumb_ry: i16,
}

type ClientRef = *mut c_void;
type TargetRef = *mut c_void;

type AllocClient = unsafe extern "system" fn() -> ClientRef;
type Connect = unsafe extern "system" fn(ClientRef) -> u32;
type AllocTarget = unsafe extern "system" fn() -> TargetRef;
type TargetAdd = unsafe extern "system" fn(ClientRef, TargetRef) -> u32;
type TargetUpdate = unsafe extern "system" fn(ClientRef, TargetRef, XusbReport) -> u32;

extern "system" {
    fn LoadLibraryA(name: *const u8) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
}

struct Api {
    connect: Connect,
    target_add: TargetAdd,
    target_update: TargetUpdate,
}

struct State {
    api: Api,
    client: ClientRef,
    target: TargetRef,
    report: XusbReport,
}

unsafe impl Send for State {}

lazy_static::lazy_static! {
    static ref STATE: Mutex<Option<State>> = Mutex::new(None);
    static ref CREATE_FAILED: Mutex<bool> = Mutex::new(false);
}

fn symbol(module: *mut c_void, name: &str) -> *mut c_void {
    let mut buf = Vec::with_capacity(name.len() + 1);
    buf.extend_from_slice(name.as_bytes());
    buf.push(0);
    unsafe { GetProcAddress(module, buf.as_ptr()) }
}

fn ensure_device() -> Option<()> {
    let mut state = STATE.lock().unwrap();
    if state.is_some() {
        return Some(());
    }
    if *CREATE_FAILED.lock().unwrap() {
        return None;
    }

    match unsafe { create() } {
        Some(created) => {
            *state = Some(created);
            Some(())
        }
        None => {
            *CREATE_FAILED.lock().unwrap() = true;
            None
        }
    }
}

unsafe fn create() -> Option<State> {
    let module = LoadLibraryA(b"ViGEmClient.dll\0".as_ptr());
    if module.is_null() {
        log::warn!(
            "ViGEmClient.dll not found next to the executable, gamepad passthrough on Windows \
             requires the ViGEmBus driver and its client library"
        );
        return None;
    }
    let alloc_client = symbol(module, "vigem_alloc");
    let connect = symbol(module, "vigem_connect");
    let alloc_target = symbol(module, "vigem_target_alloc_x360");
    let target_add = symbol(module, "vigem_target_add");
    let target_update = symbol(module, "vigem_target_x360_update");
    if alloc_client.is_null()
        || connect.is_null()
        || alloc_target.is_null()
        || target_add.is_null()
        || target_update.is_null()
    {
        log::warn!("ViGEmClient.dll does not export the expected entry points");
        return None;
    }

    let alloc_client: AllocClient = std::mem::transmute(alloc_client);
    let api = Api {
        connect: std::mem::transmute(connect),
        target_add: std::mem::transmute(target_add),
        target_update: std::mem::transmute(target_update),
    };
    let alloc_target: AllocTarget = std::mem::transmute(alloc_target);

    let client = alloc_client();
    if client.is_null() {
        log::warn!("vigem_alloc failed");
        return None;
    }
    let error = (api.connect)(client);
    if error != VIGEM_ERROR_NONE {
        log::warn!(
            "vigem_connect failed ({:#x}), is the ViGEmBus driver installed?",
            error
        );
        return None;
    }
    let target = alloc_target();
    if target.is_null() {
        log::warn!("vigem_target_alloc_x360 failed");
        return None;
    }
    let error = (api.target_add)(client, target);
    if error != VIGEM_ERROR_NONE {
        log::warn!("vigem_target_add failed ({:#x})", error);
        return None;
    }
    log::info!("ViGEm virtual Xbox 360 gamepad created");
    Some(State {
        api,
        client,
        target,
        report: XusbReport::default(),
    })
}

fn push(state: &State, report: XusbReport) {
    // SAFETY: the client / target handles come from ViGEm and stay valid for
    // the lifetime of the process.
    unsafe {
        (state.api.target_update)(state.client, state.target, report);
    }
}

fn set_button(report: &mut XusbReport, index: u32, pressed: bool) {
    let mask = match index {
        btn::A => XUSB_GAMEPAD_A,
        btn::B => XUSB_GAMEPAD_B,
        btn::X => XUSB_GAMEPAD_X,
        btn::Y => XUSB_GAMEPAD_Y,
        btn::LB => XUSB_GAMEPAD_LEFT_SHOULDER,
        btn::RB => XUSB_GAMEPAD_RIGHT_SHOULDER,
        btn::BACK => XUSB_GAMEPAD_BACK,
        btn::START => XUSB_GAMEPAD_START,
        btn::GUIDE => XUSB_GAMEPAD_GUIDE,
        btn::L3 => XUSB_GAMEPAD_LEFT_THUMB,
        btn::R3 => XUSB_GAMEPAD_RIGHT_THUMB,
        btn::DPAD_UP => XUSB_GAMEPAD_DPAD_UP,
        btn::DPAD_DOWN => XUSB_GAMEPAD_DPAD_DOWN,
        btn::DPAD_LEFT => XUSB_GAMEPAD_DPAD_LEFT,
        btn::DPAD_RIGHT => XUSB_GAMEPAD_DPAD_RIGHT,
        _ => return,
    };
    if pressed {
        report.buttons |= mask;
    } else {
        report.buttons &= !mask;
    }
}

pub fn inject_button(_id: u32, index: u32, pressed: bool) {
    if ensure_device().is_none() {
        return;
    }
    let mut state = STATE.lock().unwrap();
    if let Some(ref mut state) = *state {
        set_button(&mut state.report, index, pressed);
        let level = if pressed { 255 } else { 0 };
        if index == btn::LT {
            state.report.left_trigger = level;
        } else if index == btn::RT {
            state.report.right_trigger = level;
        }
        let report = state.report;
        push(state, report);
    }
}

pub fn inject_axis(_id: u32, index: u32, value: i32) {
    if ensure_device().is_none() {
        return;
    }
    let mut state = STATE.lock().unwrap();
    if let Some(ref mut state) = *state {
        let value = value.clamp(i16::MIN as i32, i16::MAX as i32) as i16;
        match index {
            axis::LEFT_X => state.report.thumb_lx = value,
            axis::LEFT_Y => state.report.thumb_ly = value,
            axis::RIGHT_X => state.report.thumb_rx = value,
            axis::RIGHT_Y => state.report.thumb_ry = value,
            axis::LEFT_TRIGGER => {
                state.report.left_trigger = ((value.max(0) as i32) * 255 / 32767) as u8
            }
            axis::RIGHT_TRIGGER => {
                state.report.right_trigger = ((value.max(0) as i32) * 255 / 32767) as u8
            }
            _ => return,
        }
        let report = state.report;
        push(state, report);
    }
}

pub fn reset() {
    let mut state = STATE.lock().unwrap();
    if let Some(ref mut state) = *state {
        state.report = XusbReport::default();
        let report = state.report;
        push(state, report);
    }
}

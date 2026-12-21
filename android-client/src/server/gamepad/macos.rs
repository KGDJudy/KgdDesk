//! macOS virtual gamepad backend.
//!
//! macOS has no public user-space API to inject controller input, except the
//! `IOHIDUserDevice` family which creates a virtual HID device from user space
//! without a kernel extension. Apple gates it behind the restricted
//! `com.apple.developer.hid.virtual.device` entitlement, therefore device
//! creation is attempted lazily and a failure is reported once instead of
//! spamming the log on every event.
//!
//! The virtual device is a generic HID gamepad: 16 buttons, one hat switch and
//! six 16-bit axes (left stick X/Y, right stick Z/Rz, triggers Rx/Ry). Games
//! read it through SDL / GameController the same way they read a USB pad.

use std::ffi::{c_char, c_void};
use std::sync::{Mutex, OnceLock};

use hbb_common::log;

use crate::gamepad_ids::{axis, btn};

/// 16 buttons (2 bytes) + hat (1 byte) + 6 signed 16-bit axes (12 bytes).
const REPORT_LEN: usize = 15;

type DeviceRef = *mut c_void;
type CreateFn = unsafe extern "C" fn(*const c_void, *const c_void) -> DeviceRef;
type HandleFn = unsafe extern "C" fn(DeviceRef, *const u8, isize) -> i32;

extern "C" {
    fn dlopen(filename: *const c_char, flag: i32) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

const RTLD_LAZY: i32 = 0x1;

/// Build the HID report descriptor of a generic gamepad.
const REPORT_DESCRIPTOR: &[u8] = &[
    0x05, 0x01, // Usage Page (Generic Desktop)
    0x09, 0x05, // Usage (Game Pad)
    0xA1, 0x01, // Collection (Application)
    0x05, 0x09, //   Usage Page (Button)
    0x19, 0x01, //   Usage Minimum (Button 1)
    0x29, 0x10, //   Usage Maximum (Button 16)
    0x15, 0x00, //   Logical Minimum (0)
    0x25, 0x01, //   Logical Maximum (1)
    0x75, 0x01, //   Report Size (1)
    0x95, 0x10, //   Report Count (16)
    0x81, 0x02, //   Input (Data, Variable, Absolute)
    0x05, 0x01, //   Usage Page (Generic Desktop)
    0x09, 0x39, //   Usage (Hat Switch)
    0x15, 0x00, //   Logical Minimum (0)
    0x25, 0x07, //   Logical Maximum (7)
    0x35, 0x00, //   Physical Minimum (0)
    0x46, 0x3B, 0x01, //   Physical Maximum (315)
    0x65, 0x14, //   Unit (Eng. Rotation: degrees)
    0x75, 0x04, //   Report Size (4)
    0x95, 0x01, //   Report Count (1)
    0x81, 0x42, //   Input (Data, Variable, Absolute, Null State)
    0x65, 0x00, //   Unit (None)
    0x75, 0x04, //   Report Size (4)
    0x95, 0x01, //   Report Count (1)
    0x81, 0x03, //   Input (Constant, Variable, Absolute)
    0x05, 0x01, //   Usage Page (Generic Desktop)
    0x09, 0x30, //   Usage (X)
    0x09, 0x31, //   Usage (Y)
    0x09, 0x32, //   Usage (Z)
    0x09, 0x35, //   Usage (Rz)
    0x16, 0x00, 0x80, //   Logical Minimum (-32768)
    0x26, 0xFF, 0x7F, //   Logical Maximum (32767)
    0x75, 0x10, //   Report Size (16)
    0x95, 0x04, //   Report Count (4)
    0x81, 0x02, //   Input (Data, Variable, Absolute)
    0x09, 0x33, //   Usage (Rx), left trigger
    0x09, 0x34, //   Usage (Ry), right trigger
    0x95, 0x02, //   Report Count (2)
    0x81, 0x02, //   Input (Data, Variable, Absolute)
    0xC0, // End Collection
];

struct Api {
    create: CreateFn,
    handle: HandleFn,
}

/// Resolve the `IOHIDUserDevice` entry points once.
fn api() -> Option<&'static Api> {
    static API: OnceLock<Option<Api>> = OnceLock::new();
    API.get_or_init(|| unsafe {
        let path = std::ffi::CString::new("/System/Library/Frameworks/IOKit.framework/IOKit")
            .ok()?;
        let mut handle = dlopen(path.as_ptr(), RTLD_LAZY);
        if handle.is_null() {
            // The framework is normally already loaded; fall back to a global
            // symbol lookup.
            handle = dlopen(std::ptr::null(), RTLD_LAZY);
        }
        if handle.is_null() {
            return None;
        }
        let create = dlsym(handle, b"IOHIDUserDeviceCreate\0".as_ptr() as *const c_char);
        let handle_report =
            dlsym(handle, b"IOHIDUserDeviceHandleReport\0".as_ptr() as *const c_char);
        if create.is_null() || handle_report.is_null() {
            return None;
        }
        Some(Api {
            create: std::mem::transmute::<*mut c_void, CreateFn>(create),
            handle: std::mem::transmute::<*mut c_void, HandleFn>(handle_report),
        })
    })
    .as_ref()
}

#[derive(Default)]
struct PadReport {
    buttons: u16,
    axes: [i16; axis::COUNT],
}

impl PadReport {
    fn new() -> Self {
        let mut pad = Self::default();
        pad.reset();
        pad
    }

    fn reset(&mut self) {
        self.buttons = 0;
        self.axes = [0; axis::COUNT];
    }

    fn set_button(&mut self, index: u32, pressed: bool) {
        if index >= 16 {
            return;
        }
        let mask = 1u16 << index;
        if pressed {
            self.buttons |= mask;
        } else {
            self.buttons &= !mask;
        }
    }

    fn set_axis(&mut self, index: u32, value: i32) {
        if let Some(slot) = self.axes.get_mut(index as usize) {
            *slot = value.clamp(i16::MIN as i32, i16::MAX as i32) as i16;
        }
    }

    /// Standard 8-direction hat from the D-pad buttons, `15` means centered.
    fn hat(&self) -> u8 {
        let up = self.buttons & (1 << btn::DPAD_UP) != 0;
        let down = self.buttons & (1 << btn::DPAD_DOWN) != 0;
        let left = self.buttons & (1 << btn::DPAD_LEFT) != 0;
        let right = self.buttons & (1 << btn::DPAD_RIGHT) != 0;
        match (up, right, down, left) {
            (true, false, false, false) => 0,
            (true, true, false, false) => 1,
            (false, true, false, false) => 2,
            (false, true, true, false) => 3,
            (false, false, true, false) => 4,
            (false, false, true, true) => 5,
            (false, false, false, true) => 6,
            (true, false, false, true) => 7,
            _ => 15,
        }
    }

    fn encode(&self) -> [u8; REPORT_LEN] {
        let mut report = [0u8; REPORT_LEN];
        report[0] = (self.buttons & 0xFF) as u8;
        report[1] = (self.buttons >> 8) as u8;
        report[2] = self.hat();
        let order = [
            axis::LEFT_X,
            axis::LEFT_Y,
            axis::RIGHT_X,
            axis::RIGHT_Y,
            axis::LEFT_TRIGGER,
            axis::RIGHT_TRIGGER,
        ];
        for (i, id) in order.iter().enumerate() {
            let value = self.axes[*id as usize];
            let offset = 3 + i * 2;
            report[offset] = (value & 0xFF) as u8;
            report[offset + 1] = ((value >> 8) & 0xFF) as u8;
        }
        report
    }
}

struct State {
    device: DeviceRef,
    report: PadReport,
}

// The device handle is only used through IOKit calls, which are thread safe.
unsafe impl Send for State {}

lazy_static::lazy_static! {
    static ref STATE: Mutex<Option<State>> = Mutex::new(None);
    /// Set once device creation failed, so the reason is logged a single time
    /// and the failing call is not repeated for every single event.
    static ref CREATE_FAILED: Mutex<bool> = Mutex::new(false);
}

/// Create the virtual device. Returns `None` when the build is not entitled.
fn ensure_device() -> Option<()> {
    let mut state = STATE.lock().unwrap();
    if state.is_some() {
        return Some(());
    }
    if *CREATE_FAILED.lock().unwrap() {
        return None;
    }

    let api = match api() {
        Some(api) => api,
        None => {
            log::warn!("macOS virtual gamepad: IOHIDUserDevice is unavailable");
            *CREATE_FAILED.lock().unwrap() = true;
            return None;
        }
    };

    let device = unsafe { create_device(api) };
    match device {
        Some(device) => {
            log::info!("macOS virtual gamepad created");
            *state = Some(State {
                device,
                report: PadReport::new(),
            });
            Some(())
        }
        None => {
            log::warn!(
                "macOS virtual gamepad: IOHIDUserDeviceCreate failed, the build must be signed \
                 with the com.apple.developer.hid.virtual.device entitlement to inject gamepad \
                 input on macOS"
            );
            *CREATE_FAILED.lock().unwrap() = true;
            None
        }
    }
}

unsafe fn create_device(api: &Api) -> Option<DeviceRef> {
    use core_foundation::base::{CFType, TCFType};
    use core_foundation::data::CFData;
    use core_foundation::dictionary::CFDictionary;
    use core_foundation::number::CFNumber;
    use core_foundation::string::CFString;

    let pairs: Vec<(CFString, CFType)> = vec![
        (
            CFString::new("IOHIDReportDescriptor"),
            CFData::from_buffer(REPORT_DESCRIPTOR).as_CFType(),
        ),
        (
            CFString::new("IOHIDVendorID"),
            CFNumber::from(0x2E8Ai32).as_CFType(),
        ),
        (
            CFString::new("IOHIDProductID"),
            CFNumber::from(0x1D0Fi32).as_CFType(),
        ),
        (
            CFString::new("IOHIDVersionNumber"),
            CFNumber::from(0x0100i32).as_CFType(),
        ),
        (
            CFString::new("IOHIDPrimaryUsagePage"),
            CFNumber::from(0x01i32).as_CFType(),
        ),
        (
            CFString::new("IOHIDPrimaryUsage"),
            CFNumber::from(0x05i32).as_CFType(),
        ),
        (CFString::new("IOHIDCountryCode"), CFNumber::from(0i32).as_CFType()),
        (
            CFString::new("IOHIDProduct"),
            CFString::new("KgdDesk Virtual Gamepad").as_CFType(),
        ),
        (
            CFString::new("IOHIDManufacturer"),
            CFString::new("KgdDesk").as_CFType(),
        ),
        (
            CFString::new("IOHIDSerialNumber"),
            CFString::new("KGD-DESK-0001").as_CFType(),
        ),
        (
            CFString::new("IOHIDTransport"),
            CFString::new("USB").as_CFType(),
        ),
    ];
    let properties = CFDictionary::from_CFType_pairs(&pairs);
    let device = (api.create)(
        std::ptr::null(),
        properties.as_concrete_TypeRef() as *const c_void,
    );
    if device.is_null() {
        None
    } else {
        Some(device)
    }
}

fn send_bytes(bytes: &[u8; REPORT_LEN]) {
    let api = match api() {
        Some(api) => api,
        None => return,
    };
    let state = STATE.lock().unwrap();
    if let Some(ref state) = *state {
        unsafe {
            (api.handle)(state.device, bytes.as_ptr(), bytes.len() as isize);
        }
    }
}

pub fn inject_button(_id: u32, index: u32, pressed: bool) {
    if ensure_device().is_none() {
        return;
    }
    let mut state = STATE.lock().unwrap();
    if let Some(ref mut state) = *state {
        state.report.set_button(index, pressed);
        if index == btn::LT {
            state
                .report
                .set_axis(axis::LEFT_TRIGGER, if pressed { axis::TRIGGER_MAX } else { 0 });
        } else if index == btn::RT {
            state.report.set_axis(
                axis::RIGHT_TRIGGER,
                if pressed { axis::TRIGGER_MAX } else { 0 },
            );
        }
        let report = state.report.encode();
        drop(state);
        send_bytes(&report);
    }
}

pub fn inject_axis(_id: u32, index: u32, value: i32) {
    if ensure_device().is_none() {
        return;
    }
    let mut state = STATE.lock().unwrap();
    if let Some(ref mut state) = *state {
        state.report.set_axis(index, value);
        let report = state.report.encode();
        drop(state);
        send_bytes(&report);
    }
}

pub fn reset() {
    let mut state = STATE.lock().unwrap();
    if let Some(ref mut state) = *state {
        state.report.reset();
        let report = state.report.encode();
        drop(state);
        send_bytes(&report);
    }
}


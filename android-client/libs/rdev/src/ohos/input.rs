//! OpenHarmony（KaihongOS）输入后端。
//!
//! 鸿蒙没有 X11/Wayland/uinput，注入走系统 NDK 的 `multimodalinput`：
//! `OH_Input_CreateKeyEvent` + `OH_Input_InjectKeyEvent`、
//! `OH_Input_CreateMouseEvent` + `OH_Input_InjectMouseEvent`（`libohinput.so`）。
//!
//! 第三方应用没有 `ohos.permission.CONTROL_DEVICE`，必须先调
//! `OH_Input_RequestInjection` 让用户在系统弹窗里授权，之后注入才生效；
//! 掩码为空时，注入接口返回 `INPUT_PERMISSION_DENIED(201)`。
//!
//! 兼容性：`libohinput.so` 是 OpenHarmony API 26 / KaihongOS 6.x 才带的库。
//! KaihongOS 5.0（OpenHarmony API 12）没有这个 .so，如果链接期写死
//! `DT_NEEDED libohinput.so`，整个 librustdesk.so 在 5.0 上会加载失败，
//! 连主控端都用不了。所以这里改成运行时 `dlopen`：库在就注入（被控端可控），
//! 库不在就退化为不可注入（仅主控端/仅观看），不影响进程启动。

use std::ffi::{c_char, c_int, c_void};
use std::mem::transmute;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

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

const RTLD_LAZY: c_int = 1;

extern "C" {
    fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

struct Api {
    inject_key_event: unsafe extern "C" fn(*const InputKeyEvent) -> c_int,
    create_key_event: unsafe extern "C" fn() -> *mut InputKeyEvent,
    destroy_key_event: unsafe extern "C" fn(*mut *mut InputKeyEvent),
    set_key_event_action: unsafe extern "C" fn(*mut InputKeyEvent, c_int),
    set_key_event_key_code: unsafe extern "C" fn(*mut InputKeyEvent, c_int),
    set_key_event_action_time: unsafe extern "C" fn(*mut InputKeyEvent, i64),

    inject_mouse_event: unsafe extern "C" fn(*const InputMouseEvent) -> c_int,
    create_mouse_event: unsafe extern "C" fn() -> *mut InputMouseEvent,
    destroy_mouse_event: unsafe extern "C" fn(*mut *mut InputMouseEvent),
    set_mouse_event_action: unsafe extern "C" fn(*mut InputMouseEvent, c_int),
    set_mouse_event_display_x: unsafe extern "C" fn(*mut InputMouseEvent, c_int),
    set_mouse_event_display_y: unsafe extern "C" fn(*mut InputMouseEvent, c_int),
    set_mouse_event_button: unsafe extern "C" fn(*mut InputMouseEvent, c_int),
    set_mouse_event_axis_type: unsafe extern "C" fn(*mut InputMouseEvent, c_int),
    set_mouse_event_axis_value: unsafe extern "C" fn(*mut InputMouseEvent, f32),
    set_mouse_event_action_time: unsafe extern "C" fn(*mut InputMouseEvent, i64),

    request_injection: unsafe extern "C" fn(Option<unsafe extern "C" fn(status: c_int)>) -> c_int,
    query_authorized_status: unsafe extern "C" fn(*mut c_int) -> c_int,
    cancel_injection: unsafe extern "C" fn(),
}

static API: OnceLock<Option<Api>> = OnceLock::new();

fn api() -> Option<&'static Api> {
    API.get_or_init(|| unsafe {
        let handle = dlopen(b"libohinput.so\0".as_ptr() as *const c_char, RTLD_LAZY);
        if handle.is_null() {
            set_load_err("libohinput.so missing");
            log::warn!("libohinput.so 不存在（KaihongOS 5.0 / API 12 无输入注入 NDK），键鼠注入不可用");
            return None;
        }
        macro_rules! sym {
            ($name:literal) => {{
                let p = dlsym(handle, concat!($name, "\0").as_ptr() as *const c_char);
                if p.is_null() {
                    set_load_err(concat!("missing symbol ", $name));
                    log::warn!("libohinput.so 缺少符号 {}", $name);
                    return None;
                }
                transmute(p)
            }};
        }
        Some(Api {
            inject_key_event: sym!("OH_Input_InjectKeyEvent"),
            create_key_event: sym!("OH_Input_CreateKeyEvent"),
            destroy_key_event: sym!("OH_Input_DestroyKeyEvent"),
            set_key_event_action: sym!("OH_Input_SetKeyEventAction"),
            set_key_event_key_code: sym!("OH_Input_SetKeyEventKeyCode"),
            set_key_event_action_time: sym!("OH_Input_SetKeyEventActionTime"),

            inject_mouse_event: sym!("OH_Input_InjectMouseEvent"),
            create_mouse_event: sym!("OH_Input_CreateMouseEvent"),
            destroy_mouse_event: sym!("OH_Input_DestroyMouseEvent"),
            set_mouse_event_action: sym!("OH_Input_SetMouseEventAction"),
            set_mouse_event_display_x: sym!("OH_Input_SetMouseEventDisplayX"),
            set_mouse_event_display_y: sym!("OH_Input_SetMouseEventDisplayY"),
            set_mouse_event_button: sym!("OH_Input_SetMouseEventButton"),
            set_mouse_event_axis_type: sym!("OH_Input_SetMouseEventAxisType"),
            set_mouse_event_axis_value: sym!("OH_Input_SetMouseEventAxisValue"),
            set_mouse_event_action_time: sym!("OH_Input_SetMouseEventActionTime"),

            request_injection: sym!("OH_Input_RequestInjection"),
            query_authorized_status: sym!("OH_Input_QueryAuthorizedStatus"),
            cancel_injection: sym!("OH_Input_CancelInjection"),
        })
    })
    .as_ref()
}

/// 当前平台是否提供输入注入能力（libohinput.so 可加载）。
pub fn injection_supported() -> bool {
    api().is_some()
}

#[repr(C)]
struct Timespec {
    tv_sec: i64,
    tv_nsec: i64,
}
extern "C" {
    fn clock_gettime(clk_id: c_int, tp: *mut Timespec) -> c_int;
}

/// OH_Input 要求 actionTime 为“开机以来的微秒数”，不是 Unix 毫秒时间戳。
fn now_us() -> i64 {
    let mut ts = Timespec { tv_sec: 0, tv_nsec: 0 };
    unsafe {
        // CLOCK_MONOTONIC = 1
        let _ = clock_gettime(1, &mut ts);
    }
    ts.tv_sec * 1_000_000 + ts.tv_nsec / 1_000
}

/// 当前进程是否已拿到注入授权。
pub fn is_authorized() -> bool {
    let Some(api) = api() else {
        return false;
    };
    let mut status: c_int = 0;
    // AUTHORIZED = 2
    unsafe { (api.query_authorized_status)(&mut status) == INPUT_SUCCESS && status == 2 }
}

/// 触发系统授权弹窗并返回原始错误码；-1 表示 libohinput/符号缺失，-2 表示该库未实现该接口。
pub fn request_authorization_code() -> c_int {
    let _ = uinput();
    let Some(api) = api() else {
        log::warn!("该设备不支持输入注入，跳过授权请求");
        return -1;
    };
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
        let ret = (api.request_injection)(Some(on_result));
        log::info!("OH_Input_RequestInjection => {}", ret);
        if ret == INPUT_SUCCESS || ret == 3900005 || ret == 3900007 {
            AUTH_REQUEST_SENT.store(true, Ordering::Relaxed);
        }
        ret
    }
}

/// 触发系统授权弹窗。已经授权过会直接回调 AUTHORIZED。
pub fn request_authorization() -> bool {
    let ret = request_authorization_code();
    ret == INPUT_SUCCESS || ret == 3900007 || ret == 3900005 || ret == 3900006
}

/// 是否已经因为「未授权」触发过注入授权弹窗（避免每个事件都弹窗）。
static AUTH_REQUESTED: OnceLock<std::sync::Mutex<Option<std::time::Instant>>> = OnceLock::new();

/// 注入前确保已经请求过系统授权：未授权时最多每 5 秒触发一次弹窗（首次等待用户点「允许」）。
fn ensure_authorization() {
    if INJECT_WORKS.load(Ordering::Relaxed) {
        return;
    }
    let Some(api) = api() else {
        return;
    };
    if is_authorized() {
        return;
    }
    let slot = AUTH_REQUESTED.get_or_init(|| std::sync::Mutex::new(None));
    let Ok(mut guard) = slot.lock() else {
        return;
    };
    let now = std::time::Instant::now();
    if let Some(last) = *guard {
        if now.duration_since(last) < std::time::Duration::from_secs(5) {
            return;
        }
    }
    // 不在远端输入事件路径里自动弹系统授权框：授权框只能由用户在“设置-服务授权检测-修复”里主动触发，
    // 避免未确认的系统弹窗残留导致本端窗口无法点击。
    let _ = (&mut *guard, now);
}

static INJECT_WORKS: AtomicBool = AtomicBool::new(false);
static LAST_KEY_RET: AtomicI32 = AtomicI32::new(-999);
static LAST_MOUSE_RET: AtomicI32 = AtomicI32::new(-999);
static OK_COUNT: AtomicI32 = AtomicI32::new(0);
static ERR_COUNT: AtomicI32 = AtomicI32::new(0);
static AUTH_REQUEST_SENT: AtomicBool = AtomicBool::new(false);

static JS_QUEUE: std::sync::Mutex<std::collections::VecDeque<String>> = std::sync::Mutex::new(std::collections::VecDeque::new());
static JS_QUEUE_OK: AtomicI32 = AtomicI32::new(0);

fn queue_for_js(ev: String) {
    if let Ok(mut q) = JS_QUEUE.lock() {
        if q.len() < 2048 {
            q.push_back(ev);
            JS_QUEUE_OK.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// 取出待由 ArkTS 通过 multimodalInput.inputEventClient 注入的事件（每行一条）。
pub fn take_js_queued_events() -> String {
    let q = JS_QUEUE.lock().map(|mut g| std::mem::take(&mut *g)).unwrap_or_default();
    let mut out = String::new();
    for line in q {
        out.push_str(&line);
        out.push('\n');
    }
    out
}
static LOAD_ERR: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

fn set_load_err(e: &str) {
    if let Ok(mut g) = LOAD_ERR.lock() {
        if g.is_none() {
            *g = Some(e.to_string());
        }
    }
}


// ======================= uinput 兜底后端 =======================
// 这台 KaihongOS 的 mmi-service 把设备判定为非 PC（OH_Input_RequestInjection 返回 801，
// NativeInjectCheck 直接返回 201），系统 NDK 注入完全不可用。这里退回到 Linux 内核
// /dev/uinput 创建虚拟键鼠，绕过 mmi-service 直接向 evdev 注入。

#[repr(C)]
#[derive(Clone, Copy)]
struct UinputInputId { bustype: u16, vendor: u16, product: u16, version: u16 }

#[repr(C)]
struct UinputUserDev {
    name: [u8; 80],
    id: UinputInputId,
    ff_effects_max: u32,
    absmax: [i32; 64],
    absmin: [i32; 64],
    absfuzz: [i32; 64],
    absflat: [i32; 64],
}

#[repr(C)]
struct TimeVal { tv_sec: i64, tv_usec: i64 }

#[repr(C)]
struct InputEvent {
    time: TimeVal,
    type_: u16,
    code: u16,
    value: i32,
}

const EV_SYN: u16 = 0;
const EV_KEY: u16 = 1;
const EV_REL: u16 = 2;
const EV_ABS: u16 = 3;
const SYN_REPORT: u16 = 0;
const REL_X: u16 = 0;
const REL_Y: u16 = 1;
const REL_HWHEEL: u16 = 6;
const REL_WHEEL: u16 = 8;
const ABS_X: u16 = 0;
const ABS_Y: u16 = 1;
const BTN_LEFT: u16 = 0x110;   // 272
const BTN_RIGHT: u16 = 0x111;  // 273
const BTN_MIDDLE: u16 = 0x112; // 274
const BTN_SIDE: u16 = 0x113;   // 275
const BTN_EXTRA: u16 = 0x114;  // 276

// x86_64 Linux ioctl 常量
const UI_SET_EVBIT: u64 = 0x40045564;
const UI_SET_KEYBIT: u64 = 0x40045565;
const UI_SET_RELBIT: u64 = 0x40045566;
const UI_SET_ABSBIT: u64 = 0x40045567;
const UI_SET_PROPBIT: u64 = 0x4004556e;
const UI_DEV_CREATE: u64 = 0x5501;

const O_WRONLY: c_int = 1;
const O_NONBLOCK: c_int = 0o4000;
const O_CLOEXEC: c_int = 0o2000000;

extern "C" {
    fn open(path: *const c_char, flags: c_int, ...) -> c_int;
    fn close(fd: c_int) -> c_int;
    fn ioctl(fd: c_int, req: u64, ...) -> c_int;
    fn write(fd: c_int, buf: *const c_void, count: usize) -> isize;
    fn gettimeofday(tv: *mut TimeVal, tz: *mut c_void) -> c_int;
}

struct UinputState {
    fd: c_int,
    screen_w: i32,
    screen_h: i32,
}

unsafe impl Send for UinputState {}

static UINPUT: OnceLock<Option<std::sync::Mutex<UinputState>>> = OnceLock::new();
static UINPUT_DIAG: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

fn set_uinput_diag(s: String) {
    if let Ok(mut g) = UINPUT_DIAG.lock() { *g = s; }
}

fn write_event_raw(fd: c_int, type_: u16, code: u16, value: i32) -> bool {
    let mut tv = TimeVal { tv_sec: 0, tv_usec: 0 };
    unsafe { gettimeofday(&mut tv, std::ptr::null_mut()); }
    let ev = InputEvent { time: tv, type_, code, value };
    let n = unsafe { write(fd, &ev as *const _ as *const c_void, std::mem::size_of::<InputEvent>()) };
    n == std::mem::size_of::<InputEvent>() as isize
}

fn write_syn(fd: c_int) {
    let _ = write_event_raw(fd, EV_SYN, SYN_REPORT, 0);
}

fn screen_size() -> (i32, i32) {
    unsafe {
        let h = dlopen(b"libnative_display_manager.so\0".as_ptr() as *const c_char, RTLD_LAZY);
        if h.is_null() { return (0, 0); }
        let fw = dlsym(h, b"OH_NativeDisplayManager_GetDefaultDisplayWidth\0".as_ptr() as *const c_char);
        let fh = dlsym(h, b"OH_NativeDisplayManager_GetDefaultDisplayHeight\0".as_ptr() as *const c_char);
        if fw.is_null() || fh.is_null() { return (0, 0); }
        let getw: unsafe extern "C" fn(*mut i32) -> i32 = transmute(fw);
        let geth: unsafe extern "C" fn(*mut i32) -> i32 = transmute(fh);
        let mut w = 0i32; let mut hh = 0i32;
        if getw(&mut w) == 0 && geth(&mut hh) == 0 && w > 0 && hh > 0 {
            return (w, hh);
        }
    }
    (0, 0)
}

fn init_uinput() -> Option<std::sync::Mutex<UinputState>> {
    let paths: [&[u8]; 2] = [b"/dev/uinput\0", b"/dev/input/uinput\0"];
    let mut fd: c_int = -1;
    let mut last_errno: c_int = 0;
    for path in paths.iter() {
        fd = unsafe { open(path.as_ptr() as *const c_char, O_WRONLY | O_NONBLOCK | O_CLOEXEC) };
        if fd >= 0 {
            break;
        }
        last_errno = std::io::Error::last_os_error().raw_os_error().unwrap_or(-1);
    }
    if fd < 0 {
        set_uinput_diag(format!("uinput=open_failed errno={}", last_errno));
        log::warn!("uinput open failed errno={}", last_errno);
        return None;
    }
    unsafe {
        let _ = ioctl(fd, UI_SET_EVBIT, EV_KEY as c_int);
        let _ = ioctl(fd, UI_SET_EVBIT, EV_REL as c_int);
        let _ = ioctl(fd, UI_SET_EVBIT, EV_ABS as c_int);
        let _ = ioctl(fd, UI_SET_ABSBIT, ABS_X as c_int);
        let _ = ioctl(fd, UI_SET_ABSBIT, ABS_Y as c_int);
        let _ = ioctl(fd, UI_SET_PROPBIT, 0 as c_int);
        for code in 0..=280u32 {
            let _ = ioctl(fd, UI_SET_KEYBIT, code as c_int);
        }
        let _ = ioctl(fd, UI_SET_RELBIT, REL_X as c_int);
        let _ = ioctl(fd, UI_SET_RELBIT, REL_Y as c_int);
        let _ = ioctl(fd, UI_SET_RELBIT, REL_WHEEL as c_int);
        let _ = ioctl(fd, UI_SET_RELBIT, REL_HWHEEL as c_int);
    }
    let mut dev = UinputUserDev {
        name: [0u8; 80],
        id: UinputInputId { bustype: 0x03, vendor: 0x4b47, product: 0x4453, version: 1 },
        ff_effects_max: 0,
        absmax: [0; 64],
        absmin: [0; 64],
        absfuzz: [0; 64],
        absflat: [0; 64],
    };
    dev.absmax[0] = 32767;
    dev.absmax[1] = 32767;
    let name = b"KgdDesk Virtual Input";
    dev.name[..name.len()].copy_from_slice(name);
    let w = unsafe { write(fd, &dev as *const _ as *const c_void, std::mem::size_of::<UinputUserDev>()) };
    if w != std::mem::size_of::<UinputUserDev>() as isize {
        let e = std::io::Error::last_os_error().raw_os_error().unwrap_or(-1);
        set_uinput_diag(format!("uinput=write_dev_failed errno={}", e));
        unsafe { close(fd); }
        return None;
    }
    let ret = unsafe { ioctl(fd, UI_DEV_CREATE) };
    if ret != 0 {
        let e = std::io::Error::last_os_error().raw_os_error().unwrap_or(-1);
        set_uinput_diag(format!("uinput=create_failed errno={}", e));
        unsafe { close(fd); }
        return None;
    }
    std::thread::sleep(std::time::Duration::from_millis(120));
    set_uinput_diag("uinput=ok".to_string());
    log::info!("uinput virtual input device created");
    let (sw, sh) = screen_size();
    let (sw, sh) = if sw > 0 && sh > 0 { (sw, sh) } else { (32767, 32767) };
    set_uinput_diag(format!("uinput=ok screen={}x{}", sw, sh));
    Some(std::sync::Mutex::new(UinputState { fd, screen_w: sw, screen_h: sh }))
}

fn uinput() -> Option<&'static std::sync::Mutex<UinputState>> {
    UINPUT.get_or_init(init_uinput).as_ref()
}

fn ohos_code_to_linux_key(key_code: u32) -> u16 {
    let key = crate::keycodes::ohos::key_from_code(key_code);
    match crate::keycodes::linux::code_from_key(key) {
        Some(x11) if x11 >= 8 => (x11 - 8) as u16,
        _ => 0,
    }
}

fn uinput_inject_key(key_code: u32, down: bool) -> c_int {
    let Some(st) = uinput() else { return INPUT_PERMISSION_DENIED; };
    let linux_key = ohos_code_to_linux_key(key_code);
    if linux_key == 0 {
        LAST_KEY_RET.store(-2, Ordering::Relaxed);
        return -2;
    }
    let guard = match st.lock() { Ok(g) => g, Err(_) => return -3 };
    let fd = guard.fd;
    let ok = write_event_raw(fd, EV_KEY, linux_key, if down { 1 } else { 0 });
    write_syn(fd);
    let ret = if ok { INPUT_SUCCESS } else { -4 };
    LAST_KEY_RET.store(ret, Ordering::Relaxed);
    if ok {
        INJECT_WORKS.store(true, Ordering::Relaxed);
        OK_COUNT.fetch_add(1, Ordering::Relaxed);
    } else {
        ERR_COUNT.fetch_add(1, Ordering::Relaxed);
    }
    ret
}

fn uinput_button_code(button: c_int) -> u16 {
    match button {
        0 => BTN_LEFT,
        1 => BTN_MIDDLE,
        2 => BTN_RIGHT,
        3 => BTN_SIDE,
        4 => BTN_EXTRA,
        _ => BTN_LEFT,
    }
}

fn uinput_inject_mouse(action: c_int, x: i32, y: i32, button: c_int, axis_type: c_int, axis_value: f32) -> c_int {
    let Some(st) = uinput() else { return INPUT_PERMISSION_DENIED; };
    let mut guard = match st.lock() { Ok(g) => g, Err(_) => return -3 };
    let fd = guard.fd;
    let mut ok = true;
    match action {
        MOUSE_ACTION_MOVE => {
            let sx = ((x.clamp(0, guard.screen_w - 1) as i64) * 32767 / (guard.screen_w.max(2) - 1) as i64) as i32;
            let sy = ((y.clamp(0, guard.screen_h - 1) as i64) * 32767 / (guard.screen_h.max(2) - 1) as i64) as i32;
            ok &= write_event_raw(fd, EV_ABS, ABS_X, sx);
            ok &= write_event_raw(fd, EV_ABS, ABS_Y, sy);
            write_syn(fd);
        }
        MOUSE_ACTION_BUTTON_DOWN | MOUSE_ACTION_BUTTON_UP => {
            let code = uinput_button_code(button);
            let val = if action == MOUSE_ACTION_BUTTON_DOWN { 1 } else { 0 };
            ok &= write_event_raw(fd, EV_KEY, code, val);
            write_syn(fd);
        }
        MOUSE_ACTION_AXIS_BEGIN | MOUSE_ACTION_AXIS_UPDATE | MOUSE_ACTION_AXIS_END => {
            if action != MOUSE_ACTION_AXIS_END && axis_value != 0.0 {
                let v = axis_value.round() as i32;
                let v = if v == 0 { if axis_value > 0.0 { 1 } else { -1 } } else { v };
                let code = if axis_type == 1 { REL_HWHEEL } else { REL_WHEEL };
                ok &= write_event_raw(fd, EV_REL, code, -v);
                write_syn(fd);
            }
        }
        _ => {}
    }
    drop(guard);
    let ret = if ok { INPUT_SUCCESS } else { -4 };
    LAST_MOUSE_RET.store(ret, Ordering::Relaxed);
    if ok {
        INJECT_WORKS.store(true, Ordering::Relaxed);
        OK_COUNT.fetch_add(1, Ordering::Relaxed);
    } else {
        ERR_COUNT.fetch_add(1, Ordering::Relaxed);
    }
    ret
}

fn uinput_diag() -> String {
    let st = match UINPUT.get() { Some(Some(_)) => "uinput=ok", Some(None) => "uinput=unavailable", None => "uinput=not_init" };
    let extra = UINPUT_DIAG.lock().map(|g| g.clone()).unwrap_or_default();
    if extra.is_empty() { st.to_string() } else { format!("{} ({})", st, extra) }
}
// ======================= uinput end =======================

pub fn injection_diagnostics() -> String {
    let _ = uinput();
    let load_err = LOAD_ERR.lock().ok().and_then(|g| g.clone()).unwrap_or_default();
    format!(
        "input api_ok={} authorized={} last_key_ret={} last_mouse_ret={} ok={} err={} jsq={} detail={} {}",
        api().is_some(),
        is_authorized(),
        LAST_KEY_RET.load(Ordering::Relaxed),
        LAST_MOUSE_RET.load(Ordering::Relaxed),
        OK_COUNT.load(Ordering::Relaxed),
        ERR_COUNT.load(Ordering::Relaxed),
        JS_QUEUE_OK.load(Ordering::Relaxed),
        load_err,
        uinput_diag(),
    )
}

pub fn inject_key(key_code: u32, down: bool) -> c_int {
    // 全部走 JS inputEventClient 通道：OH_Input 原生接口在失败时也可能返回 0（静默丢弃），
    // 且会先触发系统授权弹窗；统一由 js 侧记录真实结果。
    queue_for_js(format!("K {} {}", key_code, if down { 1 } else { 0 }));
    LAST_KEY_RET.store(0, Ordering::Relaxed);
    OK_COUNT.fetch_add(1, Ordering::Relaxed);
    0
}

pub fn inject_mouse(
    action: c_int,
    x: i32,
    y: i32,
    button: c_int,
    axis_type: c_int,
    axis_value: f32,
) -> c_int {
    queue_for_js(format!("M {} {} {} {} {} {}", action, x, y, button, axis_type, axis_value));
    LAST_MOUSE_RET.store(0, Ordering::Relaxed);
    OK_COUNT.fetch_add(1, Ordering::Relaxed);
    0
}

/// 释放注入占用（退出会话时调用）。
static NEED_AUTH_RESET: AtomicBool = AtomicBool::new(false);

pub fn take_auth_reset() -> bool {
    NEED_AUTH_RESET.swap(false, Ordering::Relaxed)
}

/// 触发一次原生注入探测：未授权时仅会把本进程登记为「待授权」并返回 201（事件不会下发）；
/// 已授权时返回 0。用于与 JS permitInjection 配合完成授权 / 关闭系统授权窗口。
pub fn probe_native_inject() -> c_int {
    let Some(api) = api() else {
        return -1;
    };
    unsafe {
        let ev = (api.create_key_event)();
        if ev.is_null() {
            return -1;
        }
        (api.set_key_event_action)(ev, KEY_ACTION_UP);
        (api.set_key_event_key_code)(ev, 0);
        (api.set_key_event_action_time)(ev, now_us());
        let ret = (api.inject_key_event)(ev);
        let mut p = ev;
        (api.destroy_key_event)(&mut p);
        LAST_KEY_RET.store(ret, Ordering::Relaxed);
        ret
    }
}

pub fn cancel_injection() {
    AUTH_REQUEST_SENT.store(false, Ordering::Relaxed);
    NEED_AUTH_RESET.store(true, Ordering::Relaxed);
    if let Some(api) = api() {
        unsafe { (api.cancel_injection)() };
    }
}
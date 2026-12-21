//! C ABI exported for the ArkUI / NAPI host (KgdDesk KaihongOS).
#![allow(non_snake_case)]

use hbb_common::{config::Config, log};
use std::ffi::{CStr, CString};
use std::io::Write;
use std::os::raw::c_char;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

static SERVER_STARTED: AtomicBool = AtomicBool::new(false);
static LAST_ERROR: Mutex<String> = Mutex::new(String::new());
static LOG_PATH: Mutex<String> = Mutex::new(String::new());
static APP_DIR_STR: Mutex<String> = Mutex::new(String::new());
static EVENTS: Mutex<Vec<String>> = Mutex::new(Vec::new());

pub(crate) fn push_event(msg: &str) {
    if let Ok(mut g) = EVENTS.lock() {
        g.push(msg.to_string());
        if g.len() > 200 {
            let drop_n = g.len() - 200;
            g.drain(0..drop_n);
        }
    }
}

#[no_mangle]
pub extern "C" fn kgd_server_take_events() -> *mut c_char {
    let out = EVENTS.lock().map(|mut g| std::mem::take(&mut *g)).unwrap_or_default();
    to_c_string(out.join("\n"))
}

#[no_mangle]
pub extern "C" fn kgd_server_take_input_events() -> *mut c_char {
    to_c_string(rdev::take_js_input_events())
}

#[no_mangle]
pub extern "C" fn kgd_server_native_inject_probe() -> i32 {
    rdev::probe_ohos_native_inject()
}

#[no_mangle]
pub extern "C" fn kgd_server_take_auth_reset() -> i32 {
    if rdev::take_ohos_auth_reset() { 1 } else { 0 }
}

#[no_mangle]
pub extern "C" fn kgd_server_capture_diag() -> *mut c_char {
    #[cfg(target_env = "ohos")]
    { return to_c_string(scrap::capture_diag()); }
    #[allow(unreachable_code)]
    to_c_string(String::new())
}

#[no_mangle]
pub extern "C" fn kgd_server_capture_state_diag() -> *mut c_char {
    #[cfg(target_env = "ohos")]
    { return to_c_string(scrap::capture_state_diag()); }
    #[allow(unreachable_code)]
    to_c_string(String::new())
}

/// 是否有活跃采集消费者（1=有远端正在取画面）。ArkTS 侧据此启停循环截图。
#[no_mangle]
pub extern "C" fn kgd_server_capture_active() -> i32 {
    #[cfg(target_env = "ohos")]
    { return scrap::capture_active(); }
    #[allow(unreachable_code)]
    0
}

/// 由被控端 ArkTS（@ohos.screenshot.save）喂入一帧 RGBA_8888 像素，送进编码管线。
/// 返回 1=已接收，0=参数无效。避免任何 AVScreenCapture 会话（从而无弹窗/挡层）。
#[no_mangle]
pub extern "C" fn kgd_server_push_screenshot(
    ptr: *const u8,
    len: usize,
    width: i32,
    height: i32,
) -> i32 {
    #[cfg(target_env = "ohos")]
    {
        if ptr.is_null() || len == 0 || width <= 0 || height <= 0 {
            return 0;
        }
        let data = unsafe { std::slice::from_raw_parts(ptr, len) }.to_vec();
        return scrap::push_screenshot_rgba(data, width as usize, height as usize);
    }
    #[allow(unreachable_code)]
    {
        let _ = (ptr, len, width, height);
        0
    }
}

/// 是否存在「等待系统录屏授权」的采集会话（1=是）。供被控端 UI 显示可见提示条。
#[no_mangle]
pub extern "C" fn kgd_server_capture_pending() -> i32 {
    #[cfg(target_env = "ohos")]
    { return if scrap::capture_pending() { 1 } else { 0 }; }
    #[allow(unreachable_code)]
    0
}

/// 屏幕采集启动后，系统会弹「录屏授权/隐私」确认窗；在本机它被渲染成透明层且挡住桌面。
/// 实测注入的 Enter 键无法确认它（12 轮 gave_up），而用户物理点击可以（state 变 1）。
/// 因此这里改为：注入鼠标点击去盲点确认窗按钮位置（系统对话框通常居中、按钮在右下），
/// 并穿插 Enter/Space，直到采集状态离开「未知」(0)。
#[cfg(target_env = "ohos")]
fn auto_dismiss_screen_consent() {
    use rdev::{simulate, Button, EventType, Key};
    // 3008x3152 物理像素下，居中确认卡片按钮的候选位置（右下为主，兼顾中部）。
    const POINTS: [(i64, i64); 10] = [
        (1844, 1796),
        (1720, 1796),
        (1844, 1880),
        (1720, 1880),
        (1504, 1796),
        (1960, 1796),
        (1844, 1720),
        (1504, 1576),
        (1620, 1796),
        (1900, 1850),
    ];
    for (i, (x, y)) in POINTS.iter().enumerate() {
        let st = scrap::screen_capture_auth_state();
        if st != 0 {
            push_event(&format!("auto_dismiss resolved state={st} before round={i}"));
            return;
        }
        let _ = simulate(&EventType::MouseMove { x: *x as f64, y: *y as f64 });
        std::thread::sleep(std::time::Duration::from_millis(40));
        let _ = simulate(&EventType::ButtonPress(Button::Left));
        std::thread::sleep(std::time::Duration::from_millis(40));
        let _ = simulate(&EventType::ButtonRelease(Button::Left));
        push_event(&format!("auto_dismiss click round={i} at=({x},{y})"));
        std::thread::sleep(std::time::Duration::from_millis(320));
        if i % 2 == 1 {
            let _ = simulate(&EventType::KeyPress(Key::Return));
            std::thread::sleep(std::time::Duration::from_millis(40));
            let _ = simulate(&EventType::KeyRelease(Key::Return));
            let _ = simulate(&EventType::KeyPress(Key::Space));
            std::thread::sleep(std::time::Duration::from_millis(40));
            let _ = simulate(&EventType::KeyRelease(Key::Space));
            std::thread::sleep(std::time::Duration::from_millis(320));
        }
    }
    for i in 0..6 {
        let st = scrap::screen_capture_auth_state();
        if st != 0 {
            push_event(&format!("auto_dismiss resolved state={st} at tail={i}"));
            return;
        }
        let _ = simulate(&EventType::KeyPress(Key::Return));
        std::thread::sleep(std::time::Duration::from_millis(50));
        let _ = simulate(&EventType::KeyRelease(Key::Return));
        std::thread::sleep(std::time::Duration::from_millis(700));
    }
    push_event(&format!(
        "auto_dismiss gave_up state={}",
        scrap::screen_capture_auth_state()
    ));
}

static REG_STATUS: Mutex<String> = Mutex::new(String::new());

fn set_err(s: &str) {
    if let Ok(mut e) = LAST_ERROR.lock() {
        *e = s.to_string();
    }
    host_log(s);
}

fn host_log(msg: &str) {
    let line = format!("[kgd_host] {msg}\n");
    eprintln!("{}", line.trim_end());
    if let Ok(p) = LOG_PATH.lock() {
        if !p.is_empty() {
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&*p) {
                let _ = f.write_all(line.as_bytes());
                let _ = f.flush();
            }
        }
    }
}

pub(crate) fn set_registration_status(status: &str) {
    if let Ok(mut st) = REG_STATUS.lock() {
        *st = status.to_string();
    }
    host_log(&format!("registration: {status}"));
    push_event(&format!("registration: {status}"));
}

#[no_mangle]
pub extern "C" fn kgd_server_registration_status() -> *mut c_char {
    let st = REG_STATUS.lock().map(|s| s.clone()).unwrap_or_default();
    to_c_string(st)
}

/// 将 ArkUI 侧“服务器设置”里的 ID/Relay/API 服务器与 Key 同步到 hbb_common 的 Config。
/// 返回 1 表示配置发生变化并已触发重新注册，0 表示无变化，-1 表示同步失败。
#[no_mangle]
pub extern "C" fn kgd_server_apply_server_config(
    id_server: *const c_char,
    relay_server: *const c_char,
    api_server: *const c_char,
    key: *const c_char,
) -> i32 {
    let values = [
        ("custom-rendezvous-server", unsafe { cstr_to_string(id_server) }),
        ("relay-server", unsafe { cstr_to_string(relay_server) }),
        ("api-server", unsafe { cstr_to_string(api_server) }),
        ("key", unsafe { cstr_to_string(key) }),
    ];
    let mut changed = false;
    for (k, v) in values {
        let old = Config::get_option(k);
        if old != v {
            Config::set_option(k.to_string(), v);
            changed = true;
        }
    }
    if changed {
        let servers = Config::get_rendezvous_servers();
        set_err(&format!("server config changed, servers={servers:?}"));
        if crate::common::is_server_running() {
            crate::RendezvousMediator::restart();
            host_log("rendezvous restart requested");
        }
    }
    changed as i32
}

unsafe fn cstr_to_string(p: *const c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    CStr::from_ptr(p).to_string_lossy().into_owned()
}

fn to_c_string(s: String) -> *mut c_char {
    CString::new(s.replace('\0', ""))
        .unwrap_or_else(|_| CString::new("").unwrap())
        .into_raw()
}

#[no_mangle]
pub extern "C" fn kgd_server_init(app_dir: *const c_char, home_dir: *const c_char) -> i32 {
    let app_dir = unsafe { cstr_to_string(app_dir) };
    let home_dir = unsafe { cstr_to_string(home_dir) };
    let _ = home_dir;
    if !app_dir.is_empty() {
        let _ = std::fs::create_dir_all(&app_dir);
        *hbb_common::config::APP_DIR.write().unwrap() = app_dir.clone();
        *hbb_common::config::APP_HOME_DIR.write().unwrap() = app_dir.clone();
        if let Ok(mut p) = LOG_PATH.lock() {
            *p = format!("{app_dir}/kgd_host.log");
        }
        if let Ok(mut p) = APP_DIR_STR.lock() {
            *p = app_dir.clone();
        }
    }
    host_log(&format!("init app_dir={app_dir}"));
    crate::common::init_sodium();
    crate::load_custom_client();
    crate::keyboard::shortcuts::reload_from_config();
    #[cfg(target_env = "ohos")]
    scrap::set_auto_dismiss_hook(auto_dismiss_screen_consent);
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        hbb_common::init_log(false, "kgd_host");
        crate::log_export::apply_stored_logging_option();
    }
    host_log(&format!("init done id={}", Config::get_id()));
    0
}

#[no_mangle]
pub extern "C" fn kgd_server_start() -> i32 {
    if SERVER_STARTED.swap(true, Ordering::SeqCst) {
        host_log("start ignored: already started");
        return 1;
    }
    host_log("start requested");
    std::thread::spawn(|| {
        let rt = hbb_common::tokio::runtime::Runtime::new().expect("tokio runtime");
        crate::common::set_server_running(true);
        let run = || {
            rt.block_on(async {
                host_log("stage: trusted_devices");
                if let Err(e) = crate::trusted_devices::initialize() {
                    set_err(&format!("trusted_devices init: {e}"));
                }
                host_log("stage: rendezvous start_all");
                crate::RendezvousMediator::start_all().await;
                host_log("stage: rendezvous exited");
            });
        };
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)) {
            Ok(()) => set_err("rendezvous mediator exited unexpectedly"),
            Err(e) => {
                let msg = if let Some(s) = e.downcast_ref::<&str>() {
                    s.to_string()
                } else if let Some(s) = e.downcast_ref::<String>() {
                    s.clone()
                } else {
                    "unknown panic".to_string()
                };
                set_err(&format!("rendezvous panic: {msg}"));
            }
        }
    });
    // Watchdog: after 12s, report whether an ID exists and whether public servers were resolved.
    std::thread::spawn(|| {
        for i in 0..6 {
            std::thread::sleep(std::time::Duration::from_secs(2));
            let id = Config::get_id();
            let servers = Config::get_rendezvous_servers();
            host_log(&format!(
                "watchdog t={}s running={} id={} servers={:?}",
                (i + 1) * 2,
                crate::common::is_server_running(),
                id,
                servers
            ));
        }
    });
    0
}

#[no_mangle]
pub extern "C" fn kgd_server_is_running() -> i32 {
    crate::common::is_server_running() as i32
}

#[no_mangle]
pub extern "C" fn kgd_server_get_id() -> *mut c_char {
    to_c_string(crate::ipc::get_id())
}

#[no_mangle]
pub extern "C" fn kgd_server_get_temp_password() -> *mut c_char {
    to_c_string(crate::ui_interface::temporary_password())
}

#[no_mangle]
pub extern "C" fn kgd_server_get_permanent_password() -> *mut c_char {
    // 出于安全不再回显明文；返回空串，由前端只显示“已设置/未设置”。
    to_c_string(String::new())
}

#[no_mangle]
pub extern "C" fn kgd_server_has_permanent_password() -> i32 {
    crate::ui_interface::is_permanent_password_set() as i32
}

#[no_mangle]
pub extern "C" fn kgd_server_set_permanent_password(pw: *const c_char) -> i32 {
    let pw = unsafe { cstr_to_string(pw) };
    let ok = crate::ui_interface::set_permanent_password_with_result(pw);
    if ok { 0 } else { -1 }
}

#[no_mangle]
pub extern "C" fn kgd_server_refresh_temp_password() {
    crate::ui_interface::update_temporary_password();
}

#[no_mangle]
pub extern "C" fn kgd_server_input_diag() -> *mut c_char {
    #[cfg(target_env = "ohos")]
    { return to_c_string(rdev::injection_diagnostics()); }
    #[allow(unreachable_code)]
    to_c_string(String::new())
}

#[no_mangle]
pub extern "C" fn kgd_server_input_authorized() -> i32 {
    #[cfg(target_env = "ohos")]
    { return rdev::injection_authorized() as i32; }
    #[allow(unreachable_code)]
    0
}

#[no_mangle]
pub extern "C" fn kgd_server_request_input_auth() -> i32 {
    #[cfg(target_env = "ohos")]
    {
        let rc = rdev::request_injection_code();
        push_event(&format!("input_request_auth rc={rc} authorized={}", rdev::injection_authorized()));
        return rc;
    }
    #[allow(unreachable_code)]
    0
}

#[no_mangle]
pub extern "C" fn kgd_server_screen_auth_state() -> i32 {
    #[cfg(target_env = "ohos")]
    { return scrap::screen_capture_auth_state(); }
    #[allow(unreachable_code)]
    0
}

#[no_mangle]
pub extern "C" fn kgd_server_request_screen_auth() -> i32 {
    #[cfg(target_env = "ohos")]
    { return scrap::request_screen_capture_auth() as i32; }
    #[allow(unreachable_code)]
    0
}

#[no_mangle]
pub extern "C" fn kgd_server_get_last_error() -> *mut c_char {
    let mut out = LAST_ERROR.lock().map(|e| e.clone()).unwrap_or_default();
    if let Ok(p) = LOG_PATH.lock() {
        if !p.is_empty() {
            if let Ok(content) = std::fs::read_to_string(&*p) {
                let mut lines: Vec<&str> = content.lines().collect();
                if lines.len() > 25 {
                    lines = lines.split_off(lines.len() - 25);
                }
                out.push('\n');
                out.push_str(&lines.join("\n"));
            }
        }
    }
    // 附带最近一份 hbb_common 文件日志的尾部，用于看 rendezvous 注册失败原因。
    if let Ok(dir) = APP_DIR_STR.lock() {
        if !dir.is_empty() {
            let log_dir = format!("{dir}/logs");
            if let Ok(rd) = std::fs::read_dir(&log_dir) {
                let mut best: Option<(std::time::SystemTime, std::path::PathBuf)> = None;
                for e in rd.flatten() {
                    if let Ok(md) = e.metadata() {
                        if let Ok(t) = md.modified() {
                            if md.is_file() && best.as_ref().map(|(bt, _)| t > *bt).unwrap_or(true) {
                                best = Some((t, e.path()));
                            }
                        }
                    }
                }
                if let Some((_, path)) = best {
                    if let Ok(content) = std::fs::read_to_string(&path) {
                        let mut lines: Vec<&str> = content.lines().collect();
                        if lines.len() > 30 {
                            lines = lines.split_off(lines.len() - 30);
                        }
                        out.push_str("\n--- hbb log ---\n");
                        out.push_str(&lines.join("\n"));
                    }
                }
            }
        }
    }
    to_c_string(out)
}

#[no_mangle]
pub extern "C" fn kgd_server_free_string(p: *mut c_char) {
    if !p.is_null() {
        unsafe { drop(CString::from_raw(p)); }
    }
}

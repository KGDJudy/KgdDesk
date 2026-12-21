//! OpenHarmony（KaihongOS）平台层。
//!
//! 与桌面 Linux 的区别：没有 X11/Wayland、没有 XDO/libxdo、没有 GTK/DBus/托盘，
//! 屏幕和输入都由系统多媒体/多模输入框架管理。这里补齐 `platform/mod.rs`
//! 需要的接口，能用系统 API 的用系统 API，其余退化为安全的空实现。
//!
//! 光标：鸿蒙的鼠标是系统级指针，应用无法读写「全局光标位置」，所以
//! `get_cursor_pos` 返回 `None`，`set_cursor_pos` 返回 false —— 上层会因此
//! 走「不显示远端光标」的分支（与 macOS 无辅助功能权限时一致）。

use base::message_proto::CursorData;
use hbb_common::{log, ResultType};
use std::sync::atomic::{AtomicBool, Ordering};

use std::ffi::{c_char, c_int, c_void};
use std::sync::OnceLock;

// 运行时 dlopen 读取主屏尺寸：库缺失时返回 None，不影响 librustdesk.so 加载
// （KaihongOS 5.0 / API 12 上不保证有该 NDK 库）。
struct DisplayApi {
    width: unsafe extern "C" fn(*mut i32) -> i32,
    height: unsafe extern "C" fn(*mut i32) -> i32,
}

static DISPLAY_API: OnceLock<Option<DisplayApi>> = OnceLock::new();

extern "C" {
    fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

/// 主屏物理分辨率。
pub fn primary_display_size() -> Option<(i32, i32)> {
    let api = DISPLAY_API
        .get_or_init(|| unsafe {
            let handle = dlopen(
                b"libnative_display_manager.so\0".as_ptr() as *const c_char,
                1,
            );
            if handle.is_null() {
                return None;
            }
            let w = dlsym(
                handle,
                b"OH_NativeDisplayManager_GetDefaultDisplayWidth\0".as_ptr() as *const c_char,
            );
            let h = dlsym(
                handle,
                b"OH_NativeDisplayManager_GetDefaultDisplayHeight\0".as_ptr() as *const c_char,
            );
            if w.is_null() || h.is_null() {
                return None;
            }
            Some(DisplayApi {
                width: std::mem::transmute(w),
                height: std::mem::transmute(h),
            })
        })
        .as_ref()?;
    let mut w: i32 = 0;
    let mut h: i32 = 0;
    unsafe {
        if (api.width)(&mut w) != 0 || (api.height)(&mut h) != 0 {
            return None;
        }
    }
    if w > 0 && h > 0 {
        Some((w, h))
    } else {
        None
    }
}

/// 分辨率沿用 protobuf 的 `Resolution`，与 video_service / connection 期望的类型一致。
pub use base::message_proto::Resolution;

/// 鸿蒙不允许第三方改分辨率（系统设置里才有），能力查询照实返回。
pub fn current_resolution(_name: &str) -> ResultType<Resolution> {
    let (width, height) = primary_display_size().unwrap_or((0, 0));
    Ok(Resolution {
        width,
        height,
        ..Default::default()
    })
}

pub fn change_resolution_directly(_name: &str, _width: usize, _height: usize) -> ResultType<()> {
    hbb_common::bail!("OHOS 不支持第三方应用修改分辨率");
}

// ---- 光标 ----

pub fn get_cursor_pos() -> Option<(i32, i32)> {
    None
}

pub fn set_cursor_pos(_x: i32, _y: i32) -> bool {
    false
}

pub fn clip_cursor(_rect: Option<(i32, i32, i32, i32)>) -> bool {
    false
}

pub fn get_focused_display(displays: Vec<base::message_proto::DisplayInfo>) -> Option<usize> {
    // 只有一块屏时直接返回 0，多屏交给上层按坐标判断。
    if displays.len() == 1 {
        Some(0)
    } else {
        None
    }
}

pub fn get_cursor() -> ResultType<Option<u64>> {
    Ok(None)
}

pub fn get_cursor_data(_hcursor: u64) -> ResultType<CursorData> {
    hbb_common::bail!("OHOS 无系统光标读取能力")
}

// ---- 会话/服务 ----

/// 鸿蒙是单进程应用模型（HAP 里没有独立的常驻服务进程），这里只做一次性初始化。
pub fn start_os_service() {
    log::info!("OHOS: start_os_service（单进程模型，无需拉起服务）");
}

pub fn get_active_username() -> String {
    std::env::var("USER").unwrap_or_else(|_| "ohos".into())
}

pub fn is_prelogin() -> bool {
    false
}

/// 鸿蒙没有「用户会话切换」概念。
pub fn is_xfce() -> bool {
    false
}

// ---- WakeLock ----
//
// 鸿蒙的保持亮屏/唤醒由 `@ohos.runningLock`（ArkTS 侧）负责，Rust 侧只保留状态位，
// 由 Flutter 插件按需申请/释放。接口形状对齐 Linux 的 `WakeLock::new(display, cpu, sleep)`。

pub struct WakeLock {
    pub display: bool,
    pub cpu: bool,
    pub sleep: bool,
}

impl WakeLock {
    pub fn new(display: bool, cpu: bool, sleep: bool) -> Self {
        static LOGGED: AtomicBool = AtomicBool::new(false);
        if !LOGGED.swap(true, Ordering::Relaxed) {
            log::info!("OHOS WakeLock: display={display} cpu={cpu} sleep={sleep}（由 ArkTS 侧持有）");
        }
        Self {
            display,
            cpu,
            sleep,
        }
    }

    /// 预留：ArkTS 侧轮询该标志决定是否持有 runningLock。
    pub fn is_display_on(&self) -> bool {
        self.display
    }
}

impl Drop for WakeLock {
    fn drop(&mut self) {
        log::info!("OHOS WakeLock 释放");
    }
}

// ---- 服务/权限：鸿蒙是单 HAP，没有 systemd/服务进程概念 ----

pub fn is_root() -> bool {
    false
}

pub fn is_installed() -> bool {
    true
}

pub fn install_service() -> bool {
    true
}

pub fn uninstall_service(_show_new_window: bool, _: bool) -> bool {
    true
}

pub fn block_input(_v: bool) -> (bool, String) {
    (false, "OHOS 不支持屏蔽本机输入".into())
}

pub fn lock_screen() {
    // 鸿蒙锁屏需要系统权限（ohos.permission.LOCK_SCREEN），第三方应用不可用。
    log::info!("OHOS: 不支持远程锁屏");
}

pub fn quit_gui() {
    std::process::exit(0);
}

pub fn get_double_click_time() -> u32 {
    // 鸿蒙默认双击间隔 300ms；上层只用于本地双击判定。
    300
}

pub fn get_active_user_home() -> Option<std::path::PathBuf> {
    home_dir()
}

pub fn home_dir() -> Option<std::path::PathBuf> {
    std::env::var_os("HOME").map(std::path::PathBuf::from)
}

/// 鸿蒙不支持改分辨率，返回当前分辨率作为唯一选项。
pub fn resolutions(_name: &str) -> Vec<Resolution> {
    let (width, height) = primary_display_size().unwrap_or((0, 0));
    if width > 0 && height > 0 {
        vec![Resolution {
            width,
            height,
            ..Default::default()
        }]
    } else {
        vec![]
    }
}

/// 鸿蒙没有多用户会话切换，`run_as_user` 只能在当前进程环境里起子进程。
pub fn run_as_user<I, K, V>(
    arg: Vec<&str>,
    _user: Option<(String, String)>,
    envs: I,
) -> ResultType<Option<std::process::Child>>
where
    I: IntoIterator<Item = (K, V)>,
    K: AsRef<std::ffi::OsStr>,
    V: AsRef<std::ffi::OsStr>,
{
    let mut cmd = std::process::Command::new(std::env::current_exe()?);
    cmd.args(arg);
    for (k, v) in envs {
        cmd.env(k, v);
    }
    Ok(Some(cmd.spawn()?))
}

/// 输入缓存：鸿蒙的注入是无状态的，这里为空实现（与 Windows/Linux 一致）。
pub fn reset_input_cache() {}

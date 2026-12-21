//! OpenHarmony / KaihongOS 屏幕采集后端（被控端）。
//!
//! 没有 X11/Wayland/DXGI，采集走系统 AVScreenCapture 的 NDK C API：
//! `OH_AVScreenCapture_Create / Init / SetDataCallback / StartScreenCapture`，
//! 原始流模式（`OH_ORIGINAL_STREAM` + `OH_CAPTURE_HOME_SCREEN`），
//! 视频回调 `OnBufferAvailable` 里拿到的是 RGBA_8888 像素（`w * h * 4` 字节）。
//!
//! 回调线程只做 memcpy 到「单槽最新帧」，`Capturer::frame(timeout)` 在 Condvar 上等新帧；
//! 超时返回 `WouldBlock`，与 `video_service` 的采集循环约定一致（会继续取下一帧）。
//! 采集到的 RGBA 帧交给 scrap 现有的软件编码管线（VP8/VP9/AV1），复用上游全部逻辑。
//!
//! 注意：`OH_AVScreenCapture_*` / `OH_AVBuffer_*` 自 API 10/11/12 起就有，KaihongOS 5.0+
//! 系统均带 `libnative_avscreen_capture.so` / `libnative_media_core.so`，可以直接链接。

use crate::{Frame, Pixfmt, TraitPixelBuffer};
use hbb_common::log;
use std::ffi::{c_char, c_int, c_void};
use std::io;
use std::mem::transmute;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, AtomicUsize, Ordering};

static CAPTURE_DIAG: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
fn set_capture_diag(s: String) {
    if let Ok(mut g) = CAPTURE_DIAG.lock() { *g = s; }
}
pub fn capture_diag() -> String {
    CAPTURE_DIAG.lock().map(|g| g.clone()).unwrap_or_default()
}

// 屏幕采集状态（STARTED/CANCELED/STOPPED...）累计到此处，供 host-screen 诊断行取出。
static CAPTURE_STATE_DIAG: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
fn append_capture_state(s: String) {
    if let Ok(mut g) = CAPTURE_STATE_DIAG.lock() {
        g.push_str(&s);
        g.push('\n');
        if g.len() > 8192 {
            let keep = g.len().saturating_sub(4096);
            *g = g[keep..].to_string();
        }
    }
}
pub fn capture_state_diag() -> String {
    CAPTURE_STATE_DIAG
        .lock()
        .map(|mut g| std::mem::take(&mut *g))
        .unwrap_or_default()
}

/// 采集启动后延迟「自动确认」系统录屏授权/隐私弹窗的回调（由主 crate 注入 Enter 键）。
static AUTO_DISMISS_HOOK: OnceLock<fn()> = OnceLock::new();
pub fn set_auto_dismiss_hook(f: fn()) {
    let _ = AUTO_DISMISS_HOOK.set(f);
}

use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

const RTLD_LAZY: c_int = 1;

// ------------------------- 主屏分辨率（dlopen libnative_display_manager.so） -------------------------

struct DisplayApi {
    width: unsafe extern "C" fn(*mut i32) -> i32,
    height: unsafe extern "C" fn(*mut i32) -> i32,
    ratio: unsafe extern "C" fn(*mut f32) -> i32,
}

static DISPLAY_API: OnceLock<Option<DisplayApi>> = OnceLock::new();

fn display_api() -> Option<&'static DisplayApi> {
    DISPLAY_API
        .get_or_init(|| unsafe {
            let handle = dlopen(
                b"libnative_display_manager.so\0".as_ptr() as *const c_char,
                RTLD_LAZY,
            );
            if handle.is_null() {
                return None;
            }
            macro_rules! sym {
                ($name:literal) => {{
                    let p = dlsym(handle, concat!($name, "\0").as_ptr() as *const c_char);
                    if p.is_null() {
                        return None;
                    }
                    transmute(p)
                }};
            }
            Some(DisplayApi {
                width: sym!("OH_NativeDisplayManager_GetDefaultDisplayWidth"),
                height: sym!("OH_NativeDisplayManager_GetDefaultDisplayHeight"),
                ratio: sym!("OH_NativeDisplayManager_GetDefaultDisplayVirtualPixelRatio"),
            })
        })
        .as_ref()
}

fn display_pixel_ratio() -> f32 {
    let Some(api) = display_api() else {
        return 1.0;
    };
    let mut r: f32 = 1.0;
    unsafe {
        if (api.ratio)(&mut r) != 0 || r <= 0.0 {
            return 1.0;
        }
    }
    r
}

/// 物理像素分辨率（宽, 高）。取不到时回退 1920x1080，保证采集还能尝试启动。
fn real_display_size() -> (usize, usize) {
    if let Some(api) = display_api() {
        let mut w: i32 = 0;
        let mut h: i32 = 0;
        unsafe {
            if (api.width)(&mut w) == 0 && (api.height)(&mut h) == 0 && w > 0 && h > 0 {
                return (w as usize, h as usize);
            }
        }
    }
    log::warn!("OHOS: 读取主屏分辨率失败，回退 1920x1080");
    (1920, 1080)
}

// ------------------------- PixelBuffer / Display -------------------------

/// 与其它后端保持同样形状的像素缓冲，供 `convert.rs` 统一处理。
pub struct PixelBuffer<'a> {
    data: &'a [u8],
    pixfmt: Pixfmt,
    width: usize,
    height: usize,
    stride: Vec<usize>,
}

impl<'a> PixelBuffer<'a> {
    pub fn new(data: &'a [u8], pixfmt: Pixfmt, width: usize, height: usize) -> Self {
        let stride0 = if height == 0 {
            0
        } else {
            data.len() / height
        };
        Self {
            data,
            pixfmt,
            width,
            height,
            stride: vec![stride0],
        }
    }
}

impl<'a> TraitPixelBuffer for PixelBuffer<'a> {
    fn data(&self) -> &[u8] {
        self.data
    }

    fn width(&self) -> usize {
        self.width
    }

    fn height(&self) -> usize {
        self.height
    }

    fn stride(&self) -> Vec<usize> {
        self.stride.clone()
    }

    fn pixfmt(&self) -> Pixfmt {
        self.pixfmt
    }
}

/// 一块屏幕。AVScreenCapture 主屏采集，单屏。
pub struct Display {
    width: usize,
    height: usize,
    name: String,
}

impl Display {
    pub fn primary() -> io::Result<Display> {
        let (width, height) = real_display_size();
        log::info!(
            "OHOS: primary display {}x{} (pixel ratio {})",
            width,
            height,
            display_pixel_ratio()
        );
        Ok(Display {
            width,
            height,
            name: "ohos-primary".to_owned(),
        })
    }

    pub fn all() -> io::Result<Vec<Display>> {
        Ok(vec![Self::primary()?])
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    pub fn origin(&self) -> (i32, i32) {
        (0, 0)
    }

    pub fn is_online(&self) -> bool {
        true
    }

    pub fn is_primary(&self) -> bool {
        true
    }

    pub fn name(&self) -> String {
        self.name.clone()
    }

    pub fn refresh(&mut self) {
        let (w, h) = real_display_size();
        if w != self.width || h != self.height {
            log::info!(
                "OHOS: display refreshed {}x{} -> {}x{}",
                self.width,
                self.height,
                w,
                h
            );
            self.width = w;
            self.height = h;
        }
    }
}

// ------------------------- AVScreenCapture FFI -------------------------
// 结构体布局严格对应 OpenHarmony NDK
// multimedia/player_framework/native_avscreen_capture_base.h。

#[repr(C)]
#[derive(Clone, Copy)]
struct OhAudioCaptureInfo {
    audio_sample_rate: i32,
    audio_channels: i32,
    audio_source: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct OhAudioEncInfo {
    audio_bitrate: i32,
    audio_codecformat: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct OhAudioInfo {
    mic_cap_info: OhAudioCaptureInfo,
    inner_cap_info: OhAudioCaptureInfo,
    audio_enc_info: OhAudioEncInfo,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct OhVideoCaptureInfo {
    display_id: u64,
    mission_ids: *mut i32,
    mission_ids_len: i32,
    video_frame_width: i32,
    video_frame_height: i32,
    video_source: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct OhVideoEncInfo {
    video_codec: i32,
    video_bitrate: i32,
    video_frame_rate: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct OhVideoInfo {
    video_cap_info: OhVideoCaptureInfo,
    video_enc_info: OhVideoEncInfo,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct OhRecorderInfo {
    url: *mut c_char,
    url_len: u32,
    file_format: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct OhAvScreenCaptureConfig {
    capture_mode: i32, // OH_CaptureMode
    data_type: i32,    // OH_DataType
    audio_info: OhAudioInfo,
    video_info: OhVideoInfo,
    recorder_info: OhRecorderInfo,
}

impl Default for OhAvScreenCaptureConfig {
    fn default() -> Self {
        Self {
            capture_mode: 0,
            data_type: 0,
            audio_info: OhAudioInfo {
                mic_cap_info: OhAudioCaptureInfo {
                    audio_sample_rate: 0,
                    audio_channels: 0,
                    audio_source: 0,
                },
                inner_cap_info: OhAudioCaptureInfo {
                    audio_sample_rate: 0,
                    audio_channels: 0,
                    audio_source: 0,
                },
                audio_enc_info: OhAudioEncInfo {
                    audio_bitrate: 0,
                    audio_codecformat: 0,
                },
            },
            video_info: OhVideoInfo {
                video_cap_info: OhVideoCaptureInfo {
                    display_id: 0,
                    mission_ids: std::ptr::null_mut(),
                    mission_ids_len: 0,
                    video_frame_width: 0,
                    video_frame_height: 0,
                    video_source: 0,
                },
                video_enc_info: OhVideoEncInfo {
                    video_codec: 0,
                    video_bitrate: 0,
                    video_frame_rate: 0,
                },
            },
            recorder_info: OhRecorderInfo {
                url: std::ptr::null_mut(),
                url_len: 0,
                file_format: 0,
            },
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
struct OhAvCodecBufferAttr {
    pts: i64,
    size: i32,
    offset: i32,
    flags: u32,
}

type OnStateChange = unsafe extern "C" fn(*mut c_void, i32, *mut c_void);
type OnError = unsafe extern "C" fn(*mut c_void, i32, *mut c_void);
type OnBufferAvailable =
    unsafe extern "C" fn(*mut c_void, *mut c_void, i32, i64, *mut c_void);

// 运行时 dlopen，避免设备缺少/改名这些 NDK 库时整个 librustdesk.so 加载失败闪退。
struct AvApi {
    create: unsafe extern "C" fn() -> *mut c_void,
    init: unsafe extern "C" fn(*mut c_void, OhAvScreenCaptureConfig) -> i32,
    start: unsafe extern "C" fn(*mut c_void) -> i32,
    stop: unsafe extern "C" fn(*mut c_void) -> i32,
    release: unsafe extern "C" fn(*mut c_void) -> i32,
    set_state: unsafe extern "C" fn(*mut c_void, Option<OnStateChange>, *mut c_void) -> i32,
    set_error: unsafe extern "C" fn(*mut c_void, Option<OnError>, *mut c_void) -> i32,
    set_data: unsafe extern "C" fn(*mut c_void, Option<OnBufferAvailable>, *mut c_void) -> i32,
    set_mic: unsafe extern "C" fn(*mut c_void, bool) -> i32,
    create_strategy: Option<unsafe extern "C" fn() -> *mut c_void>,
    release_strategy: Option<unsafe extern "C" fn(*mut c_void) -> i32>,
    set_capture_strategy: Option<unsafe extern "C" fn(*mut c_void, *mut c_void) -> i32>,
    strategy_picker_popup: Option<unsafe extern "C" fn(*mut c_void, bool) -> i32>,
    buf_attr: unsafe extern "C" fn(*mut c_void, *mut OhAvCodecBufferAttr) -> i32,
    buf_addr: unsafe extern "C" fn(*mut c_void) -> *mut u8,
    buf_capacity: unsafe extern "C" fn(*mut c_void) -> i32,
    buf_destroy: unsafe extern "C" fn(*mut c_void) -> i32,
}

static AV_API: OnceLock<Option<AvApi>> = OnceLock::new();

extern "C" {
    fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

fn av_api() -> Option<&'static AvApi> {
    AV_API
        .get_or_init(|| unsafe {
            let hc = dlopen(
                b"libnative_avscreen_capture.so\0".as_ptr() as *const c_char,
                RTLD_LAZY,
            );
            let hm = dlopen(
                b"libnative_media_core.so\0".as_ptr() as *const c_char,
                RTLD_LAZY,
            );
            if hc.is_null() || hm.is_null() {
                log::warn!(
                    "OHOS: AVScreenCapture NDK 不可用 (avscreen_capture={}, media_core={})",
                    !hc.is_null(),
                    !hm.is_null()
                );
                return None;
            }
            macro_rules! sym {
                ($h:expr, $name:literal) => {{
                    let p = dlsym($h, concat!($name, "\0").as_ptr() as *const c_char);
                    if p.is_null() {
                        log::warn!("OHOS: 缺少 NDK 符号 {}", $name);
                        return None;
                    }
                    transmute(p)
                }};
            }
            macro_rules! sym_opt {
                ($h:expr, $name:literal) => {{
                    let p = dlsym($h, concat!($name, "\0").as_ptr() as *const c_char);
                    if p.is_null() { None } else { Some(transmute(p)) }
                }};
            }
            Some(AvApi {
                create: sym!(hc, "OH_AVScreenCapture_Create"),
                init: sym!(hc, "OH_AVScreenCapture_Init"),
                start: sym!(hc, "OH_AVScreenCapture_StartScreenCapture"),
                stop: sym!(hc, "OH_AVScreenCapture_StopScreenCapture"),
                release: sym!(hc, "OH_AVScreenCapture_Release"),
                set_state: sym!(hc, "OH_AVScreenCapture_SetStateCallback"),
                set_error: sym!(hc, "OH_AVScreenCapture_SetErrorCallback"),
                set_data: sym!(hc, "OH_AVScreenCapture_SetDataCallback"),
                set_mic: sym!(hc, "OH_AVScreenCapture_SetMicrophoneEnabled"),
                create_strategy: sym_opt!(hc, "OH_AVScreenCapture_CreateCaptureStrategy"),
                release_strategy: sym_opt!(hc, "OH_AVScreenCapture_ReleaseCaptureStrategy"),
                set_capture_strategy: sym_opt!(hc, "OH_AVScreenCapture_SetCaptureStrategy"),
                strategy_picker_popup: sym_opt!(hc, "OH_AVScreenCapture_StrategyForPickerPopUp"),
                buf_attr: sym!(hm, "OH_AVBuffer_GetBufferAttr"),
                buf_addr: sym!(hm, "OH_AVBuffer_GetAddr"),
                buf_capacity: sym!(hm, "OH_AVBuffer_GetCapacity"),
                buf_destroy: sym!(hm, "OH_AVBuffer_Destroy"),
            })
        })
        .as_ref()
}

// 常量（native_avscreen_capture_base.h）
const OH_CAPTURE_HOME_SCREEN: i32 = 0;
const OH_ORIGINAL_STREAM: i32 = 0;
const OH_VIDEO_SOURCE_SURFACE_RGBA: i32 = 2;
const OH_SCREEN_CAPTURE_BUFFERTYPE_VIDEO: i32 = 0;

// 状态码
const OH_SCREEN_CAPTURE_STATE_STARTED: i32 = 0;
const OH_SCREEN_CAPTURE_STATE_CANCELED: i32 = 1;
const OH_SCREEN_CAPTURE_STATE_STOPPED_BY_USER: i32 = 2;
const OH_SCREEN_CAPTURE_STATE_INTERRUPTED_BY_OTHER: i32 = 3;
const OH_SCREEN_CAPTURE_STATE_STOPPED_BY_USER_SWITCHES: i32 = 10;

struct LatestFrame {
    data: Vec<u8>,
    width: usize,
    height: usize,
    timestamp: i64,
}

struct CaptureState {
    /// 单槽最新帧。回调线程只保留最新一帧，旧的直接被覆盖（被控端宁可丢帧也不积压）。
    latest: Mutex<Option<LatestFrame>>,
    cond: Condvar,
    running: AtomicBool,
    /// 是否收到过 STARTED 回调（=系统录屏授权已完成）。
    /// 实测：在 pending（未 STARTED）状态 stop 会话会让系统确认层变成无主孤儿，
    /// 透明挡层常驻到重启。因此未 STARTED 的会话一律 keepalive，绝不 stop。
    ever_started: AtomicBool,
    /// 最近一次错误码（0 表示无错误）。系统取消/被其它应用抢占/用户停止时记录在这里。
    last_error: AtomicI32,
    frames: std::sync::atomic::AtomicU64,
    width: usize,
    height: usize,
}

impl CaptureState {
    fn new(width: usize, height: usize) -> Self {
        Self {
            latest: Mutex::new(None),
            cond: Condvar::new(),
            running: AtomicBool::new(false),
            ever_started: AtomicBool::new(false),
            last_error: AtomicI32::new(0),
            frames: std::sync::atomic::AtomicU64::new(0),
            width,
            height,
        }
    }
}

/// 最近一次屏幕采集授权结果：0=未知/未检测，1=已授权，2=用户拒绝，3=已停止。
pub static SCREEN_CAPTURE_AUTH_STATE: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
static SCREEN_AUTH_REQUESTING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn screen_capture_auth_state() -> i32 {
    SCREEN_CAPTURE_AUTH_STATE.load(Ordering::SeqCst)
}

/// 触发系统屏幕采集授权弹窗：短暂启动一次 AVScreenCapture 后释放。
pub fn request_screen_capture_auth() -> bool {
    if SCREEN_AUTH_REQUESTING.swap(true, Ordering::SeqCst) {
        return true;
    }
    std::thread::spawn(|| {
        SCREEN_CAPTURE_AUTH_STATE.store(0, Ordering::SeqCst);
        let res = Display::primary().and_then(Capturer::new);
        match res {
            Ok(c) => {
                std::thread::sleep(std::time::Duration::from_millis(1500));
                drop(c);
            }
            Err(e) => {
                log::warn!("OHOS request screen capture auth failed: {e}");
            }
        }
        SCREEN_AUTH_REQUESTING.store(false, Ordering::SeqCst);
    });
    true
}

unsafe extern "C" fn on_state_change(_capture: *mut c_void, state: i32, user_data: *mut c_void) {
    let Some(state_data) = (user_data as *const CaptureState).as_ref() else {
        return;
    };
    log::debug!("OHOS AVScreenCapture state => {}", state);
    append_capture_state(format!("state={}", state));
    set_capture_diag(format!("av state={}", state));
    match state {
        OH_SCREEN_CAPTURE_STATE_STARTED => {
            log::info!("OHOS AVScreenCapture started");
            SCREEN_CAPTURE_AUTH_STATE.store(1, Ordering::SeqCst);
            state_data.ever_started.store(true, Ordering::SeqCst);
            state_data.cond.notify_all();
        }
        OH_SCREEN_CAPTURE_STATE_CANCELED => {
            log::warn!("OHOS AVScreenCapture canceled by user");
            SCREEN_CAPTURE_AUTH_STATE.store(2, Ordering::SeqCst);
            state_data.last_error.store(1001, Ordering::SeqCst);
            state_data.running.store(false, Ordering::SeqCst);
            state_data.cond.notify_all();
        }
        OH_SCREEN_CAPTURE_STATE_STOPPED_BY_USER
        | OH_SCREEN_CAPTURE_STATE_INTERRUPTED_BY_OTHER
        | OH_SCREEN_CAPTURE_STATE_STOPPED_BY_USER_SWITCHES => {
            log::warn!("OHOS AVScreenCapture stopped by user/interrupted (state={})", state);
            SCREEN_CAPTURE_AUTH_STATE.store(3, Ordering::SeqCst);
            state_data.last_error.store(1002, Ordering::SeqCst);
            state_data.running.store(false, Ordering::SeqCst);
            state_data.cond.notify_all();
        }
        _ => {}
    }
}

unsafe extern "C" fn on_error(_capture: *mut c_void, error_code: i32, user_data: *mut c_void) {
    log::error!("OHOS AVScreenCapture error: {}", error_code);
    set_capture_diag(format!("av error={}", error_code));
    if let Some(state_data) = (user_data as *const CaptureState).as_ref() {
        if state_data.last_error.load(Ordering::SeqCst) == 0 {
            state_data.last_error.store(error_code, Ordering::SeqCst);
        }
        state_data.running.store(false, Ordering::SeqCst);
        state_data.cond.notify_all();
    }
}

unsafe extern "C" fn on_buffer_available(
    _capture: *mut c_void,
    buffer: *mut c_void,
    buffer_type: i32,
    timestamp: i64,
    user_data: *mut c_void,
) {
    // 先释放非视频 buffer（目前只开了画面，正常不会进来）。
    if buffer.is_null() {
        return;
    }
    let Some(state_data) = (user_data as *const CaptureState).as_ref() else {
        destroy_buffer(buffer);
        return;
    };
    if buffer_type != OH_SCREEN_CAPTURE_BUFFERTYPE_VIDEO {
        destroy_buffer(buffer);
        return;
    }

    let mut attr = OhAvCodecBufferAttr {
        pts: 0,
        size: 0,
        offset: 0,
        flags: 0,
    };
    let Some(api) = av_api() else {
        return;
    };
    if (api.buf_attr)(buffer, &mut attr) != 0 || attr.size <= 0 {
        destroy_buffer(buffer);
        return;
    }
    let addr = (api.buf_addr)(buffer);
    if addr.is_null() {
        destroy_buffer(buffer);
        return;
    }

    let width = state_data.width;
    let height = state_data.height;
    let expect_rgba = width * height * 4;
    let size = attr.size as usize;
    // 官方 FAQ：OH_ORIGINAL_STREAM 回调给的是 RGBA_8888（w*h*4）。个别设备可能带额外 padding，
    // 这里取 min(size, expect_rgba)，并在尺寸对不上时按 size/4/width 反推有效行数只做日志提示。
    let copy_len = size.min(expect_rgba);
    if size != expect_rgba && state_data.frames.load(Ordering::Relaxed) < 3 {
        log::warn!(
            "OHOS AVScreenCapture buffer size {} != {}x{}x4 ({}), copy {} bytes",
            size,
            width,
            height,
            expect_rgba,
            copy_len
        );
    }
    if copy_len >= width * height {
        let mut guard = match state_data.latest.lock() {
            Ok(g) => g,
            Err(_) => {
                destroy_buffer(buffer);
                return;
            }
        };
        match guard.as_mut() {
            Some(frame) if frame.data.len() == copy_len => {
                std::ptr::copy_nonoverlapping(addr, frame.data.as_mut_ptr(), copy_len);
                frame.timestamp = timestamp;
            }
            _ => {
                let mut data = vec![0u8; copy_len];
                std::ptr::copy_nonoverlapping(addr, data.as_mut_ptr(), copy_len);
                *guard = Some(LatestFrame {
                    data,
                    width,
                    height,
                    timestamp,
                });
            }
        }
        let n = state_data.frames.fetch_add(1, Ordering::Relaxed) + 1;
        if n == 1 {
            set_capture_diag(format!("av frame #1 {}x{} {} bytes", width, height, copy_len));
        }
        if n == 1 || n % 300 == 0 {
            log::info!(
                "OHOS AVScreenCapture frame #{} {}x{} {} bytes ts={}",
                n,
                width,
                height,
                copy_len,
                timestamp
            );
        }
        drop(guard);
        state_data.cond.notify_all();
    }
    destroy_buffer(buffer);
}

fn destroy_buffer(buffer: *mut c_void) {
    if let Some(api) = av_api() {
        unsafe {
            let _ = (api.buf_destroy)(buffer);
        }
    }
}

// ------------------------- Screenshot-fed Capturer -------------------------
//
// KaihongOS 实测：AVScreenCapture 每次启动都会弹「隐私告警」确认层，而该层在本机渲染成
// 不可见的透明全屏挡层、拒绝注入输入，会话卡在 pending 还会常驻到重启。
// 本机已授 CAPTURE_SCREEN（系统应用签名），@ohos.screenshot.save（系统接口）可无弹窗整屏截图。
// 因此改由 ArkTS 侧循环截图 -> NAPI -> 这里喂给编码管线，不再创建任何 AVScreenCapture 会话。

struct ShotFrame {
    data: Vec<u8>,
    width: usize,
    height: usize,
    seq: u64,
}

struct ShotSlot {
    frame: Mutex<Option<ShotFrame>>,
    cond: Condvar,
    pushed: AtomicU64,
}

static SHOT_SLOT: OnceLock<ShotSlot> = OnceLock::new();
static CAPTURE_ID: AtomicUsize = AtomicUsize::new(0);
static ACTIVE_CAPTURERS: AtomicUsize = AtomicUsize::new(0);

fn shot_slot() -> &'static ShotSlot {
    SHOT_SLOT.get_or_init(|| ShotSlot {
        frame: Mutex::new(None),
        cond: Condvar::new(),
        pushed: AtomicU64::new(0),
    })
}

/// 由 ArkTS 侧（screenshot.save 完成后）调用：喂入一帧 RGBA_8888 像素。
/// 返回 1=已接收，0=尺寸不符/被忽略。
pub fn push_screenshot_rgba(data: Vec<u8>, width: usize, height: usize) -> i32 {
    if width < 2 || height < 2 || data.len() < width * height * 4 {
        return 0;
    }
    let slot = shot_slot();
    if let Ok(mut g) = slot.frame.lock() {
        let seq = slot.pushed.fetch_add(1, Ordering::SeqCst) + 1;
        *g = Some(ShotFrame { data, width, height, seq });
        slot.cond.notify_all();
        1
    } else {
        0
    }
}

pub fn screenshot_pushed_count() -> u64 {
    shot_slot().pushed.load(Ordering::SeqCst)
}

fn resize_rgba(src: &[u8], sw: usize, sh: usize, dw: usize, dh: usize) -> Vec<u8> {
    let mut out = vec![0u8; dw * dh * 4];
    if sw == 0 || sh == 0 || src.len() < sw * sh * 4 {
        return out;
    }
    for y in 0..dh {
        let sy = (y * sh / dh).min(sh - 1);
        for x in 0..dw {
            let sx = (x * sw / dw).min(sw - 1);
            let s = (sy * sw + sx) * 4;
            let d = (y * dw + x) * 4;
            out[d..d + 4].copy_from_slice(&src[s..s + 4]);
        }
    }
    out
}

pub struct Capturer {
    width: usize,
    height: usize,
    capture: *mut c_void,
    state: Arc<CaptureState>,
    frame_buf: Vec<u8>,
}

unsafe impl Send for Capturer {}

impl Capturer {
    /// AVScreenCapture 主屏采集（原始终数据 RGBA）：
    /// - 关闭系统 Picker（OH_AVScreenCapture_StrategyForPickerPopUp(strategy, false)）避免
    ///   在 KaihongOS 上出现不可见的透明选择挡层；
    /// - 隐私确认弹窗由模块声明 + profile ACL 放行的 ohos.permission.EXEMPT_CAPTURE_SCREEN_AUTHORIZE
    ///   豁免（系统签名 system_core 持有）。
    pub fn new(display: Display) -> io::Result<Capturer> {
        let width = display.width() & !1;
        let height = display.height() & !1;
        if width < 2 || height < 2 {
            return Err(io::Error::new(
                io::ErrorKind::Other,
                format!("OHOS 无效显示尺寸 {}x{}", width, height),
            ));
        }
        let Some(api) = av_api() else {
            set_capture_diag("av unavailable: libnative_avscreen_capture.so".to_string());
            return Err(io::Error::new(
                io::ErrorKind::Other,
                "OHOS AVScreenCapture NDK 不可用",
            ));
        };
        unsafe {
            let cap = (api.create)();
            if cap.is_null() {
                set_capture_diag("av create failed".to_string());
                return Err(io::Error::new(
                    io::ErrorKind::Other,
                    "OH_AVScreenCapture_Create 返回空",
                ));
            }
            let state = Arc::new(CaptureState::new(width, height));
            let cfg = OhAvScreenCaptureConfig {
                capture_mode: OH_CAPTURE_HOME_SCREEN,
                data_type: OH_ORIGINAL_STREAM,
                audio_info: OhAudioInfo {
                    mic_cap_info: OhAudioCaptureInfo {
                        audio_sample_rate: 0,
                        audio_channels: 0,
                        audio_source: 0,
                    },
                    inner_cap_info: OhAudioCaptureInfo {
                        audio_sample_rate: 0,
                        audio_channels: 0,
                        audio_source: 0,
                    },
                    audio_enc_info: OhAudioEncInfo {
                        audio_bitrate: 0,
                        audio_codecformat: 0,
                    },
                },
                video_info: OhVideoInfo {
                    video_cap_info: OhVideoCaptureInfo {
                        display_id: 0,
                        mission_ids: std::ptr::null_mut(),
                        mission_ids_len: 0,
                        video_frame_width: width as i32,
                        video_frame_height: height as i32,
                        video_source: OH_VIDEO_SOURCE_SURFACE_RGBA,
                    },
                    video_enc_info: OhVideoEncInfo {
                        video_codec: 2, // OH_H264（原始流模式下仅作占位）
                        video_bitrate: 8_000_000,
                        video_frame_rate: 30,
                    },
                },
                recorder_info: OhRecorderInfo {
                    url: std::ptr::null_mut(),
                    url_len: 0,
                    file_format: 0,
                },
            };
            let user_data = Arc::as_ptr(&state) as *mut c_void;
            (api.set_state)(cap, Some(on_state_change), user_data);
            (api.set_error)(cap, Some(on_error), user_data);
            (api.set_data)(cap, Some(on_buffer_available), user_data);
            let _ = (api.set_mic)(cap, false);
            if let (Some(create_s), Some(set_s), Some(picker), Some(rel_s)) = (
                api.create_strategy,
                api.set_capture_strategy,
                api.strategy_picker_popup,
                api.release_strategy,
            ) {
                let strat = create_s();
                if !strat.is_null() {
                    let _ = picker(strat, false);
                    let _ = set_s(cap, strat);
                    let _ = rel_s(strat);
                }
            }
            let mut rc = (api.init)(cap, cfg);
            if rc != 0 {
                (api.release)(cap);
                set_capture_diag(format!("av init fail rc={}", rc));
                return Err(io::Error::new(
                    io::ErrorKind::Other,
                    format!("OH_AVScreenCapture_Init rc={}", rc),
                ));
            }
            state.running.store(true, Ordering::SeqCst);
            rc = (api.start)(cap);
            if rc != 0 {
                state.running.store(false, Ordering::SeqCst);
                (api.stop)(cap);
                (api.release)(cap);
                set_capture_diag(format!("av start fail rc={}", rc));
                return Err(io::Error::new(
                    io::ErrorKind::Other,
                    format!("OH_AVScreenCapture_StartScreenCapture rc={}", rc),
                ));
            }
            let id = CAPTURE_ID.fetch_add(1, Ordering::SeqCst) + 1;
            set_capture_diag(format!("av mode id={} {}x{}", id, width, height));
            log::info!("OHOS: AVScreenCapture started {}x{}", width, height);
            Ok(Capturer {
                width,
                height,
                capture: cap,
                state,
                frame_buf: Vec::new(),
            })
        }
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }
}

pub fn force_stop_capture() {}

pub fn capture_pending() -> bool {
    false
}

impl Drop for Capturer {
    fn drop(&mut self) {
        self.state.running.store(false, Ordering::SeqCst);
        self.state.cond.notify_all();
        let started = self.state.ever_started.load(Ordering::SeqCst);
        if let Some(api) = av_api() {
            unsafe {
                if started {
                    let _ = (api.stop)(self.capture);
                    let _ = (api.release)(self.capture);
                    set_capture_diag("av stopped".to_string());
                } else {
                    // 未 STARTED（卡在系统隐私确认层）时不 stop，避免确认层变成无主孤儿常驻；
                    // 回调仍可能迟到，故意泄漏一份 Arc 保证 user_data 有效。
                    log::warn!("OHOS AVScreenCapture drop before STARTED, keep session alive");
                    let _ = Arc::into_raw(self.state.clone());
                    set_capture_diag("av dropped-before-started".to_string());
                }
            }
        }
    }
}

/// 当前是否有活跃的采集消费者（=有远端在看画面）。截图喂帧路径已停用，恒为 0。
pub fn capture_active() -> i32 {
    ACTIVE_CAPTURERS.load(Ordering::SeqCst) as i32
}

impl crate::TraitCapturer for Capturer {
    fn frame<'a>(&'a mut self, timeout: Duration) -> io::Result<Frame<'a>> {
        let deadline = Instant::now() + timeout;
        let mut guard = self
            .state
            .latest
            .lock()
            .map_err(|_| io::Error::new(io::ErrorKind::Other, "av frame slot poisoned"))?;
        loop {
            if let Some(f) = guard.take() {
                drop(guard);
                self.frame_buf = f.data;
                let mut buf = PixelBuffer::new(
                    &self.frame_buf,
                    Pixfmt::RGBA,
                    self.width,
                    self.height,
                );
                buf.stride = vec![self.width * 4];
                return Ok(Frame::PixelBuffer(buf));
            }
            if !self.state.running.load(Ordering::SeqCst) {
                let e = self.state.last_error.load(Ordering::SeqCst);
                return Err(io::Error::new(
                    io::ErrorKind::Other,
                    format!("OHOS 采集已停止/失败 err={}", e),
                ));
            }
            let now = Instant::now();
            if now >= deadline {
                return Err(io::Error::new(
                    io::ErrorKind::WouldBlock,
                    "no new OHOS AVScreenCapture frame yet",
                ));
            }
            let (g, _) = self
                .state
                .cond
                .wait_timeout(guard, deadline - now)
                .map_err(|_| io::Error::new(io::ErrorKind::Other, "av cond poisoned"))?;
            guard = g;
        }
    }
}

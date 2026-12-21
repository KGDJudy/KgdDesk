//! OpenHarmony / KaihongOS 剪贴板后端（`OH_Pasteboard` + UDMF NDK）。
//!
//! RustDesk 上游用 arboard，但 arboard 没有 OHOS 后端。这里直接用系统 NDK：
//! `OH_Pasteboard_GetData` → `OH_UdmfData_GetPrimaryPlainText` 读取纯文本；
//! `OH_UdsPlainText` + `OH_UdmfRecord` + `OH_UdmfData` → `OH_Pasteboard_SetData` 写入纯文本。
//! 变更通知靠轮询 `OH_Pasteboard_GetChangeCount`（API 18+，KaihongOS 6.1 / API 23 可用），
//! 并记录最近一次由远端写入的文本，避免把刚写进去的内容又当成本机变更回传。

use arboard::{ClipboardData, ClipboardFormat};
use hbb_common::{bail, log, ResultType};
use std::ffi::{c_char, c_int, c_uint, c_void, CStr, CString};
use std::sync::Mutex;
use std::time::{Duration, Instant};

// 运行时 dlopen：KaihongOS 6.1 上这些 NDK 库正常存在；万一设备裁剪/改名，
// 也只让剪贴板功能不可用，而不是让整个 librustdesk.so 加载失败闪退。
struct Api {
    pb_create: unsafe extern "C" fn() -> *mut c_void,
    pb_destroy: unsafe extern "C" fn(*mut c_void),
    pb_has_data: unsafe extern "C" fn(*mut c_void) -> bool,
    pb_get_data: unsafe extern "C" fn(*mut c_void, *mut c_int) -> *mut c_void,
    pb_set_data: unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_int,
    pb_change_count: unsafe extern "C" fn(*mut c_void) -> u32,

    udmf_data_create: unsafe extern "C" fn() -> *mut c_void,
    udmf_data_destroy: unsafe extern "C" fn(*mut c_void),
    udmf_data_add_record: unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_int,
    udmf_data_get_primary_plain_text: unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_int,

    udmf_record_create: unsafe extern "C" fn() -> *mut c_void,
    udmf_record_destroy: unsafe extern "C" fn(*mut c_void),
    udmf_record_add_plain_text: unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_int,

    plain_create: unsafe extern "C" fn() -> *mut c_void,
    plain_destroy: unsafe extern "C" fn(*mut c_void),
    plain_get_content: unsafe extern "C" fn(*mut c_void) -> *const c_char,
    plain_set_content: unsafe extern "C" fn(*mut c_void, *const c_char) -> c_int,
}

static API: std::sync::OnceLock<Option<Api>> = std::sync::OnceLock::new();

fn api() -> ResultType<&'static Api> {
    API.get_or_init(|| unsafe {
        let load = |name: &[u8]| -> *mut c_void {
            dlopen(name.as_ptr() as *const c_char, 1)
        };
        let hp = load(b"libpasteboard.so\0");
        let hu = load(b"libudmf.so\0");
        if hp.is_null() || hu.is_null() {
            log::warn!(
                "OHOS clipboard 不可用: libpasteboard.so={} libudmf.so={}",
                !hp.is_null(),
                !hu.is_null()
            );
            return None;
        }
        macro_rules! sym {
            ($h:expr, $name:literal) => {{
                let p = dlsym($h, concat!($name, "\0").as_ptr() as *const c_char);
                if p.is_null() {
                    log::warn!("OHOS clipboard 缺少符号 {}", $name);
                    return None;
                }
                std::mem::transmute(p)
            }};
        }
        Some(Api {
            pb_create: sym!(hp, "OH_Pasteboard_Create"),
            pb_destroy: sym!(hp, "OH_Pasteboard_Destroy"),
            pb_has_data: sym!(hp, "OH_Pasteboard_HasData"),
            pb_get_data: sym!(hp, "OH_Pasteboard_GetData"),
            pb_set_data: sym!(hp, "OH_Pasteboard_SetData"),
            pb_change_count: sym!(hp, "OH_Pasteboard_GetChangeCount"),
            udmf_data_create: sym!(hu, "OH_UdmfData_Create"),
            udmf_data_destroy: sym!(hu, "OH_UdmfData_Destroy"),
            udmf_data_add_record: sym!(hu, "OH_UdmfData_AddRecord"),
            udmf_data_get_primary_plain_text: sym!(hu, "OH_UdmfData_GetPrimaryPlainText"),
            udmf_record_create: sym!(hu, "OH_UdmfRecord_Create"),
            udmf_record_destroy: sym!(hu, "OH_UdmfRecord_Destroy"),
            udmf_record_add_plain_text: sym!(hu, "OH_UdmfRecord_AddPlainText"),
            plain_create: sym!(hu, "OH_UdsPlainText_Create"),
            plain_destroy: sym!(hu, "OH_UdsPlainText_Destroy"),
            plain_get_content: sym!(hu, "OH_UdsPlainText_GetContent"),
            plain_set_content: sym!(hu, "OH_UdsPlainText_SetContent"),
        })
    })
    .as_ref()
    .ok_or_else(|| hbb_common::anyhow::anyhow!("OHOS clipboard NDK 不可用"))
}

extern "C" {
    fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

/// 最近一次由远端写入本机剪贴板的文本和时间（过滤自己写入引发的变更事件）。
static LAST_SET: Mutex<Option<(String, Instant)>> = Mutex::new(None);

struct Pasteboard(*mut c_void);

impl Pasteboard {
    fn new() -> ResultType<Self> {
        let api = api()?;
        let p = unsafe { (api.pb_create)() };
        if p.is_null() {
            bail!("OH_Pasteboard_Create 返回空");
        }
        Ok(Pasteboard(p))
    }
    fn raw(&self) -> *mut c_void {
        self.0
    }
}

impl Drop for Pasteboard {
    fn drop(&mut self) {
        if let Ok(api) = api() {
            unsafe { (api.pb_destroy)(self.0) };
        }
    }
}

/// 读取系统剪贴板纯文本；无数据/非文本返回 `Ok(None)`。
pub fn get_text() -> ResultType<Option<String>> {
    let api = api()?;
    let pb = Pasteboard::new()?;
    unsafe {
        if !(api.pb_has_data)(pb.raw()) {
            return Ok(None);
        }
        let mut status: c_int = 0;
        let data = (api.pb_get_data)(pb.raw(), &mut status);
        if data.is_null() {
            return Ok(None);
        }
        let plain = (api.plain_create)();
        if plain.is_null() {
            (api.udmf_data_destroy)(data);
            bail!("OH_UdsPlainText_Create 失败");
        }
        let ret = (api.udmf_data_get_primary_plain_text)(data, plain);
        let text = if ret == 0 {
            let p = (api.plain_get_content)(plain);
            if p.is_null() {
                None
            } else {
                Some(CStr::from_ptr(p).to_string_lossy().into_owned())
            }
        } else {
            None
        };
        (api.plain_destroy)(plain);
        (api.udmf_data_destroy)(data);
        Ok(text)
    }
}

/// 写入系统剪贴板纯文本。
pub fn set_text(text: &str) -> ResultType<()> {
    let api = api()?;
    let pb = Pasteboard::new()?;
    let c_text = CString::new(text.replace('\0', " "))?;
    unsafe {
        let plain = (api.plain_create)();
        if plain.is_null() {
            bail!("OH_UdsPlainText_Create 失败");
        }
        if (api.plain_set_content)(plain, c_text.as_ptr()) != 0 {
            (api.plain_destroy)(plain);
            bail!("OH_UdsPlainText_SetContent 失败");
        }
        let record = (api.udmf_record_create)();
        if record.is_null() {
            (api.plain_destroy)(plain);
            bail!("OH_UdmfRecord_Create 失败");
        }
        if (api.udmf_record_add_plain_text)(record, plain) != 0 {
            (api.udmf_record_destroy)(record);
            (api.plain_destroy)(plain);
            bail!("OH_UdmfRecord_AddPlainText 失败");
        }
        (api.plain_destroy)(plain);
        let data = (api.udmf_data_create)();
        if data.is_null() {
            (api.udmf_record_destroy)(record);
            bail!("OH_UdmfData_Create 失败");
        }
        if (api.udmf_data_add_record)(data, record) != 0 {
            (api.udmf_data_destroy)(data);
            (api.udmf_record_destroy)(record);
            bail!("OH_UdmfData_AddRecord 失败");
        }
        (api.udmf_record_destroy)(record);
        let ret = (api.pb_set_data)(pb.raw(), data);
        (api.udmf_data_destroy)(data);
        if ret != 0 {
            bail!("OH_Pasteboard_SetData 失败: {}", ret);
        }
    }
    if let Ok(mut guard) = LAST_SET.lock() {
        *guard = Some((text.to_owned(), Instant::now()));
    }
    Ok(())
}

/// 当前剪贴板变更计数。
pub fn change_count() -> u32 {
    match (api(), Pasteboard::new()) {
        (Ok(api), Ok(pb)) => unsafe { (api.pb_change_count)(pb.raw()) },
        _ => 0,
    }
}

/// 轮询时判断本次变更是不是我们自己刚写进去的（3 秒内且文本一致）。
pub fn is_own_recent_change(current_text: Option<&str>) -> bool {
    let Ok(guard) = LAST_SET.lock() else {
        return false;
    };
    match (guard.as_ref(), current_text) {
        (Some((last, at)), Some(cur)) => {
            cur == last && at.elapsed() < Duration::from_secs(3)
        }
        _ => false,
    }
}

/// 包一层 `OhClipboard`，给 `ClipboardContext` 用（保持与 arboard 相同的返回类型）。
pub struct OhClipboard;

impl OhClipboard {
    pub fn new() -> ResultType<Self> {
        let _ = Pasteboard::new()?;
        Ok(OhClipboard)
    }

    pub fn get_formats(&mut self, formats: &[ClipboardFormat]) -> ResultType<Vec<ClipboardData>> {
        let want_text = formats
            .iter()
            .any(|f| matches!(f, ClipboardFormat::Text));
        if !want_text {
            return Ok(vec![]);
        }
        match get_text() {
            Ok(Some(text)) if !text.is_empty() => Ok(vec![ClipboardData::Text(text)]),
            Ok(_) => Ok(vec![]),
            Err(e) => Err(e),
        }
    }

    pub fn set_formats(&mut self, data: &[ClipboardData]) -> ResultType<()> {
        for d in data {
            if let ClipboardData::Text(text) = d {
                return set_text(text);
            }
        }
        log::debug!("OHOS clipboard: 非文本内容暂不支持写入，已忽略");
        Ok(())
    }
}
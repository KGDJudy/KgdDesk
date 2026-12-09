//! 输出显示器与显示器配置（设置-显示 → 基地虚拟显示器）。
//!
//! 参考 Foundation Sunshine 的「输出显示器 / 显示器配置」布局：
//!
//! * 输出显示器：自动 / 基地虚拟显示器 / 各物理显示器；
//! * 显示器配置：不变 / 激活此显示器 / 设为主显示器 / 仅使用此显示器。
//!
//! 偏好写在 `%ProgramData%\KgdDesk\display_output.json`：服务端（SYSTEM）与
//! 设置界面（普通用户）都要读，不能用各自的用户配置目录。

#[cfg(windows)]
pub use imp::*;

#[cfg(not(windows))]
pub use stub::*;

/// 输出显示器与显示器配置的偏好，服务端与设置页共用。
#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub struct Prefs {
    pub output: String,
    pub layout: String,
    /// 虚拟显示器的固定模式：`auto` 跟随控制端请求，或 `1920x1080@90`。
    #[serde(default = "default_virtual_mode")]
    pub virtual_mode: String,
    /// 上一次控制端要过的模式（`1848x1264@90`）。手机登录时还不知道它的分辨率，
    /// 先按这个尺寸建屏，登录响应里的显示器列表就能立刻带上虚拟屏；随后控制端
    /// 上报真实分辨率时最多再切一次模式。`virtual_mode` 是用户锁定的选择，不受影响。
    #[serde(default)]
    pub last_mode: String,
}

pub fn default_virtual_mode() -> String {
    "auto".to_owned()
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            output: "auto".to_owned(),
            // 手机/平板游戏远控默认只留虚拟屏，和 Sunshine 的默认一致。
            layout: "only".to_owned(),
            virtual_mode: default_virtual_mode(),
            last_mode: String::new(),
        }
    }
}

/// 解析 `1920x1080@90` / `1920x1080` / `auto`。
/// 返回 `None` 表示「跟随控制端」，否则是固定模式。
pub fn parse_virtual_mode(spec: &str) -> Option<(u32, u32, u32)> {
    let spec = spec.trim().to_lowercase();
    if spec.is_empty() || spec == "auto" || spec.starts_with("auto") {
        return None;
    }
    let (size, hz) = match spec.split_once('@') {
        Some((size, hz)) => (size, hz.parse::<u32>().ok()?),
        None => (spec.as_str(), 60),
    };
    let (w, h) = match size.split_once('x') {
        Some((w, h)) => (w.trim().parse::<u32>().ok()?, h.trim().parse::<u32>().ok()?),
        None => return None,
    };
    // 虚拟屏驱动（ZakoVDD）的模式表上限是 4096，超出会被驱动丢掉。
    if w < 320 || h < 240 || w > 4096 || h > 4096 {
        return None;
    }
    Some((w & !1, h & !1, hz.clamp(30, 240)))
}

/// 规范成 `WxH@Hz` 或 `auto`，写偏好前调用。
pub fn normalize_virtual_mode(spec: &str) -> String {
    match parse_virtual_mode(spec) {
        Some((w, h, hz)) => format!("{w}x{h}@{hz}"),
        None => "auto".to_owned(),
    }
}

/// 把控制端想要的帧率映射到虚拟屏支持的刷新率档位。
pub fn refresh_for_fps(fps: u32) -> u32 {
    [60u32, 90, 120, 144, 165, 240]
        .into_iter()
        .find(|hz| *hz >= fps.max(60))
        .unwrap_or(240)
}

#[cfg(windows)]
mod imp {
    use hbb_common::{lazy_static::lazy_static, log};
    use serde::{Deserialize, Serialize};
    use std::{
        path::PathBuf,
        sync::{
            atomic::{AtomicU32, Ordering},
            Mutex,
        },
        time::{Duration, SystemTime, UNIX_EPOCH},
    };
    use winapi::{
        shared::minwindef::{DWORD, FALSE},
        um::{
            wingdi::{
                DEVMODEW, DISPLAY_DEVICEW, DISPLAY_DEVICE_ACTIVE, DISPLAY_DEVICE_MIRRORING_DRIVER,
                DM_BITSPERPEL, DM_DISPLAYFREQUENCY, DM_PELSHEIGHT, DM_PELSWIDTH, DM_POSITION,
            },
            winuser::{
                ChangeDisplaySettingsExW, EnumDisplayDevicesW, EnumDisplaySettingsW, CDS_NORESET,
                CDS_SET_PRIMARY, CDS_UPDATEREGISTRY, DISP_CHANGE_SUCCESSFUL,
                ENUM_CURRENT_SETTINGS, ENUM_REGISTRY_SETTINGS,
            },
        },
    };

    // `SetDisplayConfig` 不在 winapi 0.3 的导出里，自己声明。
    #[link(name = "user32")]
    extern "system" {
        fn SetDisplayConfig(
            num_path: u32,
            paths: *const std::ffi::c_void,
            num_mode: u32,
            modes: *const std::ffi::c_void,
            flags: u32,
        ) -> i32;
    }

    pub const OUTPUT_AUTO: &str = "auto";
    pub const OUTPUT_VIRTUAL: &str = "virtual";
    pub const LAYOUT_NONE: &str = "none";
    pub const LAYOUT_ACTIVATE: &str = "activate";
    pub const LAYOUT_PRIMARY: &str = "primary";
    pub const LAYOUT_ONLY: &str = "only";

    const ZAKO_ADAPTER: &str = "zako display adapter";

    use super::Prefs;

    #[derive(Serialize, Clone)]
    pub struct Disp {
        pub name: String,
        pub label: String,
        pub width: u32,
        pub height: u32,
        pub primary: bool,
        pub virtual_display: bool,
        /// 注册表里的模式（`ENUM_REGISTRY_SETTINGS`），诊断用：和当前模式不一致
        /// 说明上一次的拓扑没有真正生效。
        pub reg_mode: String,
    }

    /// 应用「仅使用此显示器」时被处理的显示器，会话结束后原样放回来。
    /// `off` 为 true 表示真的被关闭，false 表示系统不让关、只是被挪到旁边。
    #[derive(Serialize, Deserialize, Clone, Default)]
    struct SavedDisplay {
        name: String,
        x: i32,
        y: i32,
        width: i32,
        #[serde(default)]
        off: bool,
        /// 关闭前的完整模式：关闭后注册表模式会失效，必须靠它唤醒。
        #[serde(default)]
        w: u32,
        #[serde(default)]
        h: u32,
        #[serde(default)]
        hz: u32,
    }

    #[derive(Serialize, Deserialize, Clone, Default)]
    struct State {
        /// 「仅使用此显示器」关掉的显示器，断开时按原位置放回。
        disabled: Vec<SavedDisplay>,
        previous_primary: String,
    }

    lazy_static! {
        /// (读取时间, 偏好缓存)。设置页写文件，服务端读文件，缓存只为省 I/O。
        static ref PREFS: Mutex<(i64, Prefs)> = Mutex::new((0, Prefs::default()));
    }

    fn now_ts() -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0)
    }

    fn pref_dir() -> PathBuf {
        let base = std::env::var("ProgramData")
            .ok()
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"));
        base.join("KgdDesk")
    }

    fn pref_path() -> PathBuf {
        pref_dir().join("display_output.json")
    }

    fn state_path() -> PathBuf {
        pref_dir().join("display_output_state.json")
    }

    pub fn prefs() -> Prefs {
        if let Ok(cache) = PREFS.lock() {
            if cache.0 != 0 && now_ts() - cache.0 < 3 {
                return cache.1.clone();
            }
        }
        let loaded = std::fs::read_to_string(pref_path())
            .ok()
            .and_then(|text| serde_json::from_str::<Prefs>(&text).ok())
            .map(|mut p| {
                p.output = normalize_output(&p.output);
                p.layout = normalize_layout(&p.layout);
                p.virtual_mode = super::normalize_virtual_mode(&p.virtual_mode);
                p
            })
            .unwrap_or_default();
        if let Ok(mut cache) = PREFS.lock() {
            *cache = (now_ts(), loaded.clone());
        }
        loaded
    }

    fn save_prefs(prefs: &Prefs) -> Result<(), String> {
        std::fs::create_dir_all(pref_dir()).map_err(|err| err.to_string())?;
        let text = serde_json::to_string(prefs).map_err(|err| err.to_string())?;
        std::fs::write(pref_path(), text).map_err(|err| err.to_string())?;
        if let Ok(mut cache) = PREFS.lock() {
            *cache = (now_ts(), prefs.clone());
        }
        Ok(())
    }

    /// 登录时用什么模式建虚拟屏（此时还不知道控制端分辨率）。
    /// 设置页锁了固定模式就用它，否则沿用上一次控制端要过的尺寸，兜底 1080p60。
    pub fn startup_mode(pref: &Prefs) -> (u32, u32, u32) {
        if let Some(mode) = super::parse_virtual_mode(&pref.virtual_mode) {
            return mode;
        }
        if let Some(mode) = super::parse_virtual_mode(&pref.last_mode) {
            return mode;
        }
        (1920, 1080, 60)
    }

    /// 记住控制端这次要的模式，下次手机登录可以一次建到位。
    /// 用户锁定了固定模式时不覆盖，免得下次登录又跳回控制端的尺寸。
    pub fn remember_mode(width: u32, height: u32, hz: u32) {
        let mode = format!("{width}x{height}@{hz}");
        let mut prefs = prefs();
        if !prefs.last_mode.is_empty() && prefs.last_mode == mode {
            return;
        }
        prefs.last_mode = mode;
        if let Err(err) = save_prefs(&prefs) {
            log::warn!("DisplayOutput: failed to remember virtual mode: {err}");
        }
    }

    fn load_state() -> State {
        std::fs::read_to_string(state_path())
            .ok()
            .and_then(|text| serde_json::from_str::<State>(&text).ok())
            .unwrap_or_default()
    }

    fn save_state(state: &State) {
        let _ = std::fs::create_dir_all(pref_dir());
        if let Ok(text) = serde_json::to_string(state) {
            let _ = std::fs::write(state_path(), text);
        }
    }

    fn clear_state() {
        let _ = std::fs::remove_file(state_path());
    }

    pub fn normalize_output(value: &str) -> String {
        let value = value.trim();
        if value.is_empty() || value.eq_ignore_ascii_case(OUTPUT_AUTO) {
            return OUTPUT_AUTO.to_owned();
        }
        if value.eq_ignore_ascii_case(OUTPUT_VIRTUAL) || value.eq_ignore_ascii_case("base") {
            return OUTPUT_VIRTUAL.to_owned();
        }
        value.to_owned()
    }

    pub fn normalize_layout(value: &str) -> String {
        match value.trim().to_lowercase().as_str() {
            LAYOUT_NONE | "unchanged" | "" => LAYOUT_NONE.to_owned(),
            LAYOUT_ACTIVATE | "enable" => LAYOUT_ACTIVATE.to_owned(),
            LAYOUT_PRIMARY | "main" => LAYOUT_PRIMARY.to_owned(),
            LAYOUT_ONLY | "exclusive" => LAYOUT_ONLY.to_owned(),
            _ => LAYOUT_ONLY.to_owned(),
        }
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(Some(0)).collect()
    }

    fn utf16_str(buf: &[u16]) -> String {
        String::from_utf16_lossy(buf)
            .trim_end_matches(char::from(0))
            .trim()
            .to_owned()
    }

    fn same_display(a: &str, b: &str) -> bool {
        let norm = |s: &str| {
            s.trim()
                .trim_end_matches(char::from(0))
                .trim_start_matches(r"\\.\")
                .to_lowercase()
        };
        !a.is_empty() && !b.is_empty() && norm(a) == norm(b)
    }

    fn dm_default() -> DEVMODEW {
        let mut dm: DEVMODEW = unsafe { std::mem::zeroed() };
        dm.dmSize = std::mem::size_of::<DEVMODEW>() as _;
        dm
    }

    fn mode_of(name: &str, registry: bool) -> Option<DEVMODEW> {
        let mut dm = dm_default();
        let flag = if registry {
            ENUM_REGISTRY_SETTINGS
        } else {
            ENUM_CURRENT_SETTINGS
        };
        if unsafe { EnumDisplaySettingsW(wide(name).as_ptr(), flag, &mut dm) } == FALSE {
            None
        } else {
            Some(dm)
        }
    }

    fn position_of(dm: &DEVMODEW) -> (i32, i32) {
        unsafe {
            let pos = dm.u1.s2().dmPosition;
            (pos.x, pos.y)
        }
    }

    /// 枚举当前活动的显示设备（镜像驱动不算）。
    pub fn displays() -> Vec<Disp> {
        let mut out = Vec::new();
        let mut index = 0;
        loop {
            let mut dd: DISPLAY_DEVICEW = unsafe { std::mem::zeroed() };
            dd.cb = std::mem::size_of::<DISPLAY_DEVICEW>() as DWORD;
            if unsafe { EnumDisplayDevicesW(std::ptr::null(), index, &mut dd, 0) } == FALSE {
                break;
            }
            index += 1;
            if dd.StateFlags & DISPLAY_DEVICE_ACTIVE == 0
                || dd.StateFlags & DISPLAY_DEVICE_MIRRORING_DRIVER != 0
            {
                continue;
            }
            let name = utf16_str(&dd.DeviceName);
            if name.is_empty() {
                continue;
            }
            let adapter = utf16_str(&dd.DeviceString);
            let mut mon: DISPLAY_DEVICEW = unsafe { std::mem::zeroed() };
            mon.cb = std::mem::size_of::<DISPLAY_DEVICEW>() as DWORD;
            let monitor = if unsafe { EnumDisplayDevicesW(wide(&name).as_ptr(), 0, &mut mon, 0) }
                != FALSE
            {
                utf16_str(&mon.DeviceString)
            } else {
                String::new()
            };
            let label = if monitor.is_empty() {
                adapter.clone()
            } else {
                monitor
            };
            let Some(dm) = mode_of(&name, false) else {
                continue;
            };
            let (x, y) = position_of(&dm);
            let reg_mode = mode_of(&name, true)
                .map(|reg| {
                    let (rx, ry) = position_of(&reg);
                    format!(
                        "{}x{}@{rx},{ry}",
                        reg.dmPelsWidth, reg.dmPelsHeight
                    )
                })
                .unwrap_or_else(|| "n/a".to_owned());
            out.push(Disp {
                name: name.clone(),
                label,
                width: dm.dmPelsWidth,
                height: dm.dmPelsHeight,
                primary: x == 0 && y == 0,
                virtual_display: adapter.to_lowercase().contains(ZAKO_ADAPTER),
                reg_mode,
            });
        }
        out
    }

    pub fn virtual_display() -> Option<Disp> {
        displays().into_iter().find(|d| d.virtual_display)
    }

    /// 提交整张显示拓扑。`CDS_NORESET` 的局部修改必须靠它生效。
    /// 注意：这里按文档传 `flags = 0`；带上 `CDS_UPDATEREGISTRY` 会让系统
    /// 把 `DEVMODE = NULL` 当成一次模式请求，之后的调用会全部返回 -1。
    fn apply_graph() -> Result<(), String> {
        let rc = unsafe {
            ChangeDisplaySettingsExW(
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                0,
                std::ptr::null_mut(),
            )
        };
        if rc == DISP_CHANGE_SUCCESSFUL {
            Ok(())
        } else {
            Err(format!(
                "应用显示配置失败 rc={rc}: {}",
                std::io::Error::last_os_error()
            ))
        }
    }

    /// 给某块显示器精确指定分辨率与刷新率。
    ///
    /// `platform::change_resolution` 只写宽高，Windows 会挑该尺寸下的第一个模式
    /// （通常是 60Hz），所以 90/120Hz 永远生效不了。虚拟屏驱动把各档刷新率都
    /// 列进了模式表，只有把 `dmDisplayFrequency` 一起写进去才会被选中。
    ///
    /// 返回真正生效的 (宽, 高, 刷新率)。
    pub fn set_display_mode(name: &str, width: u32, height: u32, hz: u32) -> Result<(u32, u32, u32), String> {
        let mut last_err = String::new();
        // 先按要求的刷新率来，系统不接受时退回 60Hz，至少保证画面尺寸正确。
        for candidate in [hz, 60] {
            let mut dm = dm_default();
            dm.dmPelsWidth = width;
            dm.dmPelsHeight = height;
            dm.dmBitsPerPel = 32;
            dm.dmDisplayFrequency = candidate;
            dm.dmFields =
                DM_PELSWIDTH | DM_PELSHEIGHT | DM_BITSPERPEL | DM_DISPLAYFREQUENCY;
            let rc = unsafe {
                ChangeDisplaySettingsExW(
                    wide(name).as_ptr(),
                    &mut dm,
                    std::ptr::null_mut(),
                    CDS_UPDATEREGISTRY,
                    std::ptr::null_mut(),
                )
            };
            if rc != DISP_CHANGE_SUCCESSFUL {
                last_err = format!("设置 {name} 为 {width}x{height}@{candidate} 失败 rc={rc}");
                continue;
            }
            if let Err(err) = apply_graph() {
                log::warn!("DisplayOutput: {err}");
            }
            settle();
            let actual = mode_of(name, false).map(|dm| {
                (dm.dmPelsWidth, dm.dmPelsHeight, dm.dmDisplayFrequency)
            });
            match actual {
                Some((w, h, actual_hz)) if w == width && h == height && actual_hz == candidate => {
                    return Ok((w, h, actual_hz));
                }
                Some((w, h, actual_hz)) => {
                    // 尺寸对了但刷新率没吃进去：换 60Hz 重试，避免死循环。
                    last_err = format!(
                        "{name} 期望 {width}x{height}@{candidate}，实际 {w}x{h}@{actual_hz}"
                    );
                    if actual_hz != candidate {
                        continue;
                    }
                }
                None => {
                    last_err = format!("{name} 设置模式后读不到当前模式");
                }
            }
        }
        Err(last_err)
    }

    /// 当前虚拟屏真正在用的模式（宽, 高, 刷新率）。
    pub fn effective_mode() -> Option<(u32, u32, u32)> {
        let name = virtual_display()?.name;
        mode_of(&name, false).map(|dm| {
            (
                dm.dmPelsWidth,
                dm.dmPelsHeight,
                dm.dmDisplayFrequency.max(60),
            )
        })
    }

    /// 当前虚拟屏是不是主屏（`仅使用 / 设为主屏` 是否真的生效）。
    pub fn is_virtual_primary() -> bool {
        virtual_display().map(|d| d.primary).unwrap_or(false)
    }

    /// 设置页改「虚拟显示器分辨率」：先落盘，虚拟屏已在时立刻应用。
    pub fn set_virtual_mode(spec: &str) -> Result<String, String> {
        let spec = super::normalize_virtual_mode(spec);
        let mut prefs = prefs();
        prefs.virtual_mode = spec.clone();
        save_prefs(&prefs)?;
        let Some((w, h, hz)) = super::parse_virtual_mode(&spec) else {
            return Ok("已保存：虚拟显示器分辨率跟随控制端".to_owned());
        };
        if virtual_display().is_none() {
            return Ok(format!(
                "已保存 {w}x{h}@{hz}，将在创建虚拟显示器时生效"
            ));
        }
        // 先让驱动把这一档加进模式表，再让 Windows 真正切过去。
        crate::zako_vdd::update_modes(w, h, hz)?;
        let name = virtual_display()
            .map(|d| d.name)
            .ok_or_else(|| "虚拟显示器不可用".to_owned())?;
        let (aw, ah, ahz) = set_display_mode(&name, w, h, hz)?;
        if (aw, ah, ahz) == (w, h, hz) {
            Ok(format!("虚拟显示器已切换到 {aw}x{ah}@{ahz}"))
        } else {
            Ok(format!("虚拟显示器实际生效 {aw}x{ah}@{ahz}（请求 {w}x{h}@{hz}）"))
        }
    }

    /// 本次会话里虚拟屏已经跑过的最高刷新率。
    ///
    /// 控制端（手机游戏模式尤其明显）会按自己的解码队列把 `custom_fps` 动态往下调，
    /// 日志里能看到 90 -> 80 -> 85 -> 90 这样反复。如果这里跟着往下调，虚拟屏就真的
    /// 降到 80/60Hz：桌面每秒只产生那么多新画面，编码器再快也只能重复帧，控制端从此
    /// 回不到 90fps；更糟的是每次改模式都会让 DXGI 丢访问、整条视频服务重启。
    /// 所以会话内只允许往上走，不降。
    static PEAK_REFRESH_HZ: AtomicU32 = AtomicU32::new(0);

    /// 新的一次会话（虚拟屏刚建出来）时清零，让这一轮从控制端要的刷新率重新开始。
    pub fn reset_peak_refresh() {
        PEAK_REFRESH_HZ.store(0, Ordering::Relaxed);
    }

    /// 控制端要 `fps` 帧时，虚拟屏该用多少刷新率：取本次会话见过的最高值。
    ///
    /// 改分辨率时也要用它，否则控制端把目标帧率临时调到 60，新尺寸就会按 60Hz 建屏，
    /// 之后又得改一次模式（每次都是断流 + 整条视频服务重启）。
    pub fn peak_refresh_for_fps(fps: u32) -> u32 {
        let want = super::refresh_for_fps(fps);
        PEAK_REFRESH_HZ.fetch_max(want, Ordering::Relaxed).max(want)
    }

    /// 控制端改了帧率（性能设置里的 fps）：只换刷新率，不动屏幕位置。
    /// 90fps 在 60Hz 桌面上只能是重复帧，所以这里必须真的把虚拟屏切到 90Hz。
    pub fn sync_virtual_refresh(fps: u32) {
        // 设置页锁了固定模式（含刷新率）时以设置为准，不被控制端的帧率改掉。
        if super::parse_virtual_mode(&prefs().virtual_mode).is_some() {
            return;
        }
        let Some((w, h, hz_now)) = effective_mode() else {
            return;
        };
        // 控制端把目标帧率往下调只是它自己的节流，不代表桌面要变慢：刷新率取本次会话
        // 见过的最高值，这样它随时能调回 90/120，也不用改模式（改一次就断流一次）。
        let peak = peak_refresh_for_fps(fps);
        let hz = peak.max(hz_now);
        if hz_now >= hz {
            return;
        }
        let Some(name) = virtual_display().map(|d| d.name) else {
            return;
        };
        if let Err(err) = crate::zako_vdd::update_modes(w, h, hz) {
            log::warn!("DisplayOutput: mode table for {hz}Hz failed: {err}");
            return;
        }
        match set_display_mode(&name, w, h, hz) {
            Ok((_, _, actual)) => log::info!(
                "DisplayOutput: virtual display refresh {hz_now}Hz -> {actual}Hz for {fps}fps (peak {peak}Hz, session keeps the highest)"
            ),
            Err(err) => log::warn!("DisplayOutput: refresh for {fps}fps failed: {err}"),
        }
    }

    /// 用注册表里的模式唤醒显示器；`pos` 为 None 时保持注册表中的位置。
    fn enable_at(name: &str, pos: Option<(i32, i32)>) -> Result<(), String> {
        let mut dm = mode_of(name, true)
            .ok_or_else(|| format!("无法读取 {name} 的显示模式"))?;
        if let Some((x, y)) = pos {
            unsafe {
                let p = dm.u1.s2_mut();
                p.dmPosition.x = x;
                p.dmPosition.y = y;
            }
            dm.dmFields |= DM_POSITION;
        }
        let rc = unsafe {
            ChangeDisplaySettingsExW(
                wide(name).as_ptr(),
                &mut dm,
                std::ptr::null_mut(),
                CDS_UPDATEREGISTRY | CDS_NORESET,
                std::ptr::null_mut(),
            )
        };
        if rc == DISP_CHANGE_SUCCESSFUL {
            Ok(())
        } else {
            Err(format!("唤醒显示器 {name} 失败 rc={rc}"))
        }
    }

    /// 关闭显示器：空 DEVMODE（dmFields = 0）是 Windows 官方的停用写法。
    fn disable(name: &str) -> Result<(), String> {
        let mut dm = dm_default();
        dm.dmFields = 0;
        let rc = unsafe {
            ChangeDisplaySettingsExW(
                wide(name).as_ptr(),
                &mut dm,
                std::ptr::null_mut(),
                CDS_UPDATEREGISTRY | CDS_NORESET,
                std::ptr::null_mut(),
            )
        };
        if rc == DISP_CHANGE_SUCCESSFUL {
            Ok(())
        } else {
            Err(format!("关闭显示器 {name} 失败 rc={rc}"))
        }
    }

    /// 按保存的完整模式与位置把显示器放回去（立即生效，不用 `CDS_NORESET`）。
    /// 显示器被关闭后注册表模式会失效（`ENUM_REGISTRY_SETTINGS` 读不到），
    /// 所以不能像 `enable_at` 那样依赖注册表，否则会掉到默认分辨率。
    fn restore_display(saved: &SavedDisplay) -> Result<(), String> {
        if saved.w == 0 || saved.h == 0 {
            return enable_at(&saved.name, Some((saved.x, saved.y)));
        }
        let mut dm = mode_of(&saved.name, false).unwrap_or_else(dm_default);
        dm.dmPelsWidth = saved.w;
        dm.dmPelsHeight = saved.h;
        dm.dmFields |= DM_PELSWIDTH | DM_PELSHEIGHT;
        if saved.hz > 1 {
            dm.dmDisplayFrequency = saved.hz;
            dm.dmFields |= DM_DISPLAYFREQUENCY;
        }
        unsafe {
            let p = dm.u1.s2_mut();
            p.dmPosition.x = saved.x;
            p.dmPosition.y = saved.y;
        }
        dm.dmFields |= DM_POSITION;
        let rc = unsafe {
            ChangeDisplaySettingsExW(
                wide(&saved.name).as_ptr(),
                &mut dm,
                std::ptr::null_mut(),
                CDS_UPDATEREGISTRY,
                std::ptr::null_mut(),
            )
        };
        if rc == DISP_CHANGE_SUCCESSFUL {
            Ok(())
        } else {
            Err(format!(
                "恢复显示器 {} 到 {}x{}@{} 失败 rc={rc}",
                saved.name, saved.w, saved.h, saved.hz
            ))
        }
    }

    /// 创建虚拟屏之前先记下物理屏的现状：虚拟屏一建出来，物理屏的
    /// `ENUM_CURRENT_SETTINGS` 就可能被系统改写成别的模式，之后再读就晚了。
    pub fn snapshot_physicals() {
        let list = displays();
        let mut state = load_state();
        for d in list.iter().filter(|d| !d.virtual_display) {
            let mode = mode_of(&d.name, false);
            let (x, y) = mode.as_ref().map(position_of).unwrap_or((0, 0));
            record_move(
                &mut state,
                SavedDisplay {
                    name: d.name.clone(),
                    x,
                    y,
                    width: d.width as i32,
                    off: false,
                    w: d.width,
                    h: d.height,
                    hz: mode.as_ref().map(|m| m.dmDisplayFrequency).unwrap_or(60),
                },
            );
        }
        if state.previous_primary.is_empty() {
            if let Some(p) = list.iter().find(|d| d.primary && !d.virtual_display) {
                state.previous_primary = p.name.clone();
            }
        }
        save_state(&state);
    }

    /// 「不更改 / 激活」时，新建的虚拟屏默认落在原点，会和主屏抢位置
    /// （系统甚至会把它当成新的主显示器）。放到物理屏右侧，保持原主屏不变。
    fn physical_right_edge(exclude: &str) -> i32 {
        // 优先用备份里的原始位置：虚拟屏出现之后 `ENUM_CURRENT_SETTINGS`
        // 在本机会返回错的模式/位置，按它算出来的右边缘会留出空隙。
        let state = load_state();
        let saved_edge = state
            .disabled
            .iter()
            .filter(|s| s.w > 0 && !same_display(&s.name, exclude))
            .map(|s| s.x + s.width)
            .max();
        if let Some(edge) = saved_edge {
            return edge;
        }
        displays()
            .iter()
            .filter(|d| !same_display(&d.name, exclude))
            .map(|d| {
                let x = mode_of(&d.name, false)
                    .map(|dm| position_of(&dm).0)
                    .unwrap_or(0);
                x + d.width as i32
            })
            .max()
            .unwrap_or(2560)
    }

    /// 把每块屏的真实位置写回注册表：注册表里可能残留上一次会话的位置
    /// （例如物理屏被记在 -3840），`apply_graph` 会把旧位置一起拉回来。
    fn sync_positions(list: &[Disp]) {
        for d in list {
            if let Some(dm) = mode_of(&d.name, false) {
                let (x, y) = position_of(&dm);
                if let Err(err) = move_display(&d.name, x, y) {
                    log::warn!("DisplayOutput: {err}");
                }
            }
        }
    }

    fn place_beside_physicals(target: &str) -> Result<(), String> {
        let mut last_err = String::new();
        for attempt in 0..6 {
            let list = displays();
            let Some(t) = list.iter().find(|d| same_display(&d.name, target)) else {
                return Err(format!("显示器 {target} 当前不可用"));
            };
            if !t.virtual_display {
                return Ok(());
            }
            if attempt == 0 {
                sync_positions(&list);
                // 新显示器刚挂上去时，系统自带的拓扑可能还没同步好，
                // 之后所有模式/位置修改都会返回 -1；先重建一次。
                rebuild_topology();
                settle();
            }
            let right = physical_right_edge(target);
            let (cx, cy) = mode_of(target, false)
                .map(|dm| position_of(&dm))
                .unwrap_or((0, 0));
            let primary_elsewhere = list
                .iter()
                .any(|d| d.primary && !same_display(&d.name, target));
            if cx == right && cy == 0 && primary_elsewhere {
                return Ok(());
            }
            match move_display(target, right, 0) {
                Ok(()) => {
                    let _ = apply_graph();
                    log::info!(
                        "DisplayOutput: '{}' placed beside physical displays at {right},0",
                        target
                    );
                }
                Err(err) => last_err = err,
            }
            // 新显示器挂上去的头几百毫秒位置会被系统改写，重试几次。
            if attempt < 5 {
                settle();
            }
        }
        if last_err.is_empty() {
            Ok(())
        } else {
            Err(last_err)
        }
    }

    /// 用备份里的已知模式把显示器设为主屏（原点 0,0）。
    /// 不走 `ENUM_CURRENT_SETTINGS`：虚拟屏出现后它在本机会返回错的模式，导致 rc=-1。
    fn make_primary_saved(saved: &SavedDisplay) -> Result<(), String> {
        let mut dm = dm_default();
        dm.dmPelsWidth = saved.w;
        dm.dmPelsHeight = saved.h;
        dm.dmFields |= DM_PELSWIDTH | DM_PELSHEIGHT;
        if saved.hz > 1 {
            dm.dmDisplayFrequency = saved.hz;
            dm.dmFields |= DM_DISPLAYFREQUENCY;
        }
        unsafe {
            let p = dm.u1.s2_mut();
            p.dmPosition.x = 0;
            p.dmPosition.y = 0;
        }
        dm.dmFields |= DM_POSITION;
        let rc = unsafe {
            ChangeDisplaySettingsExW(
                wide(&saved.name).as_ptr(),
                &mut dm,
                std::ptr::null_mut(),
                CDS_UPDATEREGISTRY | CDS_SET_PRIMARY,
                std::ptr::null_mut(),
            )
        };
        if rc == DISP_CHANGE_SUCCESSFUL {
            Ok(())
        } else {
            Err(format!("{} 设为主显示器失败 rc={rc}", saved.name))
        }
    }

    /// 「不更改 / 激活」把主屏还给物理屏：新显示器挂上去时系统常把它当主屏，
    /// 而且改写会持续几百毫秒，这里重试到物理屏真正拿回主屏为止。
    fn assert_physical_primary() {
        let state = load_state();
        let mut rebuilt = false;
        for _ in 0..6 {
            let list = displays();
            let Some(vdd) = list.iter().find(|d| d.virtual_display && d.primary) else {
                return;
            };
            let Some(physical) = list.iter().find(|d| !d.virtual_display).cloned() else {
                return;
            };
            log::info!(
                "DisplayOutput: '{}' took primary, handing it back to '{}'",
                vdd.name,
                physical.name
            );
            let saved = state
                .disabled
                .iter()
                .find(|s| s.w > 0 && same_display(&s.name, &physical.name));
            let mut result = match saved {
                Some(saved) => make_primary_saved(saved),
                None => make_primary(&physical.name, false),
            };
            if result.is_err() && !rebuilt {
                // 系统拓扑卡住时先重建，再试一次。
                rebuild_topology();
                settle();
                rebuilt = true;
                result = match saved {
                    Some(saved) => make_primary_saved(saved),
                    None => make_primary(&physical.name, false),
                };
            }
            if let Err(err) = result {
                log::warn!("DisplayOutput: {err}");
            }
            let _ = apply_graph();
            std::thread::sleep(Duration::from_millis(400));
        }
    }

    /// 重建一次显示拓扑。虚拟屏销毁后注册表里可能残留指向它的无效路径，
    /// 之后所有 `ChangeDisplaySettingsExW` 都会返回 DISP_CHANGE_FAILED(-1)，
    /// 必须先用 Topology 模式让系统重新生成一份干净的配置。
    pub fn rebuild_topology() {
        // 只有一块活动屏时用 INTERNAL，多屏时用 EXTEND。
        let active = displays().len();
        let topology = if active > 1 { 0x4 } else { 0x1 }; // SDC_TOPOLOGY_EXTEND / INTERNAL
        let rc = unsafe {
            SetDisplayConfig(
                0,
                std::ptr::null(),
                0,
                std::ptr::null(),
                topology | 0x80, // | SDC_APPLY
            )
        };
        if rc == 0 {
            log::info!("DisplayOutput: display topology rebuilt (displays={active})");
        } else {
            log::warn!("DisplayOutput: rebuild display topology rc={rc}");
        }
    }

    /// 把「已连接、未挂到桌面」的显示器接进桌面。
    ///
    /// 新建的虚拟显示器在残留拓扑下不会被 Windows 自动挂上（驱动建好了，系统一直
    /// 标成未连接），`SDC_TOPOLOGY_EXTEND` 是唯一能把它拉进来的调用；`INTERNAL`
    /// 只会保留现有那块屏。只有一块物理屏时它等于「把挂起的那块屏扩展进来」。
    pub fn attach_pending_displays() {
        let rc = unsafe {
            SetDisplayConfig(
                0,
                std::ptr::null(),
                0,
                std::ptr::null(),
                0x4 | 0x80, // SDC_TOPOLOGY_EXTEND | SDC_APPLY
            )
        };
        if rc == 0 {
            log::info!("DisplayOutput: extend topology applied to attach pending displays");
        } else {
            log::warn!("DisplayOutput: attach pending displays rc={rc}");
        }
    }

    /// 只改位置、不动模式；先读注册表模式，保证显示器仍是「开」的状态。
    fn move_display(name: &str, x: i32, y: i32) -> Result<(), String> {
        let mut dm = mode_of(name, true)
            .or_else(|| mode_of(name, false))
            .ok_or_else(|| format!("无法读取 {name} 的显示模式"))?;
        unsafe {
            let p = dm.u1.s2_mut();
            p.dmPosition.x = x;
            p.dmPosition.y = y;
        }
        dm.dmFields |= DM_POSITION;
        let rc = unsafe {
            ChangeDisplaySettingsExW(
                wide(name).as_ptr(),
                &mut dm,
                std::ptr::null_mut(),
                CDS_UPDATEREGISTRY | CDS_NORESET,
                std::ptr::null_mut(),
            )
        };
        if rc == DISP_CHANGE_SUCCESSFUL {
            Ok(())
        } else {
            Err(format!("移动显示器 {name} 失败 rc={rc}"))
        }
    }

    /// 桌面矩形和目标显示器重叠的显示器会被系统判成无效拓扑直接丢弃
    /// （新建的虚拟屏默认也在原点，所以「设为主屏」必须先把别人挪开）。
    /// 返回被挪动的显示器原始位置，供恢复时摆回去。
    fn avoid_overlap(target: &str) -> Vec<SavedDisplay> {
        let list = displays();
        let Some(t) = list.iter().find(|d| same_display(&d.name, target)).cloned() else {
            return Vec::new();
        };
        let (tw, th) = (t.width as i32, t.height as i32);
        let mut moved = Vec::new();
        let mut x = tw;
        for other in list.iter().filter(|d| !same_display(&d.name, target)) {
            let Some(dm) = mode_of(&other.name, false) else {
                continue;
            };
            let (ox, oy) = position_of(&dm);
            let overlap = ox < x && ox + other.width as i32 > 0 && oy < th && oy + other.height as i32 > 0;
            if !overlap {
                continue;
            }
            // 已经被挪到右边的不再重复挪。
            if ox >= tw {
                x = x.max(ox + other.width as i32);
                continue;
            }
            if let Err(err) = move_display(&other.name, x, 0) {
                log::warn!("DisplayOutput: {err}");
                continue;
            }
            log::info!(
                "DisplayOutput: '{}' moved to {},0 to avoid overlap",
                other.name,
                x
            );
            moved.push(SavedDisplay {
                name: other.name.clone(),
                x: ox,
                y: oy,
                width: other.width as i32,
                off: false,
                w: dm.dmPelsWidth,
                h: dm.dmPelsHeight,
                hz: dm.dmDisplayFrequency,
            });
            x += other.width as i32;
        }
        moved
    }

    fn record_move(state: &mut State, saved: SavedDisplay) {
        if !state
            .disabled
            .iter()
            .any(|d| same_display(&d.name, &saved.name))
        {
            state.disabled.push(saved);
        }
    }

    /// 把目标显示器移到桌面原点并设为主显示器。
    fn make_primary(name: &str, reposition_others: bool) -> Result<(), String> {
        let mut dm = mode_of(name, false)
            .or_else(|| mode_of(name, true))
            .ok_or_else(|| "无法读取显示器模式".to_owned())?;
        let (offx, offy) = position_of(&dm);
        unsafe {
            let pos = dm.u1.s2_mut();
            pos.dmPosition.x = 0;
            pos.dmPosition.y = 0;
        }
        dm.dmFields |= DM_POSITION;
        let flags = CDS_UPDATEREGISTRY | CDS_NORESET;
        let rc = unsafe {
            ChangeDisplaySettingsExW(
                wide(name).as_ptr(),
                &mut dm,
                std::ptr::null_mut(),
                flags | CDS_SET_PRIMARY,
                std::ptr::null_mut(),
            )
        };
        if rc != DISP_CHANGE_SUCCESSFUL {
            // 虚拟屏刚挂上桌面时 `ENUM_CURRENT_SETTINGS` 可能报出一个并不存在的模式
            // （例如 2560x1440 的屏报 3840x2160），照它提交必然 -1。这种情况改用
            // 枚举出来的真实尺寸，且不动刷新率。
            let size = displays()
                .into_iter()
                .find(|d| same_display(&d.name, name))
                .map(|d| (d.width, d.height));
            if let Some((w, h)) = size {
                if let Ok(()) = make_primary_size(name, w, h) {
                    if reposition_others {
                        shift_others(offx, offy, name);
                    }
                    return Ok(());
                }
            }
            return Err(format!("设置主显示器失败 rc={rc}"));
        }
        if reposition_others {
            shift_others(offx, offy, name);
        }
        Ok(())
    }

    /// 只按尺寸把显示器摆到原点并设为主屏（不写刷新率，沿用当前值）。
    fn make_primary_size(name: &str, width: u32, height: u32) -> Result<(), String> {
        let mut dm = dm_default();
        dm.dmPelsWidth = width;
        dm.dmPelsHeight = height;
        dm.dmBitsPerPel = 32;
        dm.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT | DM_BITSPERPEL | DM_POSITION;
        unsafe {
            let pos = dm.u1.s2_mut();
            pos.dmPosition.x = 0;
            pos.dmPosition.y = 0;
        }
        let rc = unsafe {
            ChangeDisplaySettingsExW(
                wide(name).as_ptr(),
                &mut dm,
                std::ptr::null_mut(),
                CDS_UPDATEREGISTRY | CDS_NORESET | CDS_SET_PRIMARY,
                std::ptr::null_mut(),
            )
        };
        if rc == DISP_CHANGE_SUCCESSFUL {
            Ok(())
        } else {
            Err(format!("设置主显示器失败 rc={rc}"))
        }
    }

    /// 主屏挪到原点后，其余屏跟着挪同样的偏移，保持原来的相对位置。
    fn shift_others(offx: i32, offy: i32, name: &str) {
        if offx == 0 && offy == 0 {
            return;
        }
        for other in displays() {
            if same_display(&other.name, name) {
                continue;
            }
            let Some(mut other_dm) = mode_of(&other.name, false) else {
                continue;
            };
            unsafe {
                let pos = other_dm.u1.s2_mut();
                pos.dmPosition.x -= offx;
                pos.dmPosition.y -= offy;
            }
            other_dm.dmFields |= DM_POSITION;
            let rc = unsafe {
                ChangeDisplaySettingsExW(
                    wide(&other.name).as_ptr(),
                    &mut other_dm,
                    std::ptr::null_mut(),
                    CDS_UPDATEREGISTRY | CDS_NORESET,
                    std::ptr::null_mut(),
                )
            };
            if rc != DISP_CHANGE_SUCCESSFUL {
                log::warn!("DisplayOutput: move '{}' failed: rc={rc}", other.name);
            }
        }
    }

    fn is_primary(name: &str) -> bool {
        displays()
            .iter()
            .any(|d| same_display(&d.name, name) && d.primary)
    }

    fn note_previous_primary(target: &str) {
        let mut state = load_state();
        if !state.previous_primary.is_empty() {
            return;
        }
        // 新建的虚拟屏默认也在原点，位置判断会同时命中两块屏，优先取物理屏。
        let pick = displays()
            .into_iter()
            .find(|d| d.primary && !d.virtual_display && !same_display(&d.name, target));
        if let Some(primary) = pick {
            state.previous_primary = primary.name;
            save_state(&state);
        }
    }

    fn only_display(target: &str) -> Result<(), String> {
        let list = displays();
        if !list.iter().any(|d| same_display(&d.name, target)) {
            return Err(format!("显示器 {target} 当前不可用"));
        }
        note_previous_primary(target);
        let mut state = load_state();

        // 1. 先试着关掉其他显示器；不少 Windows 版本/显卡驱动会静默忽略关闭请求，
        //    关不掉的那几块在第 2 步挪到右边去，不和原点打架。
        for other in list.iter().filter(|d| !same_display(&d.name, target)) {
            let mode = mode_of(&other.name, false);
            let (px, py) = mode
                .as_ref()
                .map(|dm| position_of(dm))
                .unwrap_or((other_width_offset(&list, &other.name), 0));
            match disable(&other.name) {
                Ok(()) => record_move(
                    &mut state,
                    SavedDisplay {
                        name: other.name.clone(),
                        x: px,
                        y: py,
                        width: other.width as i32,
                        off: true,
                        w: mode.as_ref().map(|dm| dm.dmPelsWidth).unwrap_or(0),
                        h: mode.as_ref().map(|dm| dm.dmPelsHeight).unwrap_or(0),
                        hz: mode
                            .as_ref()
                            .map(|dm| dm.dmDisplayFrequency)
                            .unwrap_or(0),
                    },
                ),
                Err(err) => log::warn!("DisplayOutput: {err}"),
            }
        }
        save_state(&state);
        let _ = apply_graph();

        // 2. 还活着的其他屏先让开原点。以前这里先把原位置写回注册表：虚拟屏刚建好时
        //    和物理屏都在 (0,0)，写回去之后「设为主屏」就因位置冲突返回 -1，
        //    虚拟屏于是永远当不上主屏。
        for saved in avoid_overlap(target) {
            record_move(&mut state, saved);
        }
        save_state(&state);
        let _ = apply_graph();

        // 3. 目标回到原点当主屏。
        if let Err(err) = make_primary(target, false) {
            log::warn!("DisplayOutput: {err}");
        }
        if let Err(err) = apply_graph() {
            log::warn!("DisplayOutput: {err}");
        }

        // 4. 校验一次：系统不认这份拓扑时（注册表里常残留上一次会话的无效路径），
        //    重建一份干净拓扑再试一次。
        if !is_primary(target) {
            log::warn!(
                "DisplayOutput: '{}' did not become primary, retrying with a clean topology",
                target
            );
            rebuild_topology();
            settle();
            for saved in avoid_overlap(target) {
                record_move(&mut state, saved);
            }
            save_state(&state);
            if let Err(err) = make_primary(target, false) {
                log::warn!("DisplayOutput: {err}");
            }
            let _ = apply_graph();
        }

        let active = displays();
        if !is_primary(target) {
            log::warn!(
                "DisplayOutput: '{}' still not primary after retry (driver refused)",
                target
            );
        }
        if active.len() > 1 {
            log::warn!(
                "DisplayOutput: system kept {} displays active, only-primary fallback",
                active.len()
            );
            // 关不掉的那些已经挪到右侧，状态里改成「挪动」，恢复时按位置摆回。
            let mut state = load_state();
            for entry in state.disabled.iter_mut() {
                if entry.off && active.iter().any(|a| same_display(&a.name, &entry.name)) {
                    entry.off = false;
                }
            }
            save_state(&state);
        } else {
            log::info!("DisplayOutput: only display '{target}'");
        }
        Ok(())
    }

    /// 记录被关掉的显示器原来在桌面上的横向位置，恢复时按原样摆回去。
    fn other_width_offset(list: &[Disp], name: &str) -> i32 {
        let mut x = 0;
        for disp in list {
            if same_display(&disp.name, name) {
                return x;
            }
            x += disp.width as i32;
        }
        x
    }

    /// 按配置项处理目标显示器：不变 / 激活 / 主显示器 / 仅使用。
    pub fn apply_layout(layout: &str, target: &str) -> Result<String, String> {
        let layout = normalize_layout(layout);
        // 兜底：如果调用方还没备份物理屏现状（例如服务端直接调到这里），
        // 现在补一份；已有记录不会被覆盖。
        snapshot_physicals();
        match layout.as_str() {
            LAYOUT_NONE => {
                if let Err(err) = place_beside_physicals(target) {
                    log::warn!("DisplayOutput: {err}");
                }
                // 注册表里可能还记着虚拟屏是主屏，这里把主屏还给物理屏。
                if let Err(err) = restore_previous_primary(&load_state()) {
                    log::warn!("DisplayOutput: {err}");
                }
                let _ = apply_graph();
                assert_physical_primary();
                Ok(format!("输出到 {target}，显示器配置保持不变"))
            }
            LAYOUT_ACTIVATE => {
                let right = physical_right_edge(target);
                if let Err(err) = enable_at(target, Some((right, 0))) {
                    log::warn!("DisplayOutput: {err}");
                }
                if let Err(err) = place_beside_physicals(target) {
                    log::warn!("DisplayOutput: {err}");
                }
                if let Err(err) = restore_previous_primary(&load_state()) {
                    log::warn!("DisplayOutput: {err}");
                }
                let _ = apply_graph();
                assert_physical_primary();
                Ok(format!("已激活 {target}（排在主显示器右侧）"))
            }
            LAYOUT_PRIMARY => {
                note_previous_primary(target);
                if let Err(err) = make_primary(target, true) {
                    log::warn!("DisplayOutput: {err}");
                }
                let mut state = load_state();
                for saved in avoid_overlap(target) {
                    record_move(&mut state, saved);
                }
                save_state(&state);
                let _ = apply_graph();
                if !is_primary(target) {
                    rebuild_topology();
                    settle();
                    if let Err(err) = make_primary(target, false) {
                        log::warn!("DisplayOutput: {err}");
                    }
                    let _ = apply_graph();
                }
                if is_primary(target) {
                    Ok(format!("{target} 已成为主显示器"))
                } else {
                    Err(format!("{target} 没能成为主显示器（系统拒绝了这次拓扑变更）"))
                }
            }
            _ => {
                only_display(target)?;
                if !is_primary(target) {
                    return Err(format!(
                        "{target} 没能成为主显示器（系统拒绝了这次拓扑变更）"
                    ));
                }
                if displays().len() > 1 {
                    Ok(format!("{target} 已设为主显示器（系统不允许关闭其他显示器时保持扩展）"))
                } else {
                    Ok(format!("仅使用 {target}，其他显示器已关闭"))
                }
            }
        }
    }

    /// 设置页点击「输出显示器 / 显示器配置」时立即生效，并记住偏好。
    pub fn apply(output: &str, layout: &str) -> Result<String, String> {
        let output = normalize_output(output);
        let layout = normalize_layout(layout);
        let mut prefs = prefs();
        prefs.output = output.clone();
        prefs.layout = layout.clone();
        save_prefs(&prefs)?;
        if output == OUTPUT_AUTO {
            return Ok("由主机决定：手机/平板远控时自动切到基地虚拟显示器".to_owned());
        }
        let target = if output == OUTPUT_VIRTUAL {
            match virtual_display() {
                Some(disp) => disp.name,
                None => {
                    // 建屏前先备份物理屏现状，建完之后读到的不再可靠。
                    snapshot_physicals();
                    let (w, h, hz) = super::parse_virtual_mode(&prefs.virtual_mode)
                        .unwrap_or((1920, 1080, 60));
                    let (_, name) = crate::zako_vdd::ensure_display_mode(w, h, hz)?;
                    name
                }
            }
        } else {
            output.clone()
        };
        apply_layout(&layout, &target)
    }

    /// 会话结束：虚拟屏让位 → 唤醒一块物理屏 → 销毁虚拟屏 → 重建拓扑 → 全部复位。
    pub fn restore_all() {
        let state = load_state();

        // 1. 虚拟屏还在原点当主屏时先挪到右侧，把原点让出来：
        //    否则物理屏回原点和它重叠，重叠的拓扑会被系统丢弃。
        if let Some(vdd) = virtual_display() {
            let width = displays()
                .iter()
                .filter(|d| !d.virtual_display)
                .map(|d| d.width as i32)
                .max()
                .unwrap_or(2560);
            if let Err(err) = move_display(&vdd.name, width, 0) {
                log::warn!("DisplayOutput: {err}");
            }
            let _ = apply_graph();
            settle();
        }

        // 2. 先唤醒一块物理屏，保证销毁虚拟屏时桌面不会空。
        for saved in &state.disabled {
            if restore_display(saved).is_ok() {
                break;
            }
        }
        let _ = apply_graph();

        // 3. 销毁虚拟屏（物理屏已就位，不会黑屏）。
        crate::zako_vdd::destroy_display();

        // 4. 重建拓扑：残留的无效路径会让之后所有模式修改返回 -1。
        rebuild_topology();
        settle();

        // 5. 动过的物理屏按原模式、原位置放回去。
        for saved in &state.disabled {
            if let Err(err) = restore_display(saved) {
                log::warn!("DisplayOutput: {err}");
            }
        }
        // 6. 主显示器还给原来那块。
        if let Err(err) = restore_previous_primary(&state) {
            log::warn!("DisplayOutput: {err}");
        }
        let _ = apply_graph();

        // 7. 校验模式：批量提交偶尔会被系统回退成别的大小，这里逐块钉死。
        let mut fixed = false;
        for saved in &state.disabled {
            if saved.w == 0 || saved.h == 0 {
                continue;
            }
            let actual = displays()
                .into_iter()
                .find(|d| same_display(&d.name, &saved.name));
            match actual {
                Some(d) if d.width == saved.w && d.height == saved.h => {}
                Some(_) => match restore_display(saved) {
                    Ok(()) => fixed = true,
                    Err(err) => log::warn!("DisplayOutput: {err}"),
                },
                None => match restore_display(saved) {
                    Ok(()) => fixed = true,
                    Err(err) => log::warn!("DisplayOutput: {err}"),
                },
            }
        }
        if fixed {
            let _ = apply_graph();
        }
        clear_state();
        log::info!("DisplayOutput: previous display layout restored");
    }

    fn restore_previous_primary(state: &State) -> Result<(), String> {
        if state.previous_primary.is_empty() {
            return Ok(());
        }
        // 记录的必须是还在的物理屏；虚拟屏自己不能当恢复目标。
        let target = displays()
            .into_iter()
            .find(|d| same_display(&d.name, &state.previous_primary) && !d.virtual_display);
        match target {
            Some(d) => make_primary(&d.name, false),
            None => Ok(()),
        }
    }

    pub fn status_json() -> String {
        let prefs = prefs();
        let state = load_state();
        let driver: serde_json::Value = serde_json::from_str(&crate::zako_vdd::status_json())
            .unwrap_or(serde_json::Value::Null);
        let list = displays();
        let virtual_display = list.iter().find(|d| d.virtual_display).cloned();
        let effect = match prefs.output.as_str() {
            OUTPUT_AUTO => "由主机决定：手机/平板远控时自动切到基地虚拟显示器".to_owned(),
            OUTPUT_VIRTUAL => match &virtual_display {
                Some(d) => format!("基地虚拟显示器 {} × {}", d.width, d.height),
                None => "基地虚拟显示器尚未创建".to_owned(),
            },
            other => format!("输出到 {other}"),
        };
        serde_json::json!({
            "output": prefs.output,
            "layout": prefs.layout,
            "virtual_mode": prefs.virtual_mode,
            "virtual_actual": effective_mode().map(|(w, h, hz)| {
                serde_json::json!({ "width": w, "height": h, "hz": hz })
            }),
            "displays": list,
            "virtual": virtual_display,
            "disabled": state.disabled.iter().map(|d| d.name.clone()).collect::<Vec<_>>(),
            "previous_primary": state.previous_primary,
            "driver": driver,
            "effect": effect,
        })
        .to_string()
    }

    pub fn apply_json(output: &str, layout: &str) -> String {
        match apply(output, layout) {
            Ok(message) => serde_json::json!({ "ok": true, "message": message }).to_string(),
            Err(err) => serde_json::json!({ "ok": false, "message": err }).to_string(),
        }
    }

    pub fn set_virtual_mode_json(spec: &str) -> String {
        match set_virtual_mode(spec) {
            Ok(message) => serde_json::json!({ "ok": true, "message": message }).to_string(),
            Err(err) => serde_json::json!({ "ok": false, "message": err }).to_string(),
        }
    }

    /// 拓扑提交后给驱动/系统留一点刷新时间。
    fn settle() {
        std::thread::sleep(Duration::from_millis(300));
    }
}

#[cfg(not(windows))]
mod stub {
    pub const OUTPUT_AUTO: &str = "auto";
    pub const OUTPUT_VIRTUAL: &str = "virtual";
    pub const LAYOUT_NONE: &str = "none";
    pub const LAYOUT_ACTIVATE: &str = "activate";
    pub const LAYOUT_PRIMARY: &str = "primary";
    pub const LAYOUT_ONLY: &str = "only";

    use super::Prefs;

    pub fn prefs() -> Prefs {
        Prefs::default()
    }

    pub fn startup_mode(_pref: &Prefs) -> (u32, u32, u32) {
        (1920, 1080, 60)
    }

    pub fn remember_mode(_width: u32, _height: u32, _hz: u32) {}

    pub fn is_virtual_primary() -> bool {
        false
    }

    pub fn apply(_output: &str, _layout: &str) -> Result<String, String> {
        Err("仅在 Windows 被控端可用".to_owned())
    }

    pub fn apply_layout(_layout: &str, _target: &str) -> Result<String, String> {
        Err("仅在 Windows 被控端可用".to_owned())
    }

    pub fn restore_all() {}

    pub fn rebuild_topology() {}

    pub fn attach_pending_displays() {}

    pub fn status_json() -> String {
        serde_json::json!({ "output": OUTPUT_AUTO, "layout": LAYOUT_ONLY, "displays": [] })
            .to_string()
    }

    pub fn apply_json(_output: &str, _layout: &str) -> String {
        serde_json::json!({ "ok": false, "message": "仅在 Windows 被控端可用" }).to_string()
    }

    pub fn set_virtual_mode(_spec: &str) -> Result<String, String> {
        Err("仅在 Windows 被控端可用".to_owned())
    }

    pub fn set_virtual_mode_json(_spec: &str) -> String {
        serde_json::json!({ "ok": false, "message": "仅在 Windows 被控端可用" }).to_string()
    }

    pub fn sync_virtual_refresh(_fps: u32) {}

    pub fn reset_peak_refresh() {}

    pub fn peak_refresh_for_fps(fps: u32) -> u32 {
        super::refresh_for_fps(fps)
    }

    pub fn effective_mode() -> Option<(u32, u32, u32)> {
        None
    }

    pub fn set_display_mode(
        _name: &str,
        _width: u32,
        _height: u32,
        _hz: u32,
    ) -> Result<(u32, u32, u32), String> {
        Err("仅在 Windows 被控端可用".to_owned())
    }
}

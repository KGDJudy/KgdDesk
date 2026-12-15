//! 基地虚拟显示驱动（ZakoVDD）状态、安装、卸载与运行期控制。
//!
//! 手机/平板远控时，把桌面切到一块按控制端分辨率创建的虚拟显示器，可以避免
//! 修改物理显示器分辨率带来的黑屏、模式缺失和缩放问题。这里的实现与
//! Foundation Sunshine 使用同一套驱动控制协议：
//!
//! * 控制通道：设备接口 `{DA9F8C2B-7E4F-49A1-9D4E-6F2B0E1A0C4D}`，
//!   `IOCTL_VDD_COMMAND` 传入以 NUL 结尾的 UTF-16 命令字符串；
//! * `SETMODES WxHxHz,...` 更新驱动的实时模式表；
//! * `CREATEMONITOR` / `DESTROYMONITOR` 创建/销毁一块虚拟显示器。
//!
//! 设置页里同时需要检测驱动、比对 GitHub 最新版、一键修复/更新与卸载。

#[cfg(windows)]
pub use imp::*;

#[cfg(not(windows))]
pub use stub::*;

#[cfg(windows)]
mod imp {
    use hbb_common::{lazy_static::lazy_static, log};
    use serde_derive::{Deserialize, Serialize};
    use std::{
        io::{Read, Write},
        path::{Path, PathBuf},
        process::{Command, Stdio},
        sync::{
            atomic::{AtomicBool, Ordering},
            Mutex,
        },
        time::{Duration, SystemTime, UNIX_EPOCH},
    };
    use winapi::{
        shared::{
            guiddef::GUID,
            minwindef::{DWORD, FALSE},
        },
        um::{
            wingdi::{
                DEVMODEW, DISPLAY_DEVICEW, DISPLAY_DEVICE_ACTIVE,
                DISPLAY_DEVICE_MIRRORING_DRIVER, DM_POSITION,
            },
            winuser::{
                ChangeDisplaySettingsExW, EnumDisplayDevicesW, EnumDisplaySettingsW,
                CDS_NORESET, CDS_SET_PRIMARY, CDS_UPDATEREGISTRY, DISP_CHANGE_SUCCESSFUL,
                ENUM_CURRENT_SETTINGS,
            },
        },
    };

    const GITHUB_API: &str = "https://api.github.com/repos/qiin2333/zako-vdd/releases/latest";
    const GITHUB_LATEST: &str = "https://github.com/qiin2333/zako-vdd/releases/latest";
    const GITHUB_REPO: &str = "https://github.com";
    const DOWNLOAD_PATH: &str = "/qiin2333/zako-vdd/releases/download/";
    const ASSET_NAME: &str = "zakovdd.zip";
    const DEVICE_DESC_LOWER: &str = "zako display adapter";
    const HARDWARE_ID: &str = "Root\\ZakoVDD";
    const INF_NAME: &str = "ZakoVDD.inf";
    const INF_STORE_KEY: &str = "zakovdd.inf";
    const CERT_NAME: &str = "ZakoVDD.cer";
    const DISPLAY_CLASS_KEY: &str =
        r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";
    const DRIVER_STORE_KEY: &str = r"SYSTEM\DriverDatabase\DriverInfFiles";

    // CTL_CODE(FILE_DEVICE_UNKNOWN, 0x800, METHOD_BUFFERED, FILE_WRITE_DATA)
    const IOCTL_VDD_COMMAND: u32 = 0x0022_A000;
    const CONTROL_GUID: GUID = GUID {
        Data1: 0xDA9F8C2B,
        Data2: 0x7E4F,
        Data3: 0x49A1,
        Data4: [0x9D, 0x4E, 0x6F, 0x2B, 0x0E, 0x1A, 0x0C, 0x4D],
    };
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const JOB_STALE_SECS: i64 = 300;
    const MAX_MODES: usize = 96;

    #[derive(Serialize, Deserialize, Clone, Default)]
    struct JobState {
        busy: bool,
        ok: bool,
        action: String,
        stage: String,
        message: String,
        updated_at: i64,
    }

    #[derive(Serialize, Deserialize, Clone, Default)]
    struct Latest {
        version: String,
        url: String,
        size: u64,
        fetched_at: i64,
    }

    #[derive(Serialize)]
    struct StatusOut {
        installed: bool,
        version: String,
        latest: String,
        up_to_date: bool,
        available: bool,
        busy: bool,
        ok: bool,
        action: String,
        stage: String,
        message: String,
        updated_at: i64,
    }

    struct Probe {
        installed: bool,
        version: String,
        available: bool,
    }

    lazy_static! {
        static ref JOB: Mutex<JobState> = Mutex::new(JobState::default());
        static ref LATEST: Mutex<Latest> = Mutex::new(Latest::default());
        static ref BUSY: AtomicBool = AtomicBool::new(false);
        /// 创建虚拟显示器前的主屏设备名，断开时恢复。
        static ref PRIMARY_BACKUP: Mutex<Option<String>> = Mutex::new(None);
    }

    /// 当前这块虚拟显示器是否由本进程创建（断开时需要销毁）。
    static CREATED: AtomicBool = AtomicBool::new(false);

    fn now_ts() -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or_default()
    }

    fn job_dir() -> PathBuf {
        std::env::var_os("ProgramData")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"))
            .join("KgdDesk")
    }

    fn job_path() -> PathBuf {
        job_dir().join("zako_vdd_job.json")
    }

    /// 标记文件：记录本机当前有一块由 KgdDesk 创建的虚拟显示器。
    /// 进程崩溃/服务重启后仍能在下一次断开时把它清理掉。
    fn marker_path() -> PathBuf {
        job_dir().join("zako_vdd_active")
    }

    fn latest_path() -> PathBuf {
        job_dir().join("zako_vdd_latest.json")
    }

    fn persist_job(job: &JobState) {
        let _ = std::fs::create_dir_all(job_dir());
        if let Ok(body) = serde_json::to_vec(job) {
            if let Err(err) = std::fs::write(job_path(), body) {
                log::warn!("ZakoVDD: failed to persist job state: {err}");
            }
        }
    }

    fn read_job_file() -> Option<JobState> {
        let body = std::fs::read(job_path()).ok()?;
        serde_json::from_slice(&body).ok()
    }

    fn job_snapshot() -> JobState {
        let mem = JOB
            .lock()
            .map(|job| job.clone())
            .unwrap_or_else(|err| err.into_inner().clone());
        let mut job = read_job_file()
            .filter(|job| job.updated_at >= mem.updated_at)
            .unwrap_or(mem);
        if job.busy && now_ts() - job.updated_at > JOB_STALE_SECS {
            job.busy = false;
            job.ok = false;
            job.stage = "timeout".to_owned();
            job.message = "操作超时或已被取消".to_owned();
        }
        job
    }

    fn set_stage(stage: &str, message: &str) {
        let job = {
            let mut job = JOB.lock().unwrap_or_else(|err| err.into_inner());
            job.busy = true;
            job.ok = true;
            job.stage = stage.to_owned();
            job.message = message.to_owned();
            job.updated_at = now_ts();
            job.clone()
        };
        persist_job(&job);
    }

    fn finish_job(ok: bool, stage: &str, message: &str) {
        let job = {
            let mut job = JOB.lock().unwrap_or_else(|err| err.into_inner());
            job.busy = false;
            job.ok = ok;
            job.stage = stage.to_owned();
            job.message = message.to_owned();
            job.updated_at = now_ts();
            job.clone()
        };
        persist_job(&job);
    }

    fn load_latest_cache() -> Latest {
        if let Ok(cache) = LATEST.lock() {
            if !cache.version.is_empty() {
                return cache.clone();
            }
        }
        std::fs::read(latest_path())
            .ok()
            .and_then(|body| serde_json::from_slice::<Latest>(&body).ok())
            .unwrap_or_default()
    }

    fn store_latest(latest: &Latest) {
        let _ = std::fs::create_dir_all(job_dir());
        if let Ok(body) = serde_json::to_vec(latest) {
            let _ = std::fs::write(latest_path(), body);
        }
        if let Ok(mut cache) = LATEST.lock() {
            *cache = latest.clone();
        }
    }

    fn parse_version(value: &str) -> (u32, u32, u32) {
        let core = value.trim().trim_start_matches(['v', 'V']);
        let core = core.split(['-', '+']).next().unwrap_or_default();
        let parts: Vec<u32> = core
            .split('.')
            .filter_map(|p| p.trim().parse::<u32>().ok())
            .collect();
        match parts.len() {
            0 => (0, 0, 0),
            1 => (parts[0], 0, 0),
            2 => (parts[0], parts[1], 0),
            _ => {
                let n = parts.len();
                (parts[n - 3], parts[n - 2], parts[n - 1])
            }
        }
    }

    fn version_newer(latest: &str, current: &str) -> bool {
        parse_version(latest) > parse_version(current)
    }

    fn registry_driver_version() -> Option<String> {
        use winreg::{
            enums::{HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_64KEY},
            RegKey,
        };
        let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
        let class = hklm
            .open_subkey_with_flags(DISPLAY_CLASS_KEY, KEY_READ | KEY_WOW64_64KEY)
            .ok()?;
        for name in class.enum_keys().flatten() {
            let Ok(sub) = class.open_subkey_with_flags(&name, KEY_READ | KEY_WOW64_64KEY) else {
                continue;
            };
            let desc: String = sub.get_value("DriverDesc").unwrap_or_default();
            if desc.to_lowercase().contains("zako") {
                let version: String = sub.get_value("DriverVersion").unwrap_or_default();
                return Some(version);
            }
        }
        None
    }

    /// 驱动库里的发布名（`oemXX.inf`）。注册表里的键名是发布名，
    /// 需要按 Active/默认值里记录的原始 inf 名反向查找。
    fn driver_store_inf_name() -> Option<String> {
        use winreg::{
            enums::{HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_64KEY},
            RegKey,
        };
        let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
        let base = hklm
            .open_subkey_with_flags(DRIVER_STORE_KEY, KEY_READ | KEY_WOW64_64KEY)
            .ok()?;
        for name in base.enum_keys().flatten() {
            if !name.to_lowercase().starts_with("oem") {
                continue;
            }
            let Ok(key) = base.open_subkey_with_flags(&name, KEY_READ | KEY_WOW64_64KEY) else {
                continue;
            };
            for value_name in ["", "Active"] {
                if let Ok(value) = key.get_value::<String, _>(value_name) {
                    if value.to_lowercase().contains(INF_STORE_KEY) {
                        return Some(name);
                    }
                }
            }
        }
        None
    }

    /// 枚举活动显示设备，返回 (设备名, 适配器描述)。
    fn active_displays() -> Vec<(String, String)> {
        let mut displays = Vec::new();
        let mut index = 0;
        loop {
            let mut dd: DISPLAY_DEVICEW = unsafe { std::mem::zeroed() };
            dd.cb = std::mem::size_of::<DISPLAY_DEVICEW>() as DWORD;
            let ok = unsafe { EnumDisplayDevicesW(std::ptr::null(), index, &mut dd, 0) };
            if ok == FALSE {
                break;
            }
            index += 1;
            if dd.StateFlags & DISPLAY_DEVICE_ACTIVE == 0
                || dd.StateFlags & DISPLAY_DEVICE_MIRRORING_DRIVER != 0
            {
                continue;
            }
            let desc = String::from_utf16_lossy(&dd.DeviceString);
            let name = String::from_utf16_lossy(&dd.DeviceName);
            let name = name.trim_end_matches(char::from(0)).to_owned();
            if !name.is_empty() {
                displays.push((name, desc));
            }
        }
        displays
    }

    /// 枚举 `\\\\.\\DISPLAYn` 里由 Zako 适配器提供的显示设备。
    fn zako_display_names() -> Vec<String> {
        active_displays()
            .into_iter()
            .filter(|(_, desc)| desc.to_lowercase().contains(DEVICE_DESC_LOWER))
            .map(|(name, _)| name)
            .collect()
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(Some(0)).collect()
    }

    fn current_mode(name: &str) -> Option<DEVMODEW> {
        let name = wide(name);
        let mut dm: DEVMODEW = unsafe { std::mem::zeroed() };
        dm.dmSize = std::mem::size_of::<DEVMODEW>() as _;
        let ok = unsafe { EnumDisplaySettingsW(name.as_ptr(), ENUM_CURRENT_SETTINGS, &mut dm) };
        if ok == FALSE {
            None
        } else {
            Some(dm)
        }
    }

    fn origin_of(name: &str) -> Option<(i32, i32)> {
        let dm = current_mode(name)?;
        Some(unsafe {
            let pos = dm.u1.s2().dmPosition;
            (pos.x, pos.y)
        })
    }

    /// 当前主显示器（桌面原点 0,0），排除即将成为主屏的那块虚拟显示器。
    fn primary_display_excluding(exclude: &str) -> Option<String> {
        for (name, desc) in active_displays() {
            if same_display(&name, exclude) || desc.to_lowercase().contains(DEVICE_DESC_LOWER) {
                continue;
            }
            if origin_of(&name) == Some((0, 0)) {
                return Some(name);
            }
        }
        None
    }

    /// 把目标显示器移到原点并设为主屏，其他显示器按偏移量平移避免重叠。
    /// Windows 24H2 起必须先更新虚拟显示器、再移动其他显示器，最后统一应用。
    fn apply_primary(name: &str, reposition_others: bool) -> Result<(), String> {
        let mut dm = current_mode(name).ok_or_else(|| "无法读取显示器模式".to_owned())?;
        let (offx, offy) = unsafe {
            let pos = dm.u1.s2().dmPosition;
            (pos.x, pos.y)
        };
        unsafe {
            let pos = dm.u1.s2_mut();
            pos.dmPosition.x = 0;
            pos.dmPosition.y = 0;
        }
        dm.dmFields |= DM_POSITION;
        let flags = CDS_UPDATEREGISTRY | CDS_NORESET;
        let name_wide = wide(name);
        let rc = unsafe {
            ChangeDisplaySettingsExW(
                name_wide.as_ptr(),
                &mut dm,
                std::ptr::null_mut(),
                flags | CDS_SET_PRIMARY,
                std::ptr::null_mut(),
            )
        };
        if rc != DISP_CHANGE_SUCCESSFUL {
            return Err(format!(
                "ChangeDisplaySettingsExW(CDS_SET_PRIMARY) 返回 {rc}: {}",
                std::io::Error::last_os_error()
            ));
        }

        for (other, _) in active_displays() {
            if !reposition_others || same_display(&other, name) {
                continue;
            }
            let Some(mut other_dm) = current_mode(&other) else {
                continue;
            };
            unsafe {
                let pos = other_dm.u1.s2_mut();
                pos.dmPosition.x -= offx;
                pos.dmPosition.y -= offy;
            }
            other_dm.dmFields |= DM_POSITION;
            let other_wide = wide(&other);
            let rc = unsafe {
                ChangeDisplaySettingsExW(
                    other_wide.as_ptr(),
                    &mut other_dm,
                    std::ptr::null_mut(),
                    flags,
                    std::ptr::null_mut(),
                )
            };
            if rc != DISP_CHANGE_SUCCESSFUL {
                log::warn!("ZakoVDD: move display '{other}' failed: rc={rc}");
            }
        }

        let rc = unsafe {
            ChangeDisplaySettingsExW(
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                CDS_UPDATEREGISTRY,
                std::ptr::null_mut(),
            )
        };
        if rc != DISP_CHANGE_SUCCESSFUL {
            return Err(format!(
                "应用显示拓扑失败 rc={rc}: {}",
                std::io::Error::last_os_error()
            ));
        }
        Ok(())
    }

    /// 让虚拟显示器成为主屏，游戏才会渲染到这块屏上。
    fn take_primary(name: &str) -> bool {
        if origin_of(name) == Some((0, 0)) {
            return false;
        }
        if let Some(prev) = primary_display_excluding(name) {
            if let Ok(mut backup) = PRIMARY_BACKUP.lock() {
                if backup.is_none() {
                    *backup = Some(prev);
                }
            }
        }
        match apply_primary(name, true) {
            Ok(()) => {
                log::info!("ZakoVDD: virtual display '{name}' is now primary");
                true
            }
            Err(err) => {
                log::warn!("ZakoVDD: failed to set virtual display primary: {err}");
                false
            }
        }
    }

    fn restore_primary() {
        let previous = PRIMARY_BACKUP
            .lock()
            .ok()
            .and_then(|mut backup| backup.take());
        if let Some(previous) = previous {
            match apply_primary(&previous, false) {
                Ok(()) => log::info!("ZakoVDD: primary display restored to '{previous}'"),
                Err(err) => log::warn!("ZakoVDD: restore primary display failed: {err}"),
            }
        }
        normalize_single_display();
    }

    /// 虚拟显示器销毁后只剩一块屏时，确保它回到桌面原点，避免留下偏移。
    fn normalize_single_display() {
        let displays = active_displays();
        if displays.len() != 1 {
            return;
        }
        let name = displays[0].0.clone();
        if origin_of(&name) == Some((0, 0)) {
            return;
        }
        match apply_primary(&name, false) {
            Ok(()) => log::info!("ZakoVDD: single display '{name}' reset to origin"),
            Err(err) => log::warn!("ZakoVDD: reset single display failed: {err}"),
        }
    }

    fn same_display(a: &str, b: &str) -> bool {
        let norm = |s: &str| {
            s.trim()
                .trim_end_matches(char::from(0))
                .trim_start_matches(r"\\.\")
                .to_lowercase()
        };
        norm(a) == norm(b)
    }

    /// 设备节点状态。设置页的概率查询走这里而不是 IOCTL：
    /// 控制接口的 DACL 只允许 SYSTEM/Administrators，普通用户打开会被拒绝，
    /// 频繁打开还会把 IDD 适配器从 D0 唤醒。
    fn device_present_ok() -> bool {
        use winapi::{
            shared::{
                devguid::GUID_DEVCLASS_DISPLAY,
                ntdef::ULONG,
            },
            um::{
                cfgmgr32::{CM_Get_DevNode_Status, CR_SUCCESS},
                cguid::GUID_NULL,
                setupapi::{
                    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInfo, SetupDiGetClassDevsW,
                    SetupDiGetDeviceRegistryPropertyW, SP_DEVINFO_DATA,
                },
            },
        };
        const DIGCF_PRESENT: DWORD = 0x0000_0002;
        const SPDRP_DEVICEDESC: DWORD = 0x0000_0000;
        const INVALID_HANDLE_VALUE: winapi::shared::ntdef::HANDLE = -1isize as _;

        let set = unsafe {
            SetupDiGetClassDevsW(
                &GUID_DEVCLASS_DISPLAY,
                std::ptr::null(),
                std::ptr::null_mut(),
                DIGCF_PRESENT,
            )
        };
        if set == INVALID_HANDLE_VALUE {
            return false;
        }
        let mut found = false;
        let mut index = 0;
        let mut info = SP_DEVINFO_DATA {
            cbSize: std::mem::size_of::<SP_DEVINFO_DATA>() as u32,
            ClassGuid: GUID_NULL,
            DevInst: 0,
            Reserved: 0,
        };
        loop {
            let ok = unsafe { SetupDiEnumDeviceInfo(set, index, &mut info) };
            if ok == FALSE {
                break;
            }
            index += 1;
            let mut buffer = [0u16; 256];
            let ok = unsafe {
                SetupDiGetDeviceRegistryPropertyW(
                    set,
                    &mut info,
                    SPDRP_DEVICEDESC,
                    std::ptr::null_mut(),
                    buffer.as_mut_ptr() as _,
                    (buffer.len() * 2) as _,
                    std::ptr::null_mut(),
                )
            };
            if ok == FALSE {
                continue;
            }
            let desc = String::from_utf16_lossy(&buffer)
                .trim_end_matches(char::from(0))
                .to_lowercase();
            if !desc.contains(DEVICE_DESC_LOWER) {
                continue;
            }
            let mut status: ULONG = 0;
            let mut problem: ULONG = 0;
            let ret = unsafe { CM_Get_DevNode_Status(&mut status, &mut problem, info.DevInst, 0) };
            if ret == CR_SUCCESS && problem == 0 {
                found = true;
                break;
            }
        }
        unsafe { SetupDiDestroyDeviceInfoList(set) };
        found
    }

    /// 是否存在 `Root\ZakoVDD` 的设备节点（不论当前是否正常启动）。
    /// 全新机器上驱动包只是进了驱动库、并没有设备节点，需要单独创建；
    /// 已经有节点（例如驱动损坏待修复）时不能再建，否则会出现两块重复的适配器。
    fn zako_device_node_exists() -> bool {
        use winapi::{
            shared::{
                devguid::GUID_DEVCLASS_DISPLAY,
                minwindef::DWORD,
            },
            um::{
                cguid::GUID_NULL,
                setupapi::{
                    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInfo, SetupDiGetClassDevsW,
                    SetupDiGetDeviceRegistryPropertyW, SP_DEVINFO_DATA,
                },
            },
        };
        const SPDRP_HARDWAREID: DWORD = 0x0000_0001;
        const INVALID_HANDLE_VALUE: winapi::shared::ntdef::HANDLE = -1isize as _;

        let set = unsafe {
            SetupDiGetClassDevsW(
                &GUID_DEVCLASS_DISPLAY,
                std::ptr::null(),
                std::ptr::null_mut(),
                0,
            )
        };
        if set == INVALID_HANDLE_VALUE {
            return false;
        }
        let mut found = false;
        let mut index = 0;
        let mut info = SP_DEVINFO_DATA {
            cbSize: std::mem::size_of::<SP_DEVINFO_DATA>() as u32,
            ClassGuid: GUID_NULL,
            DevInst: 0,
            Reserved: 0,
        };
        loop {
            if unsafe { SetupDiEnumDeviceInfo(set, index, &mut info) } == FALSE {
                break;
            }
            index += 1;
            let mut buffer = [0u16; 512];
            let ok = unsafe {
                SetupDiGetDeviceRegistryPropertyW(
                    set,
                    &mut info,
                    SPDRP_HARDWAREID,
                    std::ptr::null_mut(),
                    buffer.as_mut_ptr() as _,
                    (buffer.len() * 2) as _,
                    std::ptr::null_mut(),
                )
            };
            if ok == FALSE {
                continue;
            }
            let hwid = String::from_utf16_lossy(&buffer).to_lowercase();
            if hwid.contains(&HARDWARE_ID.to_lowercase()) {
                found = true;
                break;
            }
        }
        unsafe { SetupDiDestroyDeviceInfoList(set) };
        found
    }

    fn probe() -> Probe {
        let version = registry_driver_version();
        let names = zako_display_names();
        let installed = version.is_some() || !names.is_empty();
        Probe {
            installed,
            version: version.unwrap_or_default(),
            available: installed && device_present_ok(),
        }
    }

    /// 驱动版本形如 `100.0.18.2`，界面只显示语义化的 `0.18.2`。
    fn short_version(version: &str) -> String {
        let parts: Vec<&str> = version.split('.').collect();
        if parts.len() >= 4 {
            parts[parts.len() - 3..].join(".")
        } else {
            version.to_owned()
        }
    }

    fn send_command(command: &str) -> Result<(), String> {
        let mut bytes: Vec<u8> = command
            .encode_utf16()
            .flat_map(|unit| unit.to_le_bytes())
            .collect();
        bytes.extend_from_slice(&[0, 0]);
        unsafe {
            crate::platform::win_device::device_io_control(
                &CONTROL_GUID,
                IOCTL_VDD_COMMAND,
                &bytes,
                0,
            )
        }
        .map(|_| ())
        .map_err(|err| format!("虚拟显示控制命令 `{command}` 失败：{err}"))
    }

    fn build_setmodes(width: u32, height: u32, refresh_hz: u32) -> String {
        let mut modes: Vec<(u32, u32, u32)> = vec![(width, height, refresh_hz)];
        for (w, h) in [
            (1280, 720),
            (1600, 900),
            (1920, 1080),
            (2560, 1440),
            (3840, 2160),
        ] {
            if w != width || h != height {
                modes.push((w, h, 60));
            }
        }
        for hz in [60u32, 90, 120, 144, 165, 240] {
            if hz != refresh_hz && modes.len() < MAX_MODES {
                modes.push((width, height, hz));
            }
        }
        let body = modes
            .iter()
            .map(|(w, h, hz)| format!("{w}x{h}x{hz}"))
            .collect::<Vec<_>>()
            .join(",");
        format!("SETMODES {body}")
    }

    /// 只更新驱动的模式表（不建屏、不切模式）。设置页改分辨率时先调它，
    /// 再让 `display_output::set_display_mode` 把 Windows 切到新档位。
    pub fn update_modes(width: u32, height: u32, refresh_hz: u32) -> Result<(), String> {
        let probe = probe();
        if !probe.installed {
            return Err("未安装基地虚拟显示驱动".to_owned());
        }
        if !probe.available {
            return Err("基地虚拟显示驱动未运行".to_owned());
        }
        send_command(&build_setmodes(width, height, refresh_hz))
    }

    /// 确保存在一块虚拟显示器，并把它的模式表更新为 `width x height`。
    /// 返回 (显示索引, 显示名 `\\.\DISPLAYn`)。不改变桌面拓扑，
    /// 主屏/独占由 `display_output` 按设置决定。
    pub fn ensure_display_mode(
        width: u32,
        height: u32,
        refresh_hz: u32,
    ) -> Result<(usize, String), String> {
        let probe = probe();
        if !probe.installed {
            return Err("未安装基地虚拟显示驱动".to_owned());
        }
        if !probe.available {
            return Err("基地虚拟显示驱动未运行".to_owned());
        }

        send_command(&build_setmodes(width, height, refresh_hz))?;

        let mut names = zako_display_names();
        if names.is_empty() {
            log::info!(
                "ZakoVDD: creating virtual display {}x{}@{}Hz",
                width,
                height,
                refresh_hz
            );
            send_command("CREATEMONITOR")?;
            CREATED.store(true, Ordering::SeqCst);
            let _ = std::fs::create_dir_all(job_dir());
            if let Err(err) = std::fs::write(marker_path(), b"1") {
                log::warn!("ZakoVDD: failed to write active marker: {err}");
            }
            for round in 0..70 {
                std::thread::sleep(Duration::from_millis(150));
                names = zako_display_names();
                if !names.is_empty() {
                    break;
                }
                // 驱动那边已经把显示器建好了，Windows 却可能把它标成「已连接、未挂到
                // 桌面」——桌面拓扑里残留的无效路径会这样。此时再等也不会自己出现，
                // 必须强制套用一次扩展拓扑，把挂起的那块屏接进桌面。
                if round == 8 {
                    crate::display_output::attach_pending_displays();
                }
            }
        }
        let name = names
            .into_iter()
            .next()
            .ok_or_else(|| "虚拟显示器创建后未出现在显示列表中".to_owned())?;

        // 驱动已经把模式表带上了目标尺寸和刷新率，但 Windows 选模式时不看刷新率：
        // `platform::change_resolution` 只写宽高，90/120Hz 永远落到 60Hz。这里必须
        // 把 `dmDisplayFrequency` 一起交给 ChangeDisplaySettingsExW 才会真正切过去。
        let applied = match crate::display_output::set_display_mode(&name, width, height, refresh_hz)
        {
            Ok(mode) => mode,
            Err(err) => {
                log::warn!(
                    "ZakoVDD: failed to select mode {width}x{height}@{refresh_hz} on {name}: {err}"
                );
                (width, height, refresh_hz)
            }
        };

        // 让显示服务立刻重读一次列表：`SYNC_DISPLAYS` 里存的是登录那一刻的快照，
        // 不刷新的话控制端手里的显示器数还是 1（切不到虚拟屏，也切不回物理屏），
        // 服务端也会因为「下标 >= 显示器数」拒绝把画面切到虚拟屏。
        crate::server::display_service::check_displays_changed().ok();

        let index = wait_for_display_index(&name)?;
        log::info!(
            "ZakoVDD: virtual display ready name={name} index={index} mode={}x{}@{} (asked {}x{}@{})",
            applied.0,
            applied.1,
            applied.2,
            width,
            height,
            refresh_hz
        );
        Ok((index, name))
    }

    /// 创建/复用虚拟显示器并设为唯一主屏（诊断命令行与旧调用点用）。
    pub fn ensure_display(width: u32, height: u32, refresh_hz: u32) -> Result<(usize, String), String> {
        let (index, name) = ensure_display_mode(width, height, refresh_hz)?;
        take_primary(&name);
        Ok((display_index(&name).unwrap_or(index), name))
    }

    /// 当前虚拟显示器的设备名（`\\.\DISPLAYn`）。
    pub fn virtual_display_name() -> Option<String> {
        zako_display_names().into_iter().next()
    }

    /// 实时查一次显示列表里的下标，显示器被开关后索引会变。
    pub fn display_index(name: &str) -> Option<usize> {
        let synced = crate::server::display_service::get_sync_displays();
        if let Some(index) = synced
            .iter()
            .position(|display| same_display(&display.name, name))
        {
            return Some(index);
        }
        crate::server::display_service::try_get_displays()
            .ok()
            .and_then(|displays| {
                displays
                    .iter()
                    .position(|display| same_display(&display.name(), name))
            })
    }

    fn wait_for_display_index(name: &str) -> Result<usize, String> {
        let started = std::time::Instant::now();
        let mut fresh_index = None;
        let mut round = 0u32;
        while started.elapsed() < Duration::from_secs(12) {
            // 期间偶尔重读一次同步列表：刚建好的屏在这几百毫秒里会反复被系统改写，
            // 只靠自己枚举的实时下标会和控制端手里的列表对不上。
            if round % 3 == 0 {
                let _ = crate::server::display_service::check_displays_changed();
            }
            round += 1;
            let synced = crate::server::display_service::get_sync_displays();
            if let Some(index) = synced
                .iter()
                .position(|display| same_display(&display.name, name))
            {
                return Ok(index);
            }
            if fresh_index.is_none() {
                fresh_index = crate::server::display_service::try_get_displays()
                    .ok()
                    .and_then(|displays| {
                        displays
                            .iter()
                            .position(|display| same_display(&display.name(), name))
                    });
            }
            // 诊断命令行没有显示服务，同步列表永远是空的，直接用实时列表的下标。
            if synced.is_empty() {
                if let Some(index) = fresh_index {
                    return Ok(index);
                }
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        fresh_index.ok_or_else(|| "虚拟显示器未同步到显示列表".to_owned())
    }

    /// 把控制端屏幕分辨率换算成虚拟显示器模式。
    ///
    /// 控制端报上来的已经是它面板的真实像素（手机端内部乘过 DPI 了），这里 1:1
    /// 使用，不再放大一倍：放大只是让编码和解码多烧一倍像素，画面还要缩回去。
    pub fn mobile_mode(width: usize, height: usize) -> Option<(u32, u32)> {
        if width == 0 || height == 0 {
            return None;
        }
        // 驱动与 Windows 都只接受偶数尺寸，奇数会让模式被拒。
        let (w, h) = (width as u32 & !1, height as u32 & !1);
        if w < 640 || h < 480 || w > 4096 || h > 4096 {
            return None;
        }
        Some((w, h))
    }

    /// 诊断用：无论标记文件是否存在都发送销毁命令。
    pub fn destroy_display_force() {
        CREATED.store(false, Ordering::SeqCst);
        restore_primary();
        match send_command("DESTROYMONITOR") {
            Ok(()) => log::info!("ZakoVDD: virtual display destroyed (forced)"),
            Err(err) => log::warn!("ZakoVDD: forced destroy failed: {err}"),
        }
        let _ = std::fs::remove_file(marker_path());
        std::thread::sleep(Duration::from_millis(400));
        normalize_single_display();
        // 销毁后必须重建拓扑，否则残留的无效路径会让之后所有模式修改返回 -1。
        crate::display_output::rebuild_topology();
    }

    pub fn is_zako_display(name: &str) -> bool {
        zako_display_names()
            .iter()
            .any(|candidate| same_display(candidate, name))
    }

    /// 会话结束：销毁本进程创建的虚拟显示器，桌面回到物理屏。
    pub fn release_user() {
        destroy_display();
    }

    pub fn destroy_display() {
        let created = CREATED.swap(false, Ordering::SeqCst);
        let marked = marker_path().exists();
        if !created && !marked {
            return;
        }
        restore_primary();
        match send_command("DESTROYMONITOR") {
            Ok(()) => log::info!("ZakoVDD: virtual display destroyed"),
            Err(err) => log::warn!("ZakoVDD: destroy failed: {err}"),
        }
        let _ = std::fs::remove_file(marker_path());
        std::thread::sleep(Duration::from_millis(400));
        normalize_single_display();
        // 销毁后必须重建拓扑，否则残留的无效路径会让之后所有模式修改返回 -1。
        crate::display_output::rebuild_topology();
    }

    // ---------- 设置页状态与操作 ----------

    fn collect_status() -> StatusOut {
        let probe = probe();
        let latest = load_latest_cache();
        let job = job_snapshot();
        let up_to_date = if latest.version.is_empty() || probe.version.is_empty() {
            false
        } else {
            !version_newer(&latest.version, &probe.version)
        };
        StatusOut {
            installed: probe.installed,
            version: short_version(&probe.version),
            latest: latest.version,
            up_to_date,
            available: probe.available,
            busy: job.busy,
            ok: job.ok,
            action: job.action,
            stage: job.stage,
            message: job.message,
            updated_at: job.updated_at,
        }
    }

    pub fn status_json() -> String {
        serde_json::to_string(&collect_status()).unwrap_or_default()
    }

    fn ok_json(message: &str) -> String {
        serde_json::json!({ "ok": true, "message": message }).to_string()
    }

    fn err_json(message: &str) -> String {
        serde_json::json!({ "ok": false, "message": message }).to_string()
    }

    pub fn start(action: &str) -> String {
        let action = action.trim().to_lowercase();
        if !matches!(action.as_str(), "check" | "update" | "repair" | "uninstall") {
            return err_json("未知操作");
        }
        if BUSY.swap(true, Ordering::SeqCst) {
            return err_json("正在处理中，请稍候");
        }

        let needs_admin = action != "check";
        if !needs_admin || crate::platform::is_elevated(None).unwrap_or(false) {
            let action = action.to_owned();
            std::thread::spawn(move || {
                run_job(&action);
                BUSY.store(false, Ordering::SeqCst);
            });
            return ok_json("已开始");
        }

        BUSY.store(false, Ordering::SeqCst);
        let pending = JobState {
            busy: true,
            ok: true,
            action: action.clone(),
            stage: "elevating".to_owned(),
            message: "正在请求管理员权限，请在弹出的窗口中确认".to_owned(),
            updated_at: now_ts(),
        };
        if let Ok(mut job) = JOB.lock() {
            *job = pending.clone();
        }
        persist_job(&pending);

        match elevate_self(&action) {
            Ok(()) => ok_json("已请求管理员权限"),
            Err(err) => {
                finish_job(false, "failed", &format!("无法请求管理员权限：{err}"));
                err_json(&format!("无法请求管理员权限：{err}"))
            }
        }
    }

    fn elevate_self(action: &str) -> Result<(), String> {
        let exe = std::env::current_exe().map_err(|err| err.to_string())?;
        let arg = format!("--zako-action={action}");
        let launched = crate::platform::windows::run_uac(&exe.to_string_lossy(), &arg)
            .map_err(|err| err.to_string())?;
        if launched {
            Ok(())
        } else {
            Err("权限请求被拒绝".to_owned())
        }
    }

    /// 由提权后的 `--zako-action=` 入口调用。
    pub fn run_cli_action(action: &str) {
        run_job(action.trim());
    }

    fn run_job(action: &str) {
        log::info!("ZakoVDD: job start: {action}");
        if let Ok(mut job) = JOB.lock() {
            job.action = action.to_owned();
            job.updated_at = now_ts();
        }
        let result = match action {
            "uninstall" => uninstall_driver(),
            "check" => check_latest(),
            _ => install_latest(),
        };
        match result {
            Ok(message) => {
                log::info!("ZakoVDD: {message}");
                finish_job(true, "done", &message);
            }
            Err(err) => {
                log::error!("ZakoVDD: {err}");
                finish_job(false, "failed", &err);
            }
        }
    }

    fn run_cmd(exe: &str, args: &[&str], timeout: Duration) -> Result<(i32, String), String> {
        use std::os::windows::process::CommandExt;
        let mut child = Command::new(exe)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|err| format!("无法启动 {exe}: {err}"))?;
        let started = std::time::Instant::now();
        loop {
            match child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) if started.elapsed() > timeout => {
                    let _ = child.kill();
                    return Err(format!("{exe} 执行超时"));
                }
                Ok(None) => std::thread::sleep(Duration::from_millis(200)),
                Err(err) => return Err(format!("{exe} 执行失败: {err}")),
            }
        }
        let output = child
            .wait_with_output()
            .map_err(|err| format!("{exe} 输出读取失败: {err}"))?;
        let text = String::from_utf8_lossy(&output.stdout).to_string()
            + &String::from_utf8_lossy(&output.stderr);
        Ok((output.status.code().unwrap_or(-1), text.trim().to_owned()))
    }

    fn wait_until(mut predicate: impl FnMut() -> bool, timeout: Duration) -> bool {
        let started = std::time::Instant::now();
        loop {
            if predicate() {
                return true;
            }
            if started.elapsed() > timeout {
                return false;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    }

    fn system_proxy_url() -> Option<String> {
        for key in ["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy"] {
            if let Ok(value) = std::env::var(key) {
                let value = value.trim();
                if !value.is_empty() {
                    return Some(normalize_proxy(value));
                }
            }
        }
        use winreg::{
            enums::{HKEY_CURRENT_USER, KEY_READ},
            RegKey,
        };
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let key = hkcu
            .open_subkey_with_flags(
                r"Software\Microsoft\Windows\CurrentVersion\Internet Settings",
                KEY_READ,
            )
            .ok()?;
        let enabled: u32 = key.get_value("ProxyEnable").unwrap_or(0);
        if enabled == 0 {
            return None;
        }
        let server: String = key.get_value("ProxyServer").ok()?;
        let server = server.trim();
        if server.is_empty() {
            return None;
        }
        let picked = if let Some(pos) = server.find("https=") {
            server[pos + 6..].split(';').next().unwrap_or("")
        } else if let Some(pos) = server.find("http=") {
            server[pos + 5..].split(';').next().unwrap_or("")
        } else {
            server
        };
        let picked = picked.trim();
        if picked.is_empty() {
            None
        } else {
            Some(normalize_proxy(picked))
        }
    }

    fn normalize_proxy(value: &str) -> String {
        if value.contains("://") {
            value.to_owned()
        } else {
            format!("http://{value}")
        }
    }

    fn build_client(use_proxy: bool) -> Result<reqwest::blocking::Client, String> {
        let mut builder = reqwest::blocking::Client::builder()
            .user_agent("KgdDesk-VddUpdater")
            .connect_timeout(Duration::from_secs(20))
            .timeout(Duration::from_secs(600));
        if use_proxy {
            if let Some(proxy_url) = system_proxy_url() {
                match reqwest::Proxy::all(&proxy_url) {
                    Ok(proxy) => builder = builder.proxy(proxy),
                    Err(err) => log::warn!("ZakoVDD: ignoring invalid proxy {proxy_url}: {err}"),
                }
            }
        } else {
            builder = builder.no_proxy();
        }
        builder.build().map_err(|err| err.to_string())
    }

    fn fetch_release() -> Result<Latest, String> {
        let mut last_error = String::new();
        for use_proxy in [true, false] {
            let client = match build_client(use_proxy) {
                Ok(client) => client,
                Err(err) => {
                    last_error = err;
                    continue;
                }
            };
            match fetch_release_with(&client) {
                Ok(release) => return Ok(release),
                Err(err) => last_error = err,
            }
        }
        Err(format!("无法获取驱动最新版本：{last_error}"))
    }

    fn fetch_release_with(client: &reqwest::blocking::Client) -> Result<Latest, String> {
        if let Ok(resp) = client.get(GITHUB_API).send() {
            if resp.status().is_success() {
                if let Ok(json) = resp.json::<serde_json::Value>() {
                    let version = json["tag_name"].as_str().unwrap_or_default().to_owned();
                    if let Some(assets) = json["assets"].as_array() {
                        for asset in assets {
                            let name = asset["name"].as_str().unwrap_or_default();
                            let url = asset["browser_download_url"].as_str().unwrap_or_default();
                            if name.eq_ignore_ascii_case(ASSET_NAME) && trusted_download_url(url) {
                                return Ok(Latest {
                                    version: version
                                        .trim_start_matches('v')
                                        .to_owned(),
                                    url: url.to_owned(),
                                    size: asset["size"].as_u64().unwrap_or(0),
                                    fetched_at: now_ts(),
                                });
                            }
                        }
                    }
                }
            }
        }
        // API 在共享出口 IP 上容易被限流，退回到 release 页面解析。
        let resp = client
            .get(GITHUB_LATEST)
            .send()
            .map_err(|err| err.to_string())?;
        if !resp.status().is_success() {
            return Err(format!("GitHub 返回 {}", resp.status()));
        }
        let tag = resp
            .url()
            .path_segments()
            .and_then(|mut seg| seg.next_back())
            .unwrap_or_default()
            .to_owned();
        let assets_url =
            format!("https://github.com/qiin2333/zako-vdd/releases/expanded_assets/{tag}");
        let html = client
            .get(&assets_url)
            .send()
            .and_then(|resp| resp.text())
            .map_err(|err| err.to_string())?;
        for chunk in html.split("href=\"") {
            let href = chunk.split('"').next().unwrap_or_default();
            if href.contains(DOWNLOAD_PATH) && href.to_lowercase().ends_with(ASSET_NAME) {
                let url = if href.starts_with("http") {
                    href.to_owned()
                } else {
                    format!("{GITHUB_REPO}{href}")
                };
                if !trusted_download_url(&url) {
                    continue;
                }
                return Ok(Latest {
                    version: tag.trim_start_matches('v').to_owned(),
                    url,
                    size: 0,
                    fetched_at: now_ts(),
                });
            }
        }
        Err("未找到可下载的驱动包".to_owned())
    }

    fn trusted_download_url(url: &str) -> bool {
        url.starts_with("https://github.com/") && url.contains(DOWNLOAD_PATH)
    }

    fn check_latest() -> Result<String, String> {
        set_stage("checking", "正在检查驱动最新版本…");
        let latest = fetch_release()?;
        store_latest(&latest);
        let probe = probe();
        if !probe.installed {
            Ok(format!(
                "未安装基地虚拟显示驱动，最新版本 {}",
                latest.version
            ))
        } else if version_newer(&latest.version, &probe.version) {
            Ok(format!(
                "已安装 {}，有新版本 {} 可更新",
                short_version(&probe.version),
                latest.version
            ))
        } else {
            Ok(format!(
                "已安装 {}，已是最新版本",
                short_version(&probe.version)
            ))
        }
    }

    fn format_mb(bytes: u64) -> String {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    }

    fn download(url: &str, dest: &Path, size: u64, version: &str) -> Result<(), String> {
        let mut last_error = String::new();
        for use_proxy in [true, false] {
            let client = match build_client(use_proxy) {
                Ok(client) => client,
                Err(err) => {
                    last_error = err;
                    continue;
                }
            };
            match download_with(&client, url, dest, size, version) {
                Ok(()) => return Ok(()),
                Err(err) => last_error = err,
            }
        }
        Err(format!("下载驱动包失败：{last_error}"))
    }

    fn download_with(
        client: &reqwest::blocking::Client,
        url: &str,
        dest: &Path,
        size: u64,
        version: &str,
    ) -> Result<(), String> {
        let mut resp = client.get(url).send().map_err(|err| err.to_string())?;
        if !resp.status().is_success() {
            return Err(format!("HTTP {}", resp.status()));
        }
        let total = resp.content_length().unwrap_or(size);
        let mut file =
            std::fs::File::create(dest).map_err(|err| format!("无法创建驱动包文件: {err}"))?;
        let mut buffer = vec![0u8; 128 * 1024];
        let mut done: u64 = 0;
        let mut reported: u64 = 0;
        loop {
            let read = resp.read(&mut buffer).map_err(|err| err.to_string())?;
            if read == 0 {
                break;
            }
            file.write_all(&buffer[..read])
                .map_err(|err| format!("写入驱动包失败: {err}"))?;
            done += read as u64;
            if done - reported >= 262_144 {
                reported = done;
                let progress = if total > 0 {
                    format!(
                        "正在下载驱动 {version}（{} / {}）",
                        format_mb(done),
                        format_mb(total)
                    )
                } else {
                    format!("正在下载驱动 {version}（{}）", format_mb(done))
                };
                set_stage("downloading", &progress);
            }
        }
        if total > 0 && done != total {
            let _ = std::fs::remove_file(dest);
            return Err(format!("驱动包下载不完整（{done}/{total} 字节）"));
        }
        if done < 65_536 {
            let _ = std::fs::remove_file(dest);
            return Err("下载到的驱动包异常（文件过小）".to_owned());
        }
        Ok(())
    }

    fn extract_zip(zip: &Path, dest: &Path) -> Result<(), String> {
        let _ = std::fs::create_dir_all(dest);
        let script = format!(
            "Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force",
            zip.display(),
            dest.display()
        );
        let (code, out) = run_cmd(
            "powershell.exe",
            &[
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                &script,
            ],
            Duration::from_secs(180),
        )?;
        if code != 0 {
            return Err(format!("解压驱动包失败（{code}）：{out}"));
        }
        Ok(())
    }

    fn install_latest() -> Result<String, String> {
        set_stage("checking", "正在获取驱动最新版本…");
        let latest = fetch_release()?;
        if latest.url.is_empty() {
            return Err("驱动下载地址为空".to_owned());
        }
        let previous = probe();
        if previous.installed
            && !version_newer(&latest.version, &previous.version)
            && previous.available
        {
            store_latest(&latest);
            return Ok(format!(
                "基地虚拟显示驱动 {} 已安装且运行正常，无需修复",
                short_version(&previous.version)
            ));
        }

        let work = job_dir().join("zako-vdd");
        std::fs::create_dir_all(&work).map_err(|err| format!("无法创建目录: {err}"))?;
        let zip = work.join(format!("zakovdd-{}.zip", latest.version));
        set_stage("downloading", &format!("正在下载驱动 {}…", latest.version));
        download(&latest.url, &zip, latest.size, &latest.version)?;
        store_latest(&latest);

        set_stage("extracting", "正在解压驱动包…");
        let pkg = work.join(latest.version.replace(['/', '\\'], "_"));
        let _ = std::fs::remove_dir_all(&pkg);
        extract_zip(&zip, &pkg)?;

        let inf = pkg.join(INF_NAME);
        if !inf.exists() {
            return Err("驱动包内缺少 ZakoVDD.inf".to_owned());
        }
        let inf = inf.to_string_lossy().to_string();
        let cert = pkg.join(CERT_NAME);
        if cert.exists() {
            set_stage("cert", "正在安装驱动证书…");
            let cert = cert.to_string_lossy().to_string();
            for store in ["Root", "TrustedPublisher"] {
                if let Ok((code, out)) = run_cmd(
                    "certutil.exe",
                    &["-addstore", "-f", store, cert.as_str()],
                    Duration::from_secs(60),
                ) {
                    if code != 0 {
                        log::warn!("ZakoVDD: certutil {store} returned {code}: {out}");
                    }
                }
            }
        }

        set_stage("installing", "正在安装驱动…");
        let mut notes: Vec<String> = Vec::new();
        match run_cmd(
            "pnputil.exe",
            &["/add-driver", inf.as_str(), "/install"],
            Duration::from_secs(300),
        ) {
            Ok((code, out)) => {
                // 0 = 成功，3010 = 需要重启，259 = 已经存在。
                if code != 0 && code != 3010 && code != 259 {
                    log::warn!("ZakoVDD: pnputil add-driver returned {code}: {out}");
                    notes.push(format!("安装驱动包失败（pnputil {code}）：{}", clip(&out)));
                }
            }
            Err(err) => {
                log::warn!("ZakoVDD: pnputil add-driver failed: {err}");
                notes.push(format!("安装驱动包失败：{err}"));
            }
        }

        // 注意：`probe().installed` 只反映「有没有设备绑定了这块驱动」。
        // 全新机器的 pnputil 只是把驱动包加进驱动库，并不会创建 Root 枚举设备节点，
        // 这时 installed 仍然是 false —— 所以这里要按「还没有可用的设备节点」来判断，
        // 否则创建适配器这一步会被跳过，校验必然失败（老版本装不上的原因）。
        let after_add = probe();
        if !after_add.available && !zako_device_node_exists() {
            let mut reboot_required = false;
            set_stage("installing", "正在创建虚拟显示适配器…");
            if let Err(err) = unsafe {
                crate::platform::win_device::install_driver(
                    inf.as_str(),
                    HARDWARE_ID,
                    &mut reboot_required,
                )
            } {
                let text = err.to_string();
                if !text.contains("already") && !text.contains("已存在") {
                    log::warn!("ZakoVDD: create device failed: {text}");
                    notes.push(format!("创建虚拟显示适配器失败：{text}"));
                }
            }
        }

        set_stage("verifying", "正在校验驱动状态…");
        let installed = wait_until(|| probe().installed, Duration::from_secs(60));
        if !installed {
            let detail = if notes.is_empty() {
                String::new()
            } else {
                format!("（{}）", notes.join("；"))
            };
            return Err(format!(
                "驱动安装未完成{detail}，请重启系统后重试；若仍失败，请确认系统为 Windows 10 22H2 及以上，并以管理员身份重试"
            ));
        }
        let available = wait_until(|| probe().available, Duration::from_secs(60));
        if !available {
            let detail = if notes.is_empty() {
                String::new()
            } else {
                format!("（{}）", notes.join("；"))
            };
            return Err(format!(
                "基地虚拟显示驱动 {} 已安装，但控制接口尚未就绪{detail}，请重启系统后重试",
                latest.version
            ));
        }
        let current = probe().version;
        if version_newer(&latest.version, &short_version(&current)) {
            return Err(format!(
                "当前生效的仍是旧版本 {}（最新 {}），请重启系统后再更新一次",
                short_version(&current),
                latest.version
            ));
        }
        Ok(format!("基地虚拟显示驱动 {} 安装完成", latest.version))
    }

    /// 取命令行输出的首个非空行并截断，避免把整段 pnputil 输出塞进界面提示。
    fn clip(text: &str) -> String {
        let line = text
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty())
            .unwrap_or_default();
        let mut out: String = line.chars().take(120).collect();
        if line.chars().count() > 120 {
            out.push('…');
        }
        out
    }

    /// 从 `pnputil /enum-drivers` 的输出里找 `zakovdd.inf` 对应的发布名（`oemNN.inf`）。
    /// 注册表里的 DriverInfFiles 在刚安装完、尚未重启时可能还查不到，命令行输出更可靠。
    fn published_driver_name() -> Option<String> {
        let (code, out) = run_cmd("pnputil.exe", &["/enum-drivers"], Duration::from_secs(60)).ok()?;
        if code != 0 && out.is_empty() {
            return None;
        }
        for block in out.split("\r\n\r\n").flat_map(|b| b.split("\n\n")) {
            if !block.to_lowercase().contains(INF_STORE_KEY) {
                continue;
            }
            for token in block.split_whitespace() {
                let token = token.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '.');
                let lower = token.to_lowercase();
                if lower.starts_with("oem") && lower.ends_with(".inf") {
                    return Some(lower);
                }
            }
        }
        None
    }

    fn uninstall_driver() -> Result<String, String> {
        if !probe().installed {
            return Ok("未检测到基地虚拟显示驱动，无需卸载".to_owned());
        }
        set_stage("uninstalling", "正在移除虚拟显示适配器…");
        destroy_display();
        let mut reboot_required = false;
        let mut errors = Vec::new();
        if let Err(err) =
            unsafe { crate::platform::win_device::uninstall_driver(HARDWARE_ID, &mut reboot_required) }
        {
            errors.push(format!("移除设备失败: {err}"));
        }

        let oem = published_driver_name().or_else(driver_store_inf_name);
        if let Some(oem) = oem {
            set_stage("uninstalling", "正在删除驱动包…");
            // 设备刚移除时驱动文件可能还被占用，删不掉就稍等重试几次。
            let mut last = String::new();
            let mut ok = false;
            for attempt in 0..3 {
                if attempt > 0 {
                    std::thread::sleep(Duration::from_secs(2));
                }
                match run_cmd(
                    "pnputil.exe",
                    &["/delete-driver", oem.as_str(), "/uninstall", "/force"],
                    Duration::from_secs(180),
                ) {
                    // 0 = 成功，3010 = 需要重启。
                    Ok((code, _)) if code == 0 || code == 3010 => {
                        ok = true;
                        break;
                    }
                    Ok((code, out)) => last = format!("pnputil 返回 {code}: {}", clip(&out)),
                    Err(err) => last = err,
                }
            }
            if !ok && !last.is_empty() {
                log::warn!("ZakoVDD: delete driver package failed: {last}");
                errors.push(format!("删除驱动包失败（{last}）"));
            }
        }

        let removed = wait_until(|| !probe().installed, Duration::from_secs(60));
        if removed {
            Ok("基地虚拟显示驱动已卸载".to_owned())
        } else if errors.is_empty() {
            Err("卸载未完成，请重启系统后再试".to_owned())
        } else {
            Err(format!("卸载失败：{}", errors.join("；")))
        }
    }
}

#[cfg(not(windows))]
mod stub {
    pub fn status_json() -> String {
        serde_json::json!({
            "installed": false,
            "version": "",
            "latest": "",
            "up_to_date": false,
            "available": false,
            "busy": false,
            "ok": true,
            "action": "",
            "stage": "unsupported",
            "message": "仅 Windows 被控端支持基地虚拟显示驱动",
            "updated_at": 0,
        })
        .to_string()
    }

    pub fn start(_action: &str) -> String {
        serde_json::json!({ "ok": false, "message": "仅 Windows 被控端支持基地虚拟显示驱动" })
            .to_string()
    }

    pub fn run_cli_action(_action: &str) {}

    pub fn virtual_display_name() -> Option<String> {
        None
    }

    pub fn display_index(_name: &str) -> Option<usize> {
        None
    }

    pub fn ensure_display_mode(
        _width: u32,
        _height: u32,
        _refresh_hz: u32,
    ) -> Result<(usize, String), String> {
        Err("仅在 Windows 被控端可用".to_owned())
    }

    pub fn update_modes(_width: u32, _height: u32, _refresh_hz: u32) -> Result<(), String> {
        Err("仅在 Windows 被控端可用".to_owned())
    }

    pub fn ensure_display(_width: u32, _height: u32, _refresh_hz: u32) -> Result<(usize, String), String> {
        Err("仅 Windows 被控端支持基地虚拟显示驱动".to_owned())
    }

    pub fn is_zako_display(_name: &str) -> bool {
        false
    }

    pub fn mobile_mode(_width: usize, _height: usize) -> Option<(u32, u32)> {
        None
    }

    pub fn release_user() {}

    pub fn destroy_display() {}

    pub fn destroy_display_force() {}
}

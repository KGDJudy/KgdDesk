//! ViGEmBus virtual gamepad driver: status probe and lifecycle management.
//!
//! The controlled side injects gamepad input through ViGEmBus. When the driver
//! is missing or not loaded, gamepad passthrough silently does nothing, so the
//! settings page needs to show the driver state, repair it by downloading the
//! latest official release from GitHub, and remove it on request.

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

    const GITHUB_API: &str = "https://api.github.com/repos/nefarius/ViGEmBus/releases/latest";
    const GITHUB_LATEST: &str = "https://github.com/nefarius/ViGEmBus/releases/latest";
    const GITHUB_REPO: &str = "https://github.com";
    const DOWNLOAD_PATH: &str = "/nefarius/ViGEmBus/releases/download/";
    const SERVICE_NAME: &str = "ViGEmBus";
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    /// A job that never reports back (UAC prompt dismissed, elevated process
    /// killed) must not leave the UI spinning forever.
    const JOB_STALE_SECS: i64 = 300;

    #[derive(Serialize, Deserialize, Clone)]
    struct JobState {
        busy: bool,
        ok: bool,
        action: String,
        stage: String,
        message: String,
        updated_at: i64,
    }

    impl Default for JobState {
        fn default() -> Self {
            Self {
                busy: false,
                ok: true,
                action: String::new(),
                stage: "idle".to_owned(),
                message: String::new(),
                updated_at: now_ts(),
            }
        }
    }

    #[derive(Serialize)]
    struct StatusOut {
        installed: bool,
        running: bool,
        version: String,
        uninstall_string: String,
        busy: bool,
        ok: bool,
        action: String,
        stage: String,
        message: String,
        updated_at: i64,
    }

    struct Release {
        version: String,
        url: String,
        size: u64,
    }

    struct ArpEntry {
        version: String,
        uninstall: String,
    }

    lazy_static! {
        static ref JOB: Mutex<JobState> = Mutex::new(JobState::default());
        static ref RUNNING_CACHE: Mutex<(i64, bool)> = Mutex::new((0, false));
        static ref BUSY: AtomicBool = AtomicBool::new(false);
    }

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
        job_dir().join("vigem_job.json")
    }

    fn persist_job(job: &JobState) {
        let _ = std::fs::create_dir_all(job_dir());
        match serde_json::to_vec(job) {
            Ok(body) => {
                if let Err(err) = std::fs::write(job_path(), body) {
                    log::warn!("ViGEm: failed to persist job state: {err}");
                }
            }
            Err(err) => log::warn!("ViGEm: failed to serialize job state: {err}"),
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
            .unwrap_or_else(|_| JobState::default());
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
            let mut job = JOB
                .lock()
                .unwrap_or_else(|err| err.into_inner());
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
        {
            let mut job = JOB
                .lock()
                .unwrap_or_else(|err| err.into_inner());
            job.busy = false;
            job.ok = ok;
            job.stage = stage.to_owned();
            job.message = message.to_owned();
            job.updated_at = now_ts();
            persist_job(&job);
        }
        // Drop the cached probe so the next status call re-reads the driver.
        if let Ok(mut cache) = RUNNING_CACHE.lock() {
            *cache = (0, false);
        }
    }

    fn is_elevated() -> bool {
        crate::platform::is_elevated(None).unwrap_or(false)
    }

    fn arp_entry() -> Option<ArpEntry> {
        use winreg::{
            enums::{HKEY_LOCAL_MACHINE, KEY_READ},
            RegKey,
        };
        let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
        for root in [
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
        ] {
            let Ok(uninstall) = hklm.open_subkey_with_flags(root, KEY_READ) else {
                continue;
            };
            for name in uninstall.enum_keys().flatten() {
                let Ok(key) = uninstall.open_subkey_with_flags(&name, KEY_READ) else {
                    continue;
                };
                let display: String = key.get_value("DisplayName").unwrap_or_default();
                if display.to_lowercase().contains("vigem") {
                    return Some(ArpEntry {
                        version: key.get_value("DisplayVersion").unwrap_or_default(),
                        uninstall: key.get_value("UninstallString").unwrap_or_default(),
                    });
                }
            }
        }
        None
    }

    fn probe_running() -> bool {
        let now = now_ts();
        if let Ok(cache) = RUNNING_CACHE.lock() {
            if cache.0 != 0 && now - cache.0 < 3 {
                return cache.1;
            }
        }
        let running = vigem_client::Client::connect().is_ok();
        if let Ok(mut cache) = RUNNING_CACHE.lock() {
            *cache = (now, running);
        }
        running
    }

    fn collect_status() -> StatusOut {
        let installed = crate::common::is_vigem_installed();
        let running = installed && probe_running();
        let entry = arp_entry();
        let job = job_snapshot();
        StatusOut {
            installed,
            running,
            version: entry.as_ref().map(|e| e.version.clone()).unwrap_or_default(),
            uninstall_string: entry.map(|e| e.uninstall).unwrap_or_default(),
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

    /// Entry point for the settings card. Either starts the job in this process
    /// (already elevated) or relaunches the binary elevated through UAC.
    pub fn start(action: &str) -> String {
        let action = action.trim().to_lowercase();
        if !matches!(action.as_str(), "repair" | "reinstall" | "uninstall") {
            return err_json("未知操作");
        }
        if BUSY.swap(true, Ordering::SeqCst) {
            return err_json("正在处理中，请稍候");
        }

        if is_elevated() {
            let action = action.to_owned();
            std::thread::spawn(move || {
                run_job(&action);
                BUSY.store(false, Ordering::SeqCst);
            });
            return ok_json("已开始");
        }

        // Not elevated: remember the intent so the UI shows progress while the
        // elevated helper starts, then hand over through ShellExecute "runas".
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

    /// Blocking worker used by the elevated `--vigem-action=<action>` helper.
    pub fn run_cli_action(action: &str) {
        run_job(action.trim());
    }

    fn elevate_self(action: &str) -> Result<(), String> {
        let exe = std::env::current_exe().map_err(|err| err.to_string())?;
        let arg = format!("--vigem-action={action}");
        let launched = crate::platform::windows::run_uac(&exe.to_string_lossy(), &arg)
            .map_err(|err| err.to_string())?;
        if launched {
            Ok(())
        } else {
            Err("权限请求被拒绝".to_owned())
        }
    }

    fn run_job(action: &str) {
        log::info!("ViGEm: job start: {action}");
        if let Ok(mut job) = JOB.lock() {
            job.action = action.to_owned();
            job.updated_at = now_ts();
        }
        let result = match action {
            "uninstall" => uninstall_driver(),
            "reinstall" => install_driver(true),
            _ => install_driver(false),
        };
        match result {
            Ok(message) => {
                log::info!("ViGEm: {message}");
                finish_job(true, "done", &message);
            }
            Err(err) => {
                log::error!("ViGEm: {err}");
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

    fn msi_product_code(uninstall: &str) -> Option<String> {
        let start = uninstall.find('{')?;
        let end = uninstall[start..].find('}')? + start + 1;
        Some(uninstall[start..end].to_owned())
    }

    fn exe_from_uninstall(uninstall: &str) -> Option<String> {
        let trimmed = uninstall.trim();
        let path = if let Some(rest) = trimmed.strip_prefix('"') {
            rest.split('"').next().unwrap_or_default()
        } else {
            trimmed.split_whitespace().next().unwrap_or_default()
        };
        if path.to_lowercase().ends_with(".exe") {
            Some(path.to_owned())
        } else {
            None
        }
    }

    fn uninstall_driver() -> Result<String, String> {
        if !crate::common::is_vigem_installed() {
            return Ok("未检测到 ViGEmBus 驱动，无需卸载".to_owned());
        }
        set_stage("uninstalling", "正在卸载 ViGEmBus 驱动…");
        let entry = arp_entry();
        let mut errors = Vec::new();
        let mut uninstalled = false;

        if let Some(entry) = &entry {
            if let Some(code) = msi_product_code(&entry.uninstall) {
                match run_cmd(
                    "msiexec.exe",
                    &["/x", code.as_str(), "/qn", "/norestart"],
                    Duration::from_secs(180),
                ) {
                    // 0 = success, 3010 = reboot required, 1605 = not installed.
                    Ok((0, _)) | Ok((3010, _)) | Ok((1605, _)) => uninstalled = true,
                    Ok((code, out)) => {
                        errors.push(format!("msiexec 返回 {code}: {out}"));
                    }
                    Err(err) => errors.push(err),
                }
            } else if let Some(exe) = exe_from_uninstall(&entry.uninstall) {
                let is_inno = exe.to_lowercase().contains("unins");
                let args: &[&str] = if is_inno {
                    &["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"]
                } else {
                    &["/uninstall", "/quiet", "/norestart"]
                };
                match run_cmd(&exe, args, Duration::from_secs(180)) {
                    Ok((code, _)) if code == 0 || code == 3010 => uninstalled = true,
                    Ok((code, out)) => errors.push(format!("{exe} 返回 {code}: {out}")),
                    Err(err) => errors.push(err),
                }
            }
        }

        if !uninstalled || crate::common::is_vigem_installed() {
            // Fallback for installers without an ARP entry: drop the service and
            // the driver file directly.
            let _ = run_cmd("sc.exe", &["stop", SERVICE_NAME], Duration::from_secs(30));
            if let Ok((exit_code, out)) =
                run_cmd("sc.exe", &["delete", SERVICE_NAME], Duration::from_secs(30))
            {
                if exit_code != 0 && !out.to_lowercase().contains("does not exist") {
                    errors.push(format!("sc delete 返回 {exit_code}: {out}"));
                }
            }
            let sysroot = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_owned());
            let driver = Path::new(&sysroot).join(r"System32\drivers\ViGEmBus.sys");
            if driver.exists() {
                if let Err(err) = std::fs::remove_file(&driver) {
                    errors.push(format!("删除驱动文件失败: {err}"));
                }
            }
        }

        let removed = wait_until(|| !crate::common::is_vigem_installed(), Duration::from_secs(60));
        if removed {
            Ok("ViGEmBus 驱动已卸载".to_owned())
        } else if errors.is_empty() {
            Err("卸载未完成，请重启系统后再试".to_owned())
        } else {
            Err(format!("卸载失败：{}", errors.join("；")))
        }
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

    fn install_driver(force_latest: bool) -> Result<String, String> {
        let installed = crate::common::is_vigem_installed();
        if installed && !force_latest && probe_running() {
            return Ok("ViGEmBus 驱动运行正常，无需修复".to_owned());
        }

        set_stage("checking", "正在获取 ViGEmBus 最新版本…");
        let release = fetch_release()?;
        let tmp_dir = std::env::temp_dir().join("KgdDesk");
        let _ = std::fs::create_dir_all(&tmp_dir);
        let installer = tmp_dir.join(format!("ViGEmBus_{}.exe", release.version));

        set_stage(
            "downloading",
            &format!("正在下载 ViGEmBus {}…", release.version),
        );
        download(&release.url, &installer, release.size, &release.version)?;

        if crate::common::is_vigem_installed() {
            // The official installer skips itself when the same (or a newer)
            // version is already present. Removing it first bypasses that check
            // and guarantees a clean re-install.
            uninstall_driver()?;
        }

        set_stage(
            "installing",
            &format!("正在安装 ViGEmBus {}…", release.version),
        );
        run_installer(&installer)?;

        set_stage("verifying", "正在校验驱动状态…");
        let running = wait_until(|| crate::common::is_vigem_installed() && probe_running(), Duration::from_secs(90));
        if running {
            return Ok(format!("ViGEmBus {} 安装完成，驱动运行正常", release.version));
        }

        // The driver is registered but its device interface is not up yet: ask
        // the service manager once, then report what we see.
        let _ = run_cmd("sc.exe", &["start", SERVICE_NAME], Duration::from_secs(30));
        let running = wait_until(probe_running, Duration::from_secs(30));
        if running {
            Ok(format!("ViGEmBus {} 安装完成，驱动运行正常", release.version))
        } else {
            Err(format!(
                "ViGEmBus {} 已安装，但驱动尚未运行，请重启系统后重试",
                release.version
            ))
        }
    }

    fn run_installer(installer: &Path) -> Result<(), String> {
        let path = installer.to_string_lossy().to_string();
        let attempts: [&[&str]; 2] = [
            &["/quiet", "/norestart"],
            &["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"],
        ];
        let mut errors = Vec::new();
        for args in attempts {
            match run_cmd(&path, args, Duration::from_secs(600)) {
                Ok((0, _)) | Ok((3010, _)) => return Ok(()),
                Ok((code, out)) => errors.push(format!("安装程序返回 {code}: {out}")),
                Err(err) => errors.push(err),
            }
        }
        Err(format!("ViGEmBus 安装失败：{}", errors.join("；")))
    }

    fn format_mb(bytes: u64) -> String {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    }

    fn parse_version(file_name: &str) -> String {
        file_name
            .split('_')
            .nth(1)
            .unwrap_or_default()
            .to_owned()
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
        // "host:port" or "http=host:port;https=host:port"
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
            .user_agent("KgdDesk-ViGEmUpdater")
            .connect_timeout(Duration::from_secs(20))
            .timeout(Duration::from_secs(900));
        if use_proxy {
            if let Some(proxy_url) = system_proxy_url() {
                match reqwest::Proxy::all(&proxy_url) {
                    Ok(proxy) => builder = builder.proxy(proxy),
                    Err(err) => log::warn!("ViGEm: ignoring invalid proxy {proxy_url}: {err}"),
                }
            }
        } else {
            builder = builder.no_proxy();
        }
        builder.build().map_err(|err| err.to_string())
    }

    fn fetch_release() -> Result<Release, String> {
        let mut last_error = String::new();
        // A configured proxy may be stale, so a direct attempt always follows.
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
        Err(format!("无法获取 ViGEmBus 最新版本：{last_error}"))
    }

    fn fetch_release_with(client: &reqwest::blocking::Client) -> Result<Release, String> {
        if let Ok(resp) = client.get(GITHUB_API).send() {
            if resp.status().is_success() {
                if let Ok(json) = resp.json::<serde_json::Value>() {
                    if let Some(assets) = json["assets"].as_array() {
                        for asset in assets {
                            let name = asset["name"].as_str().unwrap_or_default();
                            let url = asset["browser_download_url"]
                                .as_str()
                                .unwrap_or_default();
                            if is_x64_exe(name) && trusted_download_url(url) {
                                return Ok(Release {
                                    version: parse_version(name),
                                    url: url.to_owned(),
                                    size: asset["size"].as_u64().unwrap_or(0),
                                });
                            }
                        }
                    }
                }
            }
        }
        // API is rate limited on shared IPs; scrape the release page instead.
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
        let assets_url = format!(
            "https://github.com/nefarius/ViGEmBus/releases/expanded_assets/{tag}"
        );
        let html = client
            .get(&assets_url)
            .send()
            .and_then(|resp| resp.text())
            .map_err(|err| err.to_string())?;
        for chunk in html.split("href=\"") {
            let href = chunk.split('"').next().unwrap_or_default();
            if href.contains(DOWNLOAD_PATH) && is_x64_exe(href) {
                let url = if href.starts_with("http") {
                    href.to_owned()
                } else {
                    format!("{GITHUB_REPO}{href}")
                };
                if !trusted_download_url(&url) {
                    continue;
                }
                let name = href.rsplit('/').next().unwrap_or_default();
                return Ok(Release {
                    version: parse_version(name),
                    url,
                    size: 0,
                });
            }
        }
        Err("未找到可下载的安装包".to_owned())
    }

    fn is_x64_exe(name: &str) -> bool {
        let lower = name.to_lowercase();
        lower.ends_with(".exe") && lower.contains("x64")
    }

    fn trusted_download_url(url: &str) -> bool {
        url.starts_with("https://github.com/") && url.contains(DOWNLOAD_PATH)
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
        Err(format!("下载 ViGEmBus 失败：{last_error}"))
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
        let mut file = std::fs::File::create(dest)
            .map_err(|err| format!("无法创建安装包文件: {err}"))?;
        let mut buffer = vec![0u8; 256 * 1024];
        let mut done: u64 = 0;
        let mut reported: u64 = 0;
        loop {
            let read = resp.read(&mut buffer).map_err(|err| err.to_string())?;
            if read == 0 {
                break;
            }
            file.write_all(&buffer[..read])
                .map_err(|err| format!("写入安装包失败: {err}"))?;
            done += read as u64;
            if done - reported >= 1_048_576 {
                reported = done;
                let progress = if total > 0 {
                    format!("正在下载 ViGEmBus {version}（{} / {}）", format_mb(done), format_mb(total))
                } else {
                    format!("正在下载 ViGEmBus {version}（{}）", format_mb(done))
                };
                set_stage("downloading", &progress);
            }
        }
        if total > 0 && done != total {
            let _ = std::fs::remove_file(dest);
            return Err(format!("安装包下载不完整（{done}/{total} 字节）"));
        }
        if done < 1_048_576 {
            let _ = std::fs::remove_file(dest);
            return Err("下载到的安装包异常（文件过小）".to_owned());
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod stub {
    pub fn status_json() -> String {
        serde_json::json!({
            "installed": false,
            "running": false,
            "version": "",
            "uninstall_string": "",
            "busy": false,
            "ok": true,
            "action": "",
            "stage": "unsupported",
            "message": "仅 Windows 被控端支持虚拟手柄驱动",
            "updated_at": 0,
        })
        .to_string()
    }

    pub fn start(_action: &str) -> String {
        serde_json::json!({ "ok": false, "message": "仅 Windows 被控端支持虚拟手柄驱动" })
            .to_string()
    }

    pub fn run_cli_action(_action: &str) {}
}

//! 日志一键导出 + 脱敏。
//!
//! 把 `Config::log_path()` 下的所有日志汇总成一个文本文件，写到应用数据目录
//! （`Config::path("exports")`）里，方便用户直接发给技术支持。
//!
//! 脱敏规则：
//! * 本机 ID 整体替换为 `***`；
//! * 中继 / ID 服务器 / API 服务器地址（含主机名与 host:port）替换为 `***`；
//! * `password` / `passwd` / `pwd` / `token` / `secret` 的值替换为 `***`，
//!   兼容 `k=v`、`k: v`、`"k":"v"` 以及 `k` 与值被空格分开的写法。

use hbb_common::config::{Config, LocalConfig};
use hbb_common::log;
use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

const SECRET_KEYS: [&str; 6] = ["password", "passwd", "pwd", "token", "secret", "credential"];
const MAX_LOG_BYTES: u64 = 32 * 1024 * 1024;

/// 需要整体抹掉的敏感字符串。长的放前面，避免短串先替换把长串切碎。
fn sensitive_literals() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();

    let id = Config::get_id();
    if id.len() >= 6 {
        out.push(id);
    }

    let mut servers: Vec<String> = Vec::new();
    for s in Config::get_rendezvous_servers() {
        push_server(&mut servers, &s);
    }
    for key in ["custom-rendezvous-server", "relay-server", "api-server"] {
        let v = Config::get_option(key);
        push_server(&mut servers, &v);
    }

    // 默认公共服务器（rs-ny.rustdesk.com 之类）不是隐私，但一起抹掉更省心。
    for s in ["rs-ny.rustdesk.com", "rs-sg.rustdesk.com", "rs-cn.rustdesk.com"] {
        servers.push(s.to_owned());
    }

    for s in servers {
        if s.len() >= 4 && !out.contains(&s) {
            out.push(s);
        }
    }
    // 长的先替换
    out.sort_by_key(|s| std::cmp::Reverse(s.len()));
    out
}

fn push_server(out: &mut Vec<String>, raw: &str) {
    let s = raw.trim();
    if s.is_empty() {
        return;
    }
    out.push(s.to_owned());
    // host:port / scheme://host:port 都要覆盖到，否则只抹掉完整串会漏掉
    // 日志里单独出现的 host。
    let no_scheme = s.split("://").last().unwrap_or(s);
    let host = no_scheme.split('/').next().unwrap_or(no_scheme);
    let host_only = host.split(':').next().unwrap_or(host);
    for candidate in [no_scheme, host, host_only] {
        if candidate.len() >= 4 {
            out.push(candidate.to_owned());
        }
    }
}

/// 处理一行：先抹掉敏感字面量，再处理 `key=value` 形式的密钥。
fn redact_line(line: &str, literals: &[String]) -> String {
    let mut text = line.to_owned();
    for lit in literals {
        if text.contains(lit.as_str()) {
            text = text.replace(lit.as_str(), "***");
        }
    }

    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0usize;
    // 上一个 token 是 `password:` 这种只有 key+分隔符的形式时，下一个 token
    // 整体就是值。
    let mut redact_next_token = false;

    while i < bytes.len() {
        // 保留空白原样
        if bytes[i].is_ascii_whitespace() {
            out.push(bytes[i] as char);
            i += 1;
            continue;
        }
        let start = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let token = &text[start..i];

        if redact_next_token {
            redact_next_token = false;
            out.push_str(&mask_token(token));
            continue;
        }

        // JSON 片段（`{"token":"x","a":1}`）整段没有空格，先按逗号拆开再逐段处理，
        // 否则 key 前面会带着 `{"`，识别不出来。
        if (token.starts_with('{') || token.starts_with('[') || token.starts_with('"'))
            && token.contains(',')
        {
            let mut first = true;
            for segment in token.split(',') {
                if !first {
                    out.push(',');
                }
                first = false;
                let mut flag = false;
                out.push_str(&redact_token(segment, &mut flag));
            }
            continue;
        }

        out.push_str(&redact_token(token, &mut redact_next_token));
    }
    out
}

enum TokenKind {
    /// `password=abc` / `"token":"abc",`
    SecretWithValue { value_start: usize, value_end: usize },
    /// `password:` 后面才是值
    SecretKeyOnly,
    Plain,
}

/// 处理单个 token，返回值可直接拼到输出里。
fn redact_token(token: &str, redact_next_token: &mut bool) -> String {
    match classify_token(token) {
        TokenKind::SecretWithValue {
            value_start,
            value_end,
        } => {
            let mut out = String::with_capacity(token.len());
            out.push_str(&token[..value_start]);
            out.push_str("***");
            out.push_str(&token[value_end..]);
            out
        }
        TokenKind::SecretKeyOnly => {
            *redact_next_token = true;
            token.to_owned()
        }
        TokenKind::Plain => token.to_owned(),
    }
}

/// 找出 token 里的分隔符 `=` 或 `:`，判断 key 是否是敏感项。
fn classify_token(token: &str) -> TokenKind {
    let body = token.trim_start_matches(|c| matches!(c, '{' | '[' | '(' | '"' | '\''));
    let Some(sep_pos) = body.find(|c| c == '=' || c == ':') else {
        return TokenKind::Plain;
    };
    // 相对原始 token 的偏移
    let skip = token.len() - body.len();
    let key = &body[..sep_pos];
    let key_clean = key
        .trim_matches(|c| c == '"' || c == '\'')
        .trim_start_matches('{')
        .to_lowercase();
    if !SECRET_KEYS.contains(&key_clean.as_str()) {
        return TokenKind::Plain;
    }

    let sep_start = skip + sep_pos;
    let after_sep = &token[sep_start + 1..];
    let trimmed = after_sep.trim_start();
    let leading_ws = after_sep.len() - trimmed.len();
    let no_quote = trimmed.trim_start_matches(|c| c == '"' || c == '\'');
    let leading_quote = trimmed.len() - no_quote.len();
    let value_start = sep_start + 1 + leading_ws + leading_quote;
    if value_start >= token.len() {
        return TokenKind::SecretKeyOnly;
    }

    // 值尾部属于标点/引号的部分保留，让日志结构不被改坏。
    let trailing = trailing_suffix_len(token);
    let value_end = token.len() - trailing;
    if value_end <= value_start {
        return TokenKind::SecretKeyOnly;
    }
    TokenKind::SecretWithValue {
        value_start,
        value_end,
    }
}

/// token 末尾连续的非字母数字字符数量（`",` / `);` / `"` 之类）。
fn trailing_suffix_len(token: &str) -> usize {
    let mut len = 0usize;
    for c in token.chars().rev() {
        if c.is_alphanumeric() {
            break;
        }
        len += c.len_utf8();
    }
    len
}

fn mask_token(token: &str) -> String {
    let suffix_len = trailing_suffix_len(token);
    let prefix_len = token
        .chars()
        .take_while(|c| !c.is_alphanumeric())
        .map(|c| c.len_utf8())
        .sum::<usize>();
    let prefix = &token[..prefix_len];
    let suffix = &token[token.len() - suffix_len..];
    if prefix_len + suffix_len >= token.len() {
        format!("{}***", prefix)
    } else {
        format!("{}***{}", prefix, suffix)
    }
}

fn system_summary() -> String {
    // sw_vers 只在 macOS 上有；iOS 上退回到编译期的 OS/ARCH，别去 spawn 一个不存在的程序。
    #[cfg(target_os = "macos")]
    {
        let os = std::process::Command::new("sw_vers")
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).replace('\n', " ").trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("{} {}", std::env::consts::OS, std::env::consts::ARCH));
        return format!("{} ({})", os, std::env::consts::ARCH);
    }
    #[cfg(not(target_os = "macos"))]
    {
        format!("{} {}", std::env::consts::OS, std::env::consts::ARCH)
    }
}

/// 显卡型号 + 当前分辨率。硬件编码的上限跟这两项强相关（例如 6K 分辨率
/// 超出多数 HEVC 硬编的 4096x2304 上限），排查「没走 H.265」时必须看。
fn gpu_summary() -> String {
    // system_profiler 是 macOS 专有工具；iOS 上直接给设备无关的占位，
    // 真正有用的信息（是否软解）在日志正文里。
    #[cfg(target_os = "macos")]
    {
        let output = std::process::Command::new("system_profiler")
            .arg("SPDisplaysDataType")
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
            .unwrap_or_default();
        let mut chips: Vec<String> = Vec::new();
        let mut resolutions: Vec<String> = Vec::new();
        for line in output.lines() {
            let t = line.trim();
            if let Some(v) = t.strip_prefix("Chipset Model:") {
                chips.push(v.trim().to_owned());
            } else if let Some(v) = t.strip_prefix("Resolution:") {
                resolutions.push(v.trim().to_owned());
            }
        }
        let mut parts: Vec<String> = Vec::new();
        if !chips.is_empty() {
            parts.push(chips.join(" + "));
        }
        if !resolutions.is_empty() {
            parts.push(resolutions.join(" / "));
        }
        return if parts.is_empty() {
            "-".to_owned()
        } else {
            parts.join(", ")
        };
    }
    #[cfg(not(target_os = "macos"))]
    {
        "Apple GPU (soft decode)".to_owned()
    }
}

/// 收集日志文件：根目录 + 一层子目录（`server`、`cm` 等子进程日志）。
///
/// 被控端的编解码协商日志写在 `server/` 里，只导根目录会看不到「为什么没走
/// H.265」这类关键信息，所以这里一起收进来，并在标题里带上相对路径。
fn collect_log_files(dir: &Path) -> Vec<(String, PathBuf)> {
    fn scan(dir: &Path, prefix: &str, out: &mut Vec<(String, PathBuf)>) {
        let Ok(rd) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in rd.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if path.is_dir() {
                if prefix.is_empty() && name != "exports" {
                    scan(&path, &format!("{}/", name), out);
                }
                continue;
            }
            let lower = name.to_lowercase();
            if lower.ends_with(".log") || lower.ends_with(".txt") {
                out.push((format!("{}{}", prefix, name), path));
            }
        }
    }
    let mut files: Vec<(String, PathBuf)> = Vec::new();
    scan(dir, "", &mut files);
    files.sort_by(|a, b| a.0.cmp(&b.0));
    files
}

fn append_file<W: Write>(
    out: &mut W,
    label: &str,
    path: &Path,
    literals: &[String],
) -> std::io::Result<()> {
    let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    writeln!(
        out,
        "\n================================================================\n== 文件 / file: {}\n== 大小 / size: {} bytes\n================================================================\n",
        label, size
    )?;

    let file = File::open(path)?;
    let reader = BufReader::new(file);
    let mut written: u64 = 0;
    for line in reader.lines() {
        let line = match line {
            Ok(l) => l,
            Err(_) => break,
        };
        let redacted = redact_line(&line, literals);
        writeln!(out, "{}", redacted)?;
        written += redacted.len() as u64 + 1;
        if written > MAX_LOG_BYTES {
            writeln!(out, "... (文件过大，已截断 / truncated)")?;
            break;
        }
    }
    Ok(())
}

/// 导出日志，返回生成的文件绝对路径。
pub fn export_logs() -> Result<String, String> {
    export_to(&Config::log_path(), &Config::path("exports"))
}

/// 设置页「日志开关」对应的本地选项。
pub const OPTION_ENABLE_LOGGING: &str = "enable-logging";

/// 日志是否在记录（设置页开关的状态）。
static LOGGING_ENABLED: AtomicBool = AtomicBool::new(true);
/// 关掉之前生效的日志级别，打开时原样恢复。
static LOG_LEVEL_BEFORE_OFF: Mutex<Option<log::LevelFilter>> = Mutex::new(None);

/// 打开 / 关闭日志记录，返回开关之后的状态。
///
/// 关闭时把 `log::max_level` 设成 `Off`：所有 `log::info!` 这类宏在**宏展开处**
/// 就被丢弃，连格式化都不做，也不会有任何一行写进磁盘。对用户来说就是
/// 「不写日志、不占磁盘」，对被控端长时间在线（尤其是高帧率视频日志）也是实打实的
/// CPU/IO 节省。
pub fn set_logging_enabled(enabled: bool) -> bool {
    LOGGING_ENABLED.store(enabled, Ordering::Relaxed);
    let mut saved = LOG_LEVEL_BEFORE_OFF.lock().unwrap();
    if enabled {
        let level = saved.take().unwrap_or(log::LevelFilter::Debug);
        log::set_max_level(level);
        log::info!("logging enabled by the settings switch");
    } else {
        if saved.is_none() {
            *saved = Some(log::max_level());
        }
        // 先记一笔再关：关掉之后这一行本身就写不出来了。
        log::info!("logging disabled by the settings switch");
        log::set_max_level(log::LevelFilter::Off);
    }
    drop(saved);
    LocalConfig::set_option(
        OPTION_ENABLE_LOGGING.to_owned(),
        if enabled { "Y" } else { "N" }.to_owned(),
    );
    enabled
}

pub fn is_logging_enabled() -> bool {
    LOGGING_ENABLED.load(Ordering::Relaxed)
}

/// 启动时按上次保存的开关状态生效（关着就别再写日志了）。
pub fn apply_stored_logging_option() {
    let value = LocalConfig::get_option(OPTION_ENABLE_LOGGING);
    let enabled = !(value == "N" || value.eq_ignore_ascii_case("false"));
    if !enabled {
        set_logging_enabled(false);
    }
}

/// 清理历史日志，只保留当前正在写的那个文件。
///
/// 只动应用自己的日志目录（`Config::log_path()`）和导出目录里的 txt，
/// 不会碰用户任何其他文件。返回给界面看的一句话（文件数 + 释放的空间）。
pub fn clear_history_logs() -> Result<String, String> {
    let log_dir = Config::log_path();
    let mut files = collect_log_files(&log_dir);
    // 正在写的文件不能删：最新修改时间的那一个（flexi_logger 的 `*CURRENT*` 也一并保留）。
    files.retain(|(_, p)| !is_active_log(p));
    let newest = files
        .iter()
        .filter_map(|(_, p)| {
            std::fs::metadata(p)
                .and_then(|m| m.modified())
                .ok()
                .map(|t| (t, p.clone()))
        })
        .max_by_key(|(t, _)| *t)
        .map(|(_, p)| p);

    let mut removed = 0usize;
    let mut freed = 0u64;
    for (_, path) in files {
        if Some(&path) == newest.as_ref() {
            continue;
        }
        let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        match std::fs::remove_file(&path) {
            Ok(()) => {
                removed += 1;
                freed += size;
            }
            Err(e) => {
                log::warn!("clear history log {} failed: {}", path.display(), e);
            }
        }
    }

    // 导出目录里的历史导出件同样是「历史日志」，一起清掉。
    let exports = Config::path("exports");
    if let Ok(rd) = std::fs::read_dir(&exports) {
        for entry in rd.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            if std::fs::remove_file(&path).is_ok() {
                removed += 1;
                freed += size;
            }
        }
    }

    Ok(format!(
        "已清理 {} 个历史日志文件，释放 {}",
        removed,
        human_size(freed)
    ))
}

/// 判断是不是「正在写入」的日志文件（不能删的那种）。
fn is_active_log(path: &Path) -> bool {
    path.file_name()
        .map(|n| n.to_string_lossy().to_ascii_uppercase().contains("CURRENT"))
        .unwrap_or(false)
}

fn human_size(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    const GB: u64 = MB * 1024;
    if bytes >= GB {
        format!("{:.1} GB", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.1} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.0} KB", bytes as f64 / KB as f64)
    } else {
        format!("{} B", bytes)
    }
}

/// 导出文件名里的平台标识。
///
/// 一次会话通常要同时收集主控端和被控端的日志，两边的文件名原来只差时间戳，
/// 用户发过来经常分不清哪份是哪台机器。文件名里直接带上平台，一眼能对号。
fn platform_tag() -> &'static str {
    // 注意 OHOS 的 target_os 也是 "linux"，必须把 target_env="ohos" 放最前面判。
    if cfg!(target_env = "ohos") {
        "Ohos"
    } else if cfg!(target_os = "macos") {
        "Mac"
    } else if cfg!(target_os = "windows") {
        "Win"
    } else if cfg!(target_os = "linux") {
        "Linux"
    } else if cfg!(target_os = "android") {
        "Android"
    } else if cfg!(target_os = "ios") {
        "IOS"
    } else {
        "Unknown"
    }
}

/// 把 `log_dir` 下的日志汇总脱敏后写到 `export_dir`，返回文件路径。
fn export_to(log_dir: &Path, export_dir: &Path) -> Result<String, String> {
    std::fs::create_dir_all(export_dir)
        .map_err(|e| format!("无法创建导出目录 {}: {}", export_dir.display(), e))?;

    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    let file_path = export_dir.join(format!("KgdDesk-logs-{}-{}.txt", platform_tag(), stamp));

    let mut file = File::create(&file_path)
        .map_err(|e| format!("无法写入 {}: {}", file_path.display(), e))?;
    let literals = sensitive_literals();

    let header = format!(
        "KgdDesk 日志导出 / Log export\n\
         ----------------------------------------------------------------\n\
         版本 / version : {}\n\
         编译时间 / build: {}\n\
         导出时间 / time : {}\n\
         平台 / platform: {}\n\
         系统 / system  : {}\n\
         显卡/分辨率 / gpu: {}\n\
         日志目录 / logs : {}\n\
         说明：本机 ID、服务器地址以及 password/pwd/token/secret 的值已替换为 ***\n\
         说明：主日志 + server/cm 等子目录日志已一并汇总\n\
         Note: local ID, server addresses and password/pwd/token/secret values are masked with ***\n\
         ----------------------------------------------------------------\n",
        crate::VERSION,
        crate::BUILD_DATE,
        chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
        platform_tag(),
        system_summary(),
        gpu_summary(),
        log_dir.display(),
    );
    file.write_all(header.as_bytes())
        .map_err(|e| format!("写入失败: {}", e))?;

    let files = collect_log_files(log_dir);
    if files.is_empty() {
        writeln!(file, "\n(没有找到日志文件 / no log file found in {})", log_dir.display())
            .map_err(|e| format!("写入失败: {}", e))?;
    } else {
        for (label, path) in files {
            if let Err(e) = append_file(&mut file, &label, &path, &literals) {
                let _ = writeln!(file, "(读取失败 / read failed: {})", e);
            }
        }
    }

    file.flush().map_err(|e| format!("写入失败: {}", e))?;
    Ok(file_path.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn literals() -> Vec<String> {
        vec!["123456789".to_owned(), "relay.example.com:21117".to_owned(), "relay.example.com".to_owned()]
    }

    #[test]
    fn masks_local_id() {
        let out = redact_line("id=123456789 connected", &literals());
        assert!(!out.contains("123456789"), "{out}");
        assert!(out.contains("***"), "{out}");
    }

    #[test]
    fn masks_password_kv() {
        let out = redact_line("login password=abc123 ok", &literals());
        assert!(!out.contains("abc123"), "{out}");
        assert!(out.contains("password=***"), "{out}");
    }

    #[test]
    fn masks_password_colon_next_token() {
        let out = redact_line("password: abc123", &literals());
        assert!(!out.contains("abc123"), "{out}");
    }

    #[test]
    fn masks_json_style_token() {
        let out = redact_line("{\"token\":\"abc123\",\"x\":1}", &literals());
        assert!(!out.contains("abc123"), "{out}");
    }

    #[test]
    fn masks_relay_host() {
        let out = redact_line("connect to relay.example.com:21117", &literals());
        assert!(!out.contains("relay.example.com"), "{out}");
    }

    #[test]
    fn keeps_normal_lines() {
        let line = "INFO connected, fps 60, codec h265";
        assert_eq!(redact_line(line, &literals()), line);
    }

    #[test]
    fn exports_subdir_logs_with_gpu_header() {
        let root = std::env::temp_dir().join(format!("kgd_log_export_{}", std::process::id()));
        let logs = root.join("logs");
        let out = root.join("out");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(logs.join("server")).unwrap();
        std::fs::write(logs.join("main.log"), "hello password=abc123\n").unwrap();
        std::fs::write(logs.join("server").join("srv.log"), "usable: h265=true\n").unwrap();

        let path = export_to(&logs, &out).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        // 子目录（被控端协商日志）必须收进来
        assert!(text.contains("server/srv.log"), "{text}");
        assert!(text.contains("usable: h265=true"), "{text}");
        // 脱敏照旧
        assert!(!text.contains("abc123"), "{text}");
        // 头部带显卡/分辨率，排查硬编上限用
        assert!(text.contains("显卡/分辨率"), "{text}");
        let _ = std::fs::remove_dir_all(&root);
    }
}

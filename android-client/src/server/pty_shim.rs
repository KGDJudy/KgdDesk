//! OHOS 上没有可用的 `portable-pty`。
//!
//! `portable-pty`（libs/wezterm-deps/pty）的 Unix 实现依赖 `nix 0.25`，而 nix 在该
//! 目标上引用了 libc 未提供的符号（`O_FSYNC`、`mq_*`、`aio_*`、`__fsword_t`、
//! `getcontext` 等），整条依赖链编译不过；同时 KaihongOS 也还没有开放
//! `/dev/ptmx` 给三方应用。
//!
//! 这里提供与 `portable-pty` 同名同形的最小替身：`native_pty_system().openpty()`
//! 永远返回错误，`terminal_service` 的其余逻辑（编解码、会话状态机、消息收发）
//! 原样保留，只是拿不到 shell，远端终端功能在此平台上优雅降级。
//!
//! 等鸿蒙开放 pty 或移植出纯 libc 的 `openpty` 实现后，删掉本文件、
//! 恢复 `Cargo.toml` 的依赖即可。

#![allow(dead_code)]

use hbb_common::anyhow::{anyhow, Result};
use std::io::{Read, Write};

/// 终端尺寸，字段与 `portable_pty::PtySize` 一致。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PtySize {
    pub rows: u16,
    pub cols: u16,
    pub pixel_width: u16,
    pub pixel_height: u16,
}

/// 退出状态。
#[derive(Debug, Clone)]
pub struct ExitStatus {
    code: u32,
}

impl ExitStatus {
    pub fn with_exit_code(code: u32) -> Self {
        Self { code }
    }

    pub fn success(&self) -> bool {
        self.code == 0
    }

    pub fn exit_code(&self) -> u32 {
        self.code
    }
}

/// 子进程句柄。
pub trait Child: std::fmt::Debug {
    fn try_wait(&mut self) -> std::io::Result<Option<ExitStatus>>;
    fn wait(&mut self) -> std::io::Result<ExitStatus>;
    fn process_id(&self) -> Option<u32>;
    fn kill(&mut self) -> std::io::Result<()>;
}

/// pty 主端。
pub trait MasterPty {
    fn resize(&self, size: PtySize) -> Result<()>;
    fn get_size(&self) -> Result<PtySize>;
    fn try_clone_reader(&self) -> Result<Box<dyn Read + Send>>;
    fn take_writer(&self) -> Result<Box<dyn Write + Send>>;
}

/// pty 从端。
pub trait SlavePty {
    fn spawn_command(&self, cmd: CommandBuilder) -> Result<Box<dyn Child + Send + Sync>>;
}

/// 主从两端。
pub struct PtyPair {
    pub master: Box<dyn MasterPty + Send>,
    pub slave: Box<dyn SlavePty + Send>,
}

/// pty 系统入口。
pub trait PtySystem {
    fn openpty(&self, size: PtySize) -> Result<PtyPair>;
}

struct UnsupportedPtySystem;

impl PtySystem for UnsupportedPtySystem {
    fn openpty(&self, _size: PtySize) -> Result<PtyPair> {
        Err(anyhow!(
            "pseudo terminal is not available on this platform"
        ))
    }
}

/// 与 `portable_pty::native_pty_system` 同名的入口，永远打不开 pty。
pub fn native_pty_system() -> Box<dyn PtySystem + Send> {
    Box::new(UnsupportedPtySystem)
}

/// 命令描述，只为让调用方编译通过。
#[derive(Debug, Default, Clone)]
pub struct CommandBuilder {
    program: String,
    args: Vec<String>,
}

impl CommandBuilder {
    pub fn new(program: &str) -> Self {
        Self {
            program: program.to_owned(),
            args: vec![],
        }
    }

    pub fn arg(&mut self, arg: &str) -> &mut Self {
        self.args.push(arg.to_owned());
        self
    }

    pub fn env(&mut self, _key: &str, _value: &str) -> &mut Self {
        self
    }

    pub fn env_remove(&mut self, _key: &str) -> &mut Self {
        self
    }

    pub fn get_program(&self) -> &str {
        &self.program
    }

    pub fn get_argv(&self) -> &[String] {
        &self.args
    }
}

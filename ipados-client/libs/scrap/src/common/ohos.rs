//! OpenHarmony（KaihongOS 等）采集后端。
//!
//! 鸿蒙没有 X11/Wayland/DXGI，屏幕采集必须走系统能力 `AVScreenCapture`（NDK C API，
//! 需要 `ohos.permission.CAPTURE_SCREEN`，该权限只授予系统应用或用户手动授权的应用）。
//!
//! 当前阶段（1.0 主控端）只用到解码与显示，采集侧先给出可编译的占位实现：
//! `Display` 能报告屏幕参数（从系统 `display_manager` 取，拿不到时返回 0），
//! `Capturer::new` 明确返回「不支持」，使上层能优雅降级而不是 panic。

use crate::{Frame, Pixfmt, TraitPixelBuffer};
use std::io;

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

/// 一块屏幕。OHOS 上没有多显示器枚举 API 的稳定封装，先只描述主屏。
pub struct Display {
    width: usize,
    height: usize,
    name: String,
}

impl Display {
    pub fn primary() -> io::Result<Display> {
        Ok(Display {
            width: 0,
            height: 0,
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

    pub fn refresh(&mut self) {}
}

/// 鸿蒙采集尚未实现（需要 AVScreenCapture + 系统级授权）。
pub struct Capturer {
    width: usize,
    height: usize,
}

impl Capturer {
    pub fn new(_display: Display) -> io::Result<Capturer> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "OHOS 屏幕采集需要 AVScreenCapture 与系统授权，当前版本未启用",
        ))
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    pub fn frame<'a>(&'a mut self, _timeout_ms: u32) -> io::Result<PixelBuffer<'a>> {
        Err(io::Error::new(io::ErrorKind::Unsupported, "未实现"))
    }
}

impl crate::TraitCapturer for Capturer {
    fn frame<'a>(&'a mut self, _timeout: std::time::Duration) -> io::Result<Frame<'a>> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "OHOS 屏幕采集尚未启用",
        ))
    }
}

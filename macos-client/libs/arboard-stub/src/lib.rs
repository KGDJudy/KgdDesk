//! OpenHarmony 用的 `arboard` 替身。
//!
//! 上游 arboard 在 Linux 上绑定 X11/Wayland 的 selection，鸿蒙一个都没有；
//! 而 `src/clipboard.rs` 只用到「按格式读写剪贴板」这一小部分 API。
//! 这里保持与 rustdesk 的 arboard fork **完全相同**的类型与方法签名，
//! 实现全部退化为「空剪贴板」：能编译、能运行，只是本机剪贴板读写不生效。
//!
//! 真正的剪贴板由 ArkTS 侧的 `@ohos.pasteboard` 负责（见 flutter/ohos），
//! Rust 侧后续可以把 pasteboard 通过 NAPI 接进来替换这里的空实现。

use std::borrow::Cow;
use std::fmt;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug)]
pub enum Error {
    /// 剪贴板中没有可用的目标格式。
    ContentNotAvailable,
    /// 平台不支持剪贴板。
    ClipboardNotSupported,
    /// 剪贴板被其他进程占用。
    ClipboardOccupied,
    /// 数据无法转换成目标格式。
    ConversionFailure,
    /// 其他。
    Unknown { description: String },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::ContentNotAvailable => f.write_str("clipboard content is not available"),
            Error::ClipboardNotSupported => f.write_str("clipboard is not supported on ohos"),
            Error::ClipboardOccupied => {
                f.write_str("the native clipboard is not accessible due to being held by another party")
            }
            Error::ConversionFailure => f.write_str("could not convert the data to the requested format"),
            Error::Unknown { description } => f.write_fmt(format_args!("arboard: {description}")),
        }
    }
}

impl std::error::Error for Error {}

#[derive(Debug, Clone)]
pub enum ClipboardFormat<'a> {
    Text,
    Html,
    Rtf,
    ImageRgba,
    ImagePng,
    ImageSvg,
    FileUrl,
    Special(&'a str),
}

#[derive(Debug, Clone)]
pub enum ClipboardData {
    Unsupported,
    Text(String),
    Html(String),
    Rtf(String),
    Image(ImageData<'static>),
    Special((String, Vec<u8>)),
    FileUrl(Vec<String>),
    None,
}

#[derive(Debug, Clone)]
pub enum ImageData<'a> {
    Rgba(ImageRgba<'a>),
    Png(Cow<'a, [u8]>),
    Svg(String),
}

/// RGBA 像素数据（row-major，4 通道）。
#[derive(Debug, Clone)]
pub struct ImageRgba<'a> {
    pub width: usize,
    pub height: usize,
    pub bytes: Cow<'a, [u8]>,
}

impl<'a> ImageData<'a> {
    pub fn rgba(width: usize, height: usize, bytes: Cow<'a, [u8]>) -> Self {
        ImageData::Rgba(ImageRgba {
            width,
            height,
            bytes,
        })
    }

    pub fn png(bytes: Cow<'a, [u8]>) -> Self {
        ImageData::Png(bytes)
    }

    pub fn svg<S: Into<String>>(svg: S) -> Self {
        ImageData::Svg(svg.into())
    }

    pub fn into_owned_bytes(self) -> Cow<'static, [u8]> {
        match self {
            ImageData::Rgba(p) => Cow::Owned(p.bytes.into_owned()),
            ImageData::Png(p) => Cow::Owned(p.into_owned()),
            ImageData::Svg(s) => Cow::Owned(s.into_bytes()),
        }
    }

    pub fn to_owned_img(&self) -> ImageData<'static> {
        match self {
            ImageData::Rgba(p) => ImageData::Rgba(ImageRgba {
                width: p.width,
                height: p.height,
                bytes: Cow::Owned(p.bytes.clone().into_owned()),
            }),
            ImageData::Png(p) => ImageData::Png(Cow::Owned(p.clone().into_owned())),
            ImageData::Svg(s) => ImageData::Svg(s.clone()),
        }
    }

    pub fn bytes(&self) -> &[u8] {
        match self {
            ImageData::Rgba(p) => &p.bytes,
            ImageData::Png(p) => p.as_ref(),
            ImageData::Svg(s) => s.as_bytes(),
        }
    }
}

/// 空剪贴板句柄：`new()` 永远成功，读写都是空操作，
/// 这样 `src/clipboard.rs` 的「懒创建 + 失败降级」逻辑不用改。
pub struct Clipboard {
    _priv: (),
}

impl Clipboard {
    pub fn new() -> Result<Self> {
        Ok(Clipboard { _priv: () })
    }

    pub fn get_formats(&mut self, _formats: &[ClipboardFormat]) -> Result<Vec<ClipboardData>> {
        Ok(Vec::new())
    }

    pub fn set_formats(&mut self, _data: &[ClipboardData]) -> Result<()> {
        Ok(())
    }

    /// 鸿蒙侧不管理本机剪贴板，清空也视为成功。
    pub fn clear(&mut self) -> Result<()> {
        Ok(())
    }
}

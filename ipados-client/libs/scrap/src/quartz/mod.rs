pub use self::capturer::Capturer;
pub use self::config::Config;
pub use self::display::Display;
pub use self::ffi::{CGError, PixelFormat};
pub use self::frame::Frame;

mod capturer;
mod config;
mod display;
pub mod ffi;
mod frame;

use std::sync::{Arc, Mutex};

lazy_static::lazy_static! {
    pub static ref ENABLE_RETINA: Arc<Mutex<bool>> = Arc::new(Mutex::new(true));

    /// KgdDesk: 采集像素上限 (宽, 高)。
    ///
    /// 为什么要卡：Intel Mac 上 VideoToolbox 的 HEVC/H.264 硬件编码在
    /// 4096x2304 以上会掉进软件路径。本机实测（AMD RX 6800 XT / macOS 13，
    /// 120 帧、复用 pixel buffer）：
    ///   6016x3384 → 6.7 fps，3840x2160 → 54.8 fps，3008x1692 → 76.0 fps。
    /// 6K 屏按 Retina 采集就是 6016x3384，被控端只能软编 5~7 帧，控制端再
    /// 判定 HEVC 不可用退回 VP9 软解，帧率就一直在 20 上下。
    /// 超过上限时退回逻辑分辨率（6K 屏即 3008x1692），编码与解码都能走硬件。
    pub static ref MAX_CAPTURE_SIZE: Arc<Mutex<(usize, usize)>> =
        Arc::new(Mutex::new((
            crate::hwcodec::HW_ENCODE_MAX_WIDTH,
            crate::hwcodec::HW_ENCODE_MAX_HEIGHT,
        )));
}

/// KgdDesk: 设置采集像素上限，`(0, 0)` 表示不限制。
pub fn set_max_capture_size(width: usize, height: usize) {
    if let Ok(mut max) = MAX_CAPTURE_SIZE.lock() {
        *max = (width, height);
    }
}

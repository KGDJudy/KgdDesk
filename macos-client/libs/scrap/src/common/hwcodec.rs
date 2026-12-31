use crate::{
    codec::{base_bitrate, codec_thread_num, enable_hwcodec_option, EncoderApi, EncoderCfg},
    convert::*,
    CodecFormat, EncodeInput, ImageFormat, ImageRgb, Pixfmt, HW_STRIDE_ALIGN,
};
use base::message_proto::{EncodedVideoFrame, EncodedVideoFrames, VideoFrame};
use hbb_common::{
    anyhow::{anyhow, bail, Context},
    bytes::Bytes,
    log,
    serde_derive::{Deserialize, Serialize},
    serde_json, ResultType,
};
use hwcodec::{
    common::{
        DataFormat, HwcodecErrno,
        Quality::{self, *},
        RateControl::{self, *},
    },
    ffmpeg::AVPixelFormat,
    ffmpeg_ram::{
        decode::{DecodeContext, DecodeFrame, Decoder},
        encode::{EncodeContext, EncodeFrame, Encoder},
        ffmpeg_linesize_offset_length, CodecInfo,
    },
};

#[cfg(all(test, windows, feature = "vram"))]
mod tests;

const DEFAULT_PIXFMT: AVPixelFormat = AVPixelFormat::AV_PIX_FMT_NV12;
pub const DEFAULT_FPS: i32 = 30;
/// 默认 GOP（多少帧一个关键帧）。
///
/// 以前是 `i32::MAX`，等于「永远不出关键帧」：只有重建编码器才有 IDR。
/// 于是主控端只要丢过一帧（队列抖动、网络抖动都会），画面就得一直等到
/// 被控端重启编码器才恢复——日志里「每秒丢帧 + 卡一秒」的死循环就是这么来的。
/// 90 帧在 45fps 下约 2 秒一个 IDR：换掉一点码率，换来「丢帧后最多 2 秒自愈」，
/// 也让 refresh 请求从必需品变成锦上添花。
const DEFAULT_GOP: i32 = 90;
const DEFAULT_HW_QUALITY: Quality = Quality_Default;
pub const ERR_HEVC_POC: i32 = HwcodecErrno::HWCODEC_ERR_HEVC_COULD_NOT_FIND_POC as i32;

/// KgdDesk: 硬件编码（HEVC / H.264）的分辨率上限。
///
/// Intel Mac 上 VideoToolbox 在 4096x2304 以上会掉进软件路径，本机实测
/// （AMD RX 6800 XT / macOS 13，120 帧、复用 pixel buffer）：
/// 6016x3384 → 6.7fps，3840x2160 → 54.8fps，3008x1692 → 76.0fps。
/// 采集侧据此决定是否按 Retina 像素采集（见 `quartz::MAX_CAPTURE_SIZE`）。
pub const HW_ENCODE_MAX_WIDTH: usize = 4096;
pub const HW_ENCODE_MAX_HEIGHT: usize = 2304;

crate::generate_call_macro!(call_yuv, false);

/// 解码链路分阶段耗时打点（微秒），由上层按秒汇总写进日志。
///
/// - `decode`：ffmpeg 解码 + `av_hwframe_transfer_data`（硬解时是 GPU→内存的整帧拷贝）
/// - `convert`：NV12/YUV420P → BGRA（libyuv）
/// - `copy`：把 BGRA 写进 Flutter 纹理（plugin 内 memcpy）
/// - `frame`：视频线程单帧端到端耗时
///
/// 帧率上不去时，看这四个数就能定位是「解不动」「转不动」还是「拷不动」。
pub mod perf {
    use std::sync::atomic::{AtomicI32, AtomicU64, Ordering};

    static DECODE_US: AtomicU64 = AtomicU64::new(0);
    static CONVERT_US: AtomicU64 = AtomicU64::new(0);
    static COPY_US: AtomicU64 = AtomicU64::new(0);
    static FRAME_US: AtomicU64 = AtomicU64::new(0);
    static LAST_PIXFMT: AtomicI32 = AtomicI32::new(-1);

    #[inline]
    pub fn set_decode(us: u64) {
        DECODE_US.store(us, Ordering::Relaxed);
    }
    #[inline]
    pub fn set_convert(us: u64) {
        CONVERT_US.store(us, Ordering::Relaxed);
    }
    #[inline]
    pub fn set_copy(us: u64) {
        COPY_US.store(us, Ordering::Relaxed);
    }
    #[inline]
    pub fn set_frame(us: u64) {
        FRAME_US.store(us, Ordering::Relaxed);
    }
    #[inline]
    pub fn get_copy() -> u64 {
        COPY_US.load(Ordering::Relaxed)
    }

    /// (decode, convert, copy, frame)，单位微秒
    pub fn snapshot() -> (u64, u64, u64, u64) {
        (
            DECODE_US.load(Ordering::Relaxed),
            CONVERT_US.load(Ordering::Relaxed),
            COPY_US.load(Ordering::Relaxed),
            FRAME_US.load(Ordering::Relaxed),
        )
    }

    /// 解码出来的像素格式只在变化时打一次日志：`AV_PIX_FMT_YUV420P` 说明其实在软解。
    pub fn note_pixfmt(pixfmt: i32) -> bool {
        LAST_PIXFMT.swap(pixfmt, Ordering::Relaxed) != pixfmt
    }
}

#[cfg(not(target_os = "android"))]
lazy_static::lazy_static! {
    static ref CONFIG: std::sync::Arc<std::sync::Mutex<Option<HwCodecConfig>>> = Default::default();
    static ref CONFIG_SET_BY_IPC: std::sync::Arc<std::sync::Mutex<bool>> = Default::default();
}

#[derive(Debug, Clone)]
pub struct HwRamEncoderConfig {
    pub name: String,
    pub mc_name: Option<String>,
    pub width: usize,
    pub height: usize,
    pub quality: f32,
    pub keyframe_interval: Option<usize>,
}

pub struct HwRamEncoder {
    encoder: Encoder,
    pub format: DataFormat,
    pub pixfmt: AVPixelFormat,
    bitrate: u32, //kbs
    config: HwRamEncoderConfig,
}

impl EncoderApi for HwRamEncoder {
    fn new(cfg: EncoderCfg, _i444: bool) -> ResultType<Self>
    where
        Self: Sized,
    {
        match cfg {
            EncoderCfg::HWRAM(config) => {
                let rc = Self::rate_control(&config);
                let mut bitrate =
                    Self::bitrate(&config.name, config.width, config.height, config.quality);
                bitrate = Self::check_bitrate_range(&config, bitrate);
                let gop = config.keyframe_interval.unwrap_or(DEFAULT_GOP as _) as i32;
                let ctx = EncodeContext {
                    name: config.name.clone(),
                    mc_name: config.mc_name.clone(),
                    width: config.width as _,
                    height: config.height as _,
                    pixfmt: DEFAULT_PIXFMT,
                    align: HW_STRIDE_ALIGN as _,
                    kbs: bitrate as i32,
                    fps: DEFAULT_FPS,
                    gop,
                    quality: DEFAULT_HW_QUALITY,
                    rc,
                    q: -1,
                    thread_count: codec_thread_num(16) as _, // ffmpeg's thread_count is used for cpu
                };
                let format = match Encoder::format_from_name(config.name.clone()) {
                    Ok(format) => format,
                    Err(_) => {
                        return Err(anyhow!(format!(
                            "failed to get format from name:{}",
                            config.name
                        )))
                    }
                };
                match Encoder::new(ctx.clone()) {
                    Ok(encoder) => Ok(HwRamEncoder {
                        encoder,
                        format,
                        pixfmt: ctx.pixfmt,
                        bitrate,
                        config,
                    }),
                    Err(_) => Err(anyhow!(format!("Failed to create encoder"))),
                }
            }
            _ => Err(anyhow!("encoder type mismatch")),
        }
    }

    fn encode_to_message(&mut self, input: EncodeInput, ms: i64) -> ResultType<VideoFrame> {
        let mut vf = VideoFrame::new();
        let mut frames = Vec::new();
        for frame in self
            .encode(input.yuv()?, ms)
            .with_context(|| "Failed to encode")?
        {
            frames.push(EncodedVideoFrame {
                data: Bytes::from(frame.data),
                pts: frame.pts,
                key: frame.key == 1,
                ..Default::default()
            });
        }
        if frames.len() > 0 {
            let frames = EncodedVideoFrames {
                frames: frames.into(),
                ..Default::default()
            };
            match self.format {
                DataFormat::H264 => vf.set_h264s(frames),
                DataFormat::H265 => vf.set_h265s(frames),
                _ => bail!("unsupported format: {:?}", self.format),
            }
            Ok(vf)
        } else {
            Err(anyhow!("no valid frame"))
        }
    }

    fn yuvfmt(&self) -> crate::EncodeYuvFormat {
        let pixfmt = if self.pixfmt == AVPixelFormat::AV_PIX_FMT_NV12 {
            Pixfmt::NV12
        } else {
            Pixfmt::I420
        };
        let stride = self
            .encoder
            .linesize
            .clone()
            .drain(..)
            .map(|i| i as usize)
            .collect();
        crate::EncodeYuvFormat {
            pixfmt,
            w: self.encoder.ctx.width as _,
            h: self.encoder.ctx.height as _,
            stride,
            u: self.encoder.offset[0] as _,
            v: if pixfmt == Pixfmt::NV12 {
                0
            } else {
                self.encoder.offset[1] as _
            },
        }
    }

    #[cfg(feature = "vram")]
    fn input_texture(&self) -> bool {
        false
    }

    fn set_quality(&mut self, ratio: f32) -> ResultType<()> {
        let mut bitrate = Self::bitrate(
            &self.config.name,
            self.config.width,
            self.config.height,
            ratio,
        );
        if bitrate > 0 {
            bitrate = Self::check_bitrate_range(&self.config, bitrate);
            self.apply_bitrate(bitrate)?;
        }
        self.config.quality = ratio;
        Ok(())
    }

    fn set_bitrate_kbps(&mut self, kbps: u32) -> ResultType<()> {
        let bitrate = Self::check_bitrate_range(&self.config, kbps.max(1));
        self.apply_bitrate(bitrate)?;
        Ok(())
    }

    fn bitrate(&self) -> u32 {
        self.bitrate
    }

    fn support_changing_quality(&self) -> bool {
        ["vaapi"].iter().all(|&x| !self.config.name.contains(x))
    }

    fn latency_free(&self) -> bool {
        ["mediacodec", "videotoolbox"]
            .iter()
            .all(|&x| !self.config.name.contains(x))
    }

    fn is_hardware(&self) -> bool {
        true
    }

    fn disable(&self) {
        HwCodecConfig::clear(false, true);
    }
}

impl HwRamEncoder {
    /// VideoToolbox（h264_videotoolbox / hevc_videotoolbox）的 ffmpeg 编码器只在打开时
    /// 读取 avctx->bit_rate 配置 AverageBitRate，运行期改 c->bit_rate 不会生效，
    /// 所以对 videotoolbox 只能按新码率重建编码会话，其它编码器仍走热更新。
    fn needs_rebuild_on_bitrate_change(&self) -> bool {
        self.config.name.contains("videotoolbox")
    }

    fn apply_bitrate(&mut self, bitrate: u32) -> ResultType<()> {
        if self.needs_rebuild_on_bitrate_change() {
            return self.rebuild_with_bitrate(bitrate);
        }
        self.encoder.set_bitrate(bitrate as _).ok();
        self.bitrate = bitrate;
        Ok(())
    }

    fn rebuild_with_bitrate(&mut self, bitrate: u32) -> ResultType<()> {
        log::info!(
            "rebuild encoder {} at {} kbps (old {} kbps) for dynamic bitrate",
            self.config.name,
            bitrate,
            self.bitrate
        );
        let config = self.config.clone();
        let rc = Self::rate_control(&config);
        let gop = config.keyframe_interval.unwrap_or(DEFAULT_GOP as _) as i32;
        let ctx = EncodeContext {
            name: config.name.clone(),
            mc_name: config.mc_name.clone(),
            width: config.width as _,
            height: config.height as _,
            pixfmt: DEFAULT_PIXFMT,
            align: HW_STRIDE_ALIGN as _,
            kbs: bitrate as i32,
            fps: DEFAULT_FPS,
            gop,
            quality: DEFAULT_HW_QUALITY,
            rc,
            q: -1,
            thread_count: codec_thread_num(16) as _,
        };
        let encoder = Encoder::new(ctx.clone())
            .map_err(|_| anyhow!(format!("Failed to create encoder at {} kbps", bitrate)))?;
        self.encoder = encoder;
        self.pixfmt = ctx.pixfmt;
        self.bitrate = bitrate;
        Ok(())
    }

    pub fn try_get(format: CodecFormat) -> Option<CodecInfo> {
        let mut info = None;
        let best = CodecInfo::prioritized(HwCodecConfig::get().ram_encode);
        match format {
            CodecFormat::H264 => {
                if let Some(v) = best.h264 {
                    info = Some(v);
                }
            }
            CodecFormat::H265 => {
                if let Some(v) = best.h265 {
                    info = Some(v);
                }
            }
            _ => {}
        }
        info
    }

    pub fn encode(&mut self, yuv: &[u8], ms: i64) -> ResultType<Vec<EncodeFrame>> {
        match self.encoder.encode(yuv, ms) {
            Ok(v) => {
                let mut data = Vec::<EncodeFrame>::new();
                data.append(v);
                Ok(data)
            }
            Err(code) => Err(anyhow!("RAM encode failed: {}", code)),
        }
    }

    fn rate_control(_config: &HwRamEncoderConfig) -> RateControl {
        #[cfg(target_os = "android")]
        if _config.name.contains("mediacodec") {
            return RC_VBR;
        }
        RC_CBR
    }

    pub fn bitrate(name: &str, width: usize, height: usize, ratio: f32) -> u32 {
        Self::calc_bitrate(width, height, ratio, name.contains("h264"))
    }

    pub fn calc_bitrate(width: usize, height: usize, ratio: f32, h264: bool) -> u32 {
        let base = base_bitrate(width as _, height as _) as f32 * ratio;
        let threshold = 2000.0;
        let decay_rate = 0.001; // 1000 * 0.001 = 1
        let factor: f32 = if cfg!(target_os = "android") {
            // https://stackoverflow.com/questions/26110337/what-are-valid-bit-rates-to-set-for-mediacodec?rq=3
            if base > threshold {
                1.0 + 4.0 / (1.0 + (base - threshold) * decay_rate)
            } else {
                5.0
            }
        } else if h264 {
            if base > threshold {
                1.0 + 1.0 / (1.0 + (base - threshold) * decay_rate)
            } else {
                2.0
            }
        } else {
            if base > threshold {
                1.0 + 0.5 / (1.0 + (base - threshold) * decay_rate)
            } else {
                1.5
            }
        };
        (base * factor) as u32
    }

    pub fn check_bitrate_range(_config: &HwRamEncoderConfig, bitrate: u32) -> u32 {
        #[cfg(target_os = "android")]
        if _config.name.contains("mediacodec") {
            let info = crate::android::ffi::get_codec_info();
            if let Some(info) = info {
                if let Some(codec) = info
                    .codecs
                    .iter()
                    .find(|c| Some(c.name.clone()) == _config.mc_name && c.is_encoder)
                {
                    if codec.max_bitrate > codec.min_bitrate {
                        if bitrate > codec.max_bitrate {
                            return codec.max_bitrate;
                        }
                        if bitrate < codec.min_bitrate {
                            return codec.min_bitrate;
                        }
                    }
                }
            }
        }
        bitrate
    }
}

/// 硬件解码器在本机建过一次就失败过（例如 VideoToolbox 被系统拒绝）。
///
/// 一帧都还没解就往 VT 上撞的代价是一次 `av_hwdevice_ctx_create` + `avcodec_open2`，
/// 连不上还会让这条 display 黑屏，所以失败一次之后就固定走软解，只在日志里留一条 warn。
static HWDECODE_UNSUPPORTED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// KgdDesk: macOS 上的 VideoToolbox 零拷贝纹理通路总闸。
///
/// 打开后 `HwRamDecoder` 创建时会让 ffmpeg 保留 GPU 上的 CVPixelBuffer
/// （不做 `av_hwframe_transfer_data`），解码耗时从 ~16ms/帧 降到 ~5ms/帧；
/// 像素缓冲直接交给 Flutter 纹理在 GPU 上转 BGRA。插件符号不存在、
/// 或者在用软渲染时保持关闭，走原来的「GPU→内存→libyuv→内存」路径。
static ZERO_COPY_ENABLED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

#[inline]
pub fn set_zerocopy_enabled(enabled: bool) {
    ZERO_COPY_ENABLED.store(enabled, std::sync::atomic::Ordering::Relaxed);
}

#[inline]
pub fn zerocopy_enabled() -> bool {
    cfg!(target_os = "macos") && ZERO_COPY_ENABLED.load(std::sync::atomic::Ordering::Relaxed)
}

pub struct HwRamDecoder {
    decoder: Decoder,
    pub info: CodecInfo,
}

impl HwRamDecoder {
    pub fn try_get(format: CodecFormat) -> Option<CodecInfo> {
        let mut info = None;
        let soft = CodecInfo::soft();
        match format {
            CodecFormat::H264 => {
                if let Some(v) = soft.h264 {
                    info = Some(v);
                }
            }
            CodecFormat::H265 => {
                if let Some(v) = soft.h265 {
                    info = Some(v);
                }
            }
            _ => {}
        }
        if HWDECODE_UNSUPPORTED.load(std::sync::atomic::Ordering::Relaxed) {
            return info;
        }
        if enable_hwcodec_option() {
            let best = CodecInfo::prioritized(HwCodecConfig::get().ram_decode);
            match format {
                CodecFormat::H264 => {
                    if let Some(v) = best.h264 {
                        info = Some(v);
                    }
                }
                CodecFormat::H265 => {
                    if let Some(v) = best.h265 {
                        info = Some(v);
                    }
                }
                _ => {}
            }
        }
        info
    }

    fn open(info: CodecInfo, format: CodecFormat) -> ResultType<Self> {
        let hardware = info.hwdevice != hwcodec::ffmpeg::AVHWDeviceType::AV_HWDEVICE_TYPE_NONE;
        let (name, device) = (info.name.clone(), info.hwdevice.clone());
        let zero_copy = hardware && zerocopy_enabled();
        let ctx = DecodeContext {
            name: info.name.clone(),
            device_type: info.hwdevice.clone(),
            thread_count: crate::codec::decoder_thread_num(16) as _,
            zero_copy,
        };
        match Decoder::new(ctx) {
            Ok(decoder) => {
                log::info!(
                    "decoder ready: {} codec={:?} device={:?} ({}{})",
                    name,
                    format,
                    device,
                    if hardware {
                        "硬件解码"
                    } else {
                        "软件解码"
                    },
                    if zero_copy { "，零拷贝纹理" } else { "" }
                );
                Ok(HwRamDecoder { decoder, info })
            }
            Err(_) => Err(anyhow!(format!("Failed to create {:?} decoder", format))),
        }
    }

    pub fn new(format: CodecFormat) -> ResultType<Self> {
        let info = HwRamDecoder::try_get(format);
        log::info!("try create {info:?} ram decoder");
        let Some(info) = info else {
            bail!("unsupported format: {:?}", format);
        };
        let hardware = info.hwdevice != hwcodec::ffmpeg::AVHWDeviceType::AV_HWDEVICE_TYPE_NONE;
        match Self::open(info.clone(), format) {
            Ok(decoder) => Ok(decoder),
            Err(e) => {
                if hardware {
                    // 硬件解码上下文建不起来（系统版本太低、越狱环境、VT 被限流等）。
                    // 如果不兜底，这条 display 会一直黑屏——宁可软解。
                    // 记下这次失败，避免每个 display / 每次重连都去撞一次 VT。
                    log::warn!(
                        "hardware decoder {:?} ({:?}) unavailable: {}, falling back to software",
                        info.name,
                        info.hwdevice,
                        e
                    );
                    HWDECODE_UNSUPPORTED.store(true, std::sync::atomic::Ordering::Relaxed);
                    let soft = match format {
                        CodecFormat::H264 => CodecInfo::soft().h264,
                        CodecFormat::H265 => CodecInfo::soft().h265,
                        _ => None,
                    };
                    if let Some(soft) = soft {
                        return Self::open(soft, format);
                    }
                }
                HwCodecConfig::clear(false, false);
                Err(e)
            }
        }
    }
    /// KgdDesk：解码出错（丢参考帧 / POC 错 / 解码器停在待排空状态）后按原配置重建
    /// ffmpeg 解码上下文，避免后续包连续报 EAGAIN 把整条解码链拖死。
    pub fn reset_decoder(&mut self) -> ResultType<()> {
        let ctx = self.decoder.ctx.clone();
        match Decoder::new(ctx) {
            Ok(decoder) => {
                self.decoder = decoder;
                Ok(())
            }
            Err(_) => Err(anyhow!("failed to reset hwram decoder")),
        }
    }
    pub fn decode<'a>(&'a mut self, data: &[u8]) -> ResultType<Vec<HwRamDecoderImage<'a>>> {
        let start = std::time::Instant::now();
        let ret = match self.decoder.decode(data) {
            Ok(v) => Ok(v.iter().map(|f| HwRamDecoderImage { frame: f }).collect()),
            Err(e) => Err(anyhow!(e)),
        };
        perf::set_decode(start.elapsed().as_micros() as _);
        ret
    }
}

pub struct HwRamDecoderImage<'a> {
    frame: &'a DecodeFrame,
}

impl HwRamDecoderImage<'_> {
    // rgb [in/out] fmt and stride must be set in ImageRgb
    pub fn to_fmt(&self, rgb: &mut ImageRgb, i420: &mut Vec<u8>) -> ResultType<()> {
        // 只在像素格式变化时打一次：`AV_PIX_FMT_YUV420P` 表示这条流其实是软解，
        // `NV12` 才是 VideoToolbox 硬解出来的（硬解帧 transfer 到内存后就是 NV12）。
        if perf::note_pixfmt(self.frame.pixfmt as i32) {
            log::info!(
                "hwram frame: pixfmt {:?} {}x{}",
                self.frame.pixfmt,
                self.frame.width,
                self.frame.height
            );
        }
        // 零拷贝帧：解码器把 CVPixelBuffer 直接带了出来，这里不做任何像素搬运，
        // 只把指针挂到 ImageRgb 上，由 Flutter 纹理在 GPU 上转 BGRA。
        let pb = self.frame.take_cv_pixbuf();
        if pb != 0 {
            rgb.w = self.frame.width as _;
            rgb.h = self.frame.height as _;
            rgb.set_hw_pixbuf(pb);
            perf::set_convert(0);
            return Ok(());
        }
        let start = std::time::Instant::now();
        // 普通内存帧：清掉上一帧可能残留的零拷贝标记，避免上层误判
        if rgb.hw_frame || rgb.hw_pixbuf != 0 {
            rgb.clear_hw_pixbuf();
        }
        let ret = self.to_fmt_inner(rgb, i420);
        perf::set_convert(start.elapsed().as_micros() as _);
        ret
    }

    fn to_fmt_inner(&self, rgb: &mut ImageRgb, i420: &mut Vec<u8>) -> ResultType<()> {
        let frame = self.frame;
        let width = frame.width;
        let height = frame.height;
        rgb.w = width as _;
        rgb.h = height as _;
        let dst_align = rgb.align();
        let bytes_per_row = (rgb.w * 4 + dst_align - 1) & !(dst_align - 1);
        rgb.raw.resize(rgb.h * bytes_per_row, 0);
        match frame.pixfmt {
            AVPixelFormat::AV_PIX_FMT_NV12 => {
                // I420ToARGB is much faster than NV12ToARGB in tests on Windows
                if cfg!(windows) {
                    let Ok((linesize_i420, offset_i420, len_i420)) = ffmpeg_linesize_offset_length(
                        AVPixelFormat::AV_PIX_FMT_YUV420P,
                        width as _,
                        height as _,
                        HW_STRIDE_ALIGN,
                    ) else {
                        bail!("failed to get i420 linesize, offset, length");
                    };
                    i420.resize(len_i420 as _, 0);
                    let i420_offset_y = unsafe { i420.as_ptr().add(0) as _ };
                    let i420_offset_u = unsafe { i420.as_ptr().add(offset_i420[0] as _) as _ };
                    let i420_offset_v = unsafe { i420.as_ptr().add(offset_i420[1] as _) as _ };
                    call_yuv!(NV12ToI420(
                        frame.data[0].as_ptr(),
                        frame.linesize[0],
                        frame.data[1].as_ptr(),
                        frame.linesize[1],
                        i420_offset_y,
                        linesize_i420[0],
                        i420_offset_u,
                        linesize_i420[1],
                        i420_offset_v,
                        linesize_i420[2],
                        width,
                        height,
                    ));
                    let f = match rgb.fmt() {
                        ImageFormat::ARGB => I420ToARGB,
                        ImageFormat::ABGR => I420ToABGR,
                        _ => bail!("unsupported format: {:?} -> {:?}", frame.pixfmt, rgb.fmt()),
                    };
                    call_yuv!(f(
                        i420_offset_y,
                        linesize_i420[0],
                        i420_offset_u,
                        linesize_i420[1],
                        i420_offset_v,
                        linesize_i420[2],
                        rgb.raw.as_mut_ptr(),
                        bytes_per_row as _,
                        width,
                        height,
                    ));
                } else {
                    let f = match rgb.fmt() {
                        ImageFormat::ARGB => NV12ToARGB,
                        ImageFormat::ABGR => NV12ToABGR,
                        _ => bail!("unsupported format: {:?} -> {:?}", frame.pixfmt, rgb.fmt()),
                    };
                    call_yuv!(f(
                        frame.data[0].as_ptr(),
                        frame.linesize[0],
                        frame.data[1].as_ptr(),
                        frame.linesize[1],
                        rgb.raw.as_mut_ptr(),
                        bytes_per_row as _,
                        width,
                        height,
                    ));
                }
            }
            // 零拷贝帧在 to_fmt 里已经提前返回，不走 libyuv；这里只是兜底
            AVPixelFormat::AV_PIX_FMT_VIDEOTOOLBOX => {
                bail!("videotoolbox frame without zero-copy handoff");
            }
            AVPixelFormat::AV_PIX_FMT_YUV420P => {
                let f = match rgb.fmt() {
                    ImageFormat::ARGB => I420ToARGB,
                    ImageFormat::ABGR => I420ToABGR,
                    _ => bail!("unsupported format: {:?} -> {:?}", frame.pixfmt, rgb.fmt()),
                };
                call_yuv!(f(
                    frame.data[0].as_ptr(),
                    frame.linesize[0],
                    frame.data[1].as_ptr(),
                    frame.linesize[1],
                    frame.data[2].as_ptr(),
                    frame.linesize[2],
                    rgb.raw.as_mut_ptr(),
                    bytes_per_row as _,
                    width,
                    height,
                ));
            }
        }
        Ok(())
    }
}

#[cfg(target_os = "android")]
fn get_mime_type(codec: DataFormat) -> &'static str {
    match codec {
        DataFormat::VP8 => "video/x-vnd.on2.vp8",
        DataFormat::VP9 => "video/x-vnd.on2.vp9",
        DataFormat::AV1 => "video/av01",
        DataFormat::H264 => "video/avc",
        DataFormat::H265 => "video/hevc",
    }
}

#[derive(Debug, Default, Serialize, Deserialize, Clone)]
pub struct HwCodecConfig {
    #[serde(default)]
    pub signature: u64,
    #[serde(default)]
    pub ram_encode: Vec<CodecInfo>,
    #[serde(default)]
    pub ram_decode: Vec<CodecInfo>,
    #[cfg(feature = "vram")]
    #[serde(default)]
    pub vram_encode: Vec<hwcodec::vram::FeatureContext>,
    #[cfg(feature = "vram")]
    #[serde(default)]
    pub vram_decode: Vec<hwcodec::vram::DecodeContext>,
}

// HwCodecConfig2 is used to store the config in json format,
// confy can't serde HwCodecConfig successfully if the non-first struct Vec is empty due to old toml version.
// struct T { a: Vec<A>, b: Vec<String>} will fail if b is empty, but struct T { a: Vec<String>, b: Vec<String>} is ok.
#[derive(Debug, Default, Serialize, Deserialize, Clone)]
struct HwCodecConfig2 {
    #[serde(default)]
    pub config: String,
}

// ipc server process start check process once, other process get from ipc server once
// install: --server start check process, check process send to --server,  ui get from --server
// portable: ui start check process, check process send to ui
// sciter and unilink: get from ipc server
impl HwCodecConfig {
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    pub fn set(config: String) {
        let config = serde_json::from_str(&config).unwrap_or_default();
        log::info!("set hwcodec config");
        log::debug!("{config:?}");
        #[cfg(any(windows, target_os = "macos"))]
        hbb_common::config::common_store(
            &HwCodecConfig2 {
                config: serde_json::to_string_pretty(&config).unwrap_or_default(),
            },
            "_hwcodec",
        );
        *CONFIG.lock().unwrap() = Some(config);
        *CONFIG_SET_BY_IPC.lock().unwrap() = true;
    }

    pub fn get() -> HwCodecConfig {
        #[cfg(target_os = "android")]
        {
            let info = crate::android::ffi::get_codec_info();
            log::info!("all codec info: {info:?}");
            struct T {
                name_prefix: &'static str,
                data_format: DataFormat,
            }
            let ts = vec![
                T {
                    name_prefix: "h264",
                    data_format: DataFormat::H264,
                },
                T {
                    name_prefix: "hevc",
                    data_format: DataFormat::H265,
                },
            ];
            let mut e = vec![];
            if let Some(info) = info {
                ts.iter().for_each(|t| {
                    let codecs: Vec<_> = info
                        .codecs
                        .iter()
                        .filter(|c| {
                            c.is_encoder
                                && c.mime_type.as_str() == get_mime_type(t.data_format)
                                && c.nv12
                                && c.hw == Some(true) //only use hardware codec
                        })
                        .collect();
                    let screen_wh = std::cmp::max(info.w, info.h);
                    let mut best = None;
                    if let Some(codec) = codecs
                        .iter()
                        .find(|c| c.max_width >= screen_wh && c.max_height >= screen_wh)
                    {
                        best = Some(codec.name.clone());
                    } else {
                        // find the max resolution
                        let mut max_area = 0;
                        for codec in codecs.iter() {
                            if codec.max_width * codec.max_height > max_area {
                                best = Some(codec.name.clone());
                                max_area = codec.max_width * codec.max_height;
                            }
                        }
                    }
                    if let Some(best) = best {
                        e.push(CodecInfo {
                            name: format!("{}_mediacodec", t.name_prefix),
                            mc_name: Some(best),
                            format: t.data_format,
                            hwdevice: hwcodec::ffmpeg::AVHWDeviceType::AV_HWDEVICE_TYPE_NONE,
                            priority: 0,
                        });
                    }
                });
            }
            log::debug!("e: {e:?}");
            HwCodecConfig {
                ram_encode: e,
                ..Default::default()
            }
        }
        #[cfg(any(windows, target_os = "macos"))]
        {
            let config = CONFIG.lock().unwrap().clone();
            match config {
                Some(c) => c,
                None => {
                    log::info!("try load cached hwcodec config");
                    let c = hbb_common::config::common_load::<HwCodecConfig2>("_hwcodec");
                    let c: HwCodecConfig = serde_json::from_str(&c.config).unwrap_or_default();
                    let new_signature = hwcodec::common::get_gpu_signature();
                    if c.signature == new_signature {
                        log::debug!("load cached hwcodec config: {c:?}");
                        *CONFIG.lock().unwrap() = Some(c.clone());
                        c
                    } else {
                        log::info!(
                            "gpu signature changed, {} -> {}",
                            c.signature,
                            new_signature
                        );
                        HwCodecConfig::default()
                    }
                }
            }
        }
        #[cfg(target_os = "linux")]
        {
            CONFIG.lock().unwrap().clone().unwrap_or_default()
        }
        #[cfg(target_os = "ios")]
        {
            // KgdDesk：iPadOS 以前这里返回 `default()`，也就是 `ram_decode` 为空，
            // `HwRamDecoder::try_get` 只能拿到 `CodecInfo::soft()`（name=hevc/h264，
            // hwdevice=NONE），于是永远软解。现在直接把 VideoToolbox 报上去——
            // iOS 上每台设备都有硬件 HEVC/H.264 解码器（A 系列与 M 系列均支持）。
            //
            // 不去调 `Decoder::available_decoders()` 做探测：那个函数只枚举
            // linux/windows/macos，iOS 上是空的，而且探测本身要解一段 720p 测试流，
            // 放在连接路径上会拖慢首帧。真不可用时由 `HwRamDecoder::new` 退回软解。
            use hwcodec::ffmpeg::AVHWDeviceType;
            HwCodecConfig {
                ram_decode: vec![
                    CodecInfo {
                        name: "h264".to_owned(),
                        mc_name: None,
                        format: DataFormat::H264,
                        // Priority::Best == 0
                        priority: 0,
                        hwdevice: AVHWDeviceType::AV_HWDEVICE_TYPE_VIDEOTOOLBOX,
                    },
                    CodecInfo {
                        name: "hevc".to_owned(),
                        mc_name: None,
                        format: DataFormat::H265,
                        priority: 0,
                        hwdevice: AVHWDeviceType::AV_HWDEVICE_TYPE_VIDEOTOOLBOX,
                    },
                ],
                ..Default::default()
            }
        }
    }

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    pub fn get_set_value() -> Option<HwCodecConfig> {
        let set = CONFIG_SET_BY_IPC.lock().unwrap().clone();
        if set {
            CONFIG.lock().unwrap().clone()
        } else {
            None
        }
    }

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    pub fn already_set() -> bool {
        CONFIG_SET_BY_IPC.lock().unwrap().clone()
    }

    pub fn clear(vram: bool, encode: bool) {
        log::info!("clear hwcodec config, vram: {vram}, encode: {encode}");
        #[cfg(target_os = "android")]
        crate::android::ffi::clear_codec_info();
        #[cfg(not(target_os = "android"))]
        {
            let mut c = CONFIG.lock().unwrap();
            if let Some(c) = c.as_mut() {
                if vram {
                    #[cfg(feature = "vram")]
                    if encode {
                        c.vram_encode = vec![];
                    } else {
                        c.vram_decode = vec![];
                    }
                } else {
                    if encode {
                        c.ram_encode = vec![];
                    } else {
                        c.ram_decode = vec![];
                    }
                }
            }
        }
        crate::codec::Encoder::update(crate::codec::EncodingUpdate::Check);
    }
}

pub fn check_available_hwcodec() -> String {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    hwcodec::common::setup_parent_death_signal();
    let ctx = EncodeContext {
        name: String::from(""),
        mc_name: None,
        width: 1280,
        height: 720,
        pixfmt: DEFAULT_PIXFMT,
        align: HW_STRIDE_ALIGN as _,
        kbs: 1000,
        fps: DEFAULT_FPS,
        gop: DEFAULT_GOP,
        quality: DEFAULT_HW_QUALITY,
        rc: RC_CBR,
        q: -1,
        thread_count: 4,
    };
    #[cfg(feature = "vram")]
    let vram = crate::vram::check_available_vram();
    #[cfg(feature = "vram")]
    let vram_string = vram.2;
    #[cfg(not(feature = "vram"))]
    let vram_string = "".to_owned();
    let c = HwCodecConfig {
        ram_encode: Encoder::available_encoders(ctx, Some(vram_string)),
        ram_decode: Decoder::available_decoders(),
        #[cfg(feature = "vram")]
        vram_encode: vram.0,
        #[cfg(feature = "vram")]
        vram_decode: vram.1,
        signature: hwcodec::common::get_gpu_signature(),
    };
    log::debug!("{c:?}");
    serde_json::to_string(&c).unwrap_or_default()
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub fn start_check_process() {
    if !enable_hwcodec_option() || HwCodecConfig::already_set() {
        return;
    }
    use hbb_common::allow_err;
    use std::sync::Once;
    let f = || {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(_) = exe.file_name().to_owned() {
                let arg = "--check-hwcodec-config";
                if let Ok(mut child) = std::process::Command::new(exe).arg(arg).spawn() {
                    #[cfg(windows)]
                    hwcodec::common::child_exit_when_parent_exit(child.id());
                    // wait up to 30 seconds, it maybe slow on windows startup for poorly performing machines
                    for _ in 0..30 {
                        std::thread::sleep(std::time::Duration::from_secs(1));
                        if let Ok(Some(_)) = child.try_wait() {
                            break;
                        }
                    }
                    allow_err!(child.kill());
                    std::thread::sleep(std::time::Duration::from_millis(30));
                    match child.try_wait() {
                        Ok(Some(status)) => {
                            log::info!("Check hwcodec config, exit with: {status}")
                        }
                        Ok(None) => {
                            log::info!(
                                "Check hwcodec config, status not ready yet, let's really wait"
                            );
                            let res = child.wait();
                            log::info!("Check hwcodec config, wait result: {res:?}");
                        }
                        Err(e) => {
                            log::error!("Check hwcodec config, error attempting to wait: {e}")
                        }
                    }
                }
            }
        };
    };
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        std::thread::spawn(f);
    });
}

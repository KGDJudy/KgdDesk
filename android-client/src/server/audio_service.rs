// both soundio and cpal use wasapi on windows and coreaudio on mac, they do not support loopback.
// libpulseaudio support loopback because pulseaudio is a standalone audio service with some
// configuration, but need to install the library and start the service on OS, not a good choice.
// windows: https://docs.microsoft.com/en-us/windows/win32/coreaudio/loopback-recording
// mac: https://github.com/mattingalls/Soundflower
// https://docs.microsoft.com/en-us/windows/win32/api/audioclient/nn-audioclient-iaudioclient
// https://github.com/ExistentialAudio/BlackHole

// if pactl not work, please run
// sudo apt-get --purge --reinstall install pulseaudio
// https://askubuntu.com/questions/403416/how-to-listen-live-sounds-from-input-from-external-sound-card
// https://wiki.debian.org/audio-loopback
// https://github.com/krruzic/pulsectl

use super::*;
#[cfg(audio_cpal)]
use hbb_common::anyhow::anyhow;
#[cfg(any(linux_desktop, target_os = "android"))]
use magnum_opus::Application::LowDelay;
use magnum_opus::{Channels::*, Encoder};
use std::sync::atomic::{AtomicBool, Ordering};

pub const NAME: &'static str = "audio";
pub const AUDIO_DATA_SIZE_U8: usize = 960 * 4; // 10ms in 48000 stereo
static RESTARTING: AtomicBool = AtomicBool::new(false);

lazy_static::lazy_static! {
    static ref VOICE_CALL_INPUT_DEVICE: Arc::<Mutex::<Option<String>>> = Default::default();
}

#[cfg(all(audio_cpal, not(target_os = "android")))]
pub fn new() -> GenericService {
    let svc = EmptyExtraFieldService::new(NAME.to_owned(), true);
    GenericService::repeat::<cpal_impl::State, _, _>(&svc.clone(), 33, cpal_impl::run);
    svc.sp
}

#[cfg(any(linux_desktop, target_os = "android"))]
pub fn new() -> GenericService {
    let svc = EmptyExtraFieldService::new(NAME.to_owned(), true);
    GenericService::run(&svc.clone(), pa_impl::run);
    svc.sp
}

/// OHOS / KaihongOS：用 AVScreenCapture 的「内录」原始流（OH_ALL_PLAYBACK）拿系统播放音频的
/// PCM，再走 magnum_opus 编码（与 Android/桌面相同的 AudioFrame 协议）。
#[cfg(target_env = "ohos")]
pub fn new() -> GenericService {
    let svc = EmptyExtraFieldService::new(NAME.to_owned(), true);
    GenericService::run(&svc.clone(), ohos_impl::run);
    svc.sp
}

#[cfg(target_env = "ohos")]
mod ohos_impl {
    use super::*;
    use magnum_opus::{Channels::*, Encoder};
    use std::ffi::c_void;
    use std::sync::mpsc::{self, SyncSender};

    const SAMPLE_RATE: u32 = 48000;
    const OH_CAPTURE_HOME_SCREEN: i32 = 0;
    const OH_ORIGINAL_STREAM: i32 = 0;
    const OH_ALL_PLAYBACK: i32 = 2; // OH_AudioCaptureSourceType::OH_ALL_PLAYBACK
    const OH_VIDEO_SOURCE_SURFACE_RGBA: i32 = 2;
    const BUFFERTYPE_VIDEO: i32 = 0;
    const BUFFERTYPE_AUDIO_INNER: i32 = 1;
    const TARGET_SAMPLES: usize = 960 * 2; // 20ms 48k 双声道

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct AudioCaptureInfo {
        sample_rate: i32,
        channels: i32,
        source: i32,
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct AudioEncInfo {
        bitrate: i32,
        codecformat: i32,
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct AudioInfo {
        mic_cap_info: AudioCaptureInfo,
        inner_cap_info: AudioCaptureInfo,
        audio_enc_info: AudioEncInfo,
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct VideoCaptureInfo {
        display_id: u64,
        mission_ids: *mut i32,
        mission_ids_len: i32,
        width: i32,
        height: i32,
        video_source: i32,
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct VideoEncInfo {
        codec: i32,
        bitrate: i32,
        frame_rate: i32,
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct VideoInfo {
        cap: VideoCaptureInfo,
        enc: VideoEncInfo,
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct RecorderInfo {
        url: *mut std::ffi::c_char,
        url_len: u32,
        file_format: i32,
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct ScreenCaptureConfig {
        capture_mode: i32,
        data_type: i32,
        audio_info: AudioInfo,
        video_info: VideoInfo,
        recorder_info: RecorderInfo,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct CodecBufferAttr {
        pts: i64,
        size: i32,
        offset: i32,
        flags: u32,
    }

    type OnBufferAvailable = unsafe extern "C" fn(*mut c_void, *mut c_void, i32, i64, *mut c_void);

    // 运行时 dlopen（缺库时只让音频不可用，不影响进程启动）
    struct Api {
        create: unsafe extern "C" fn() -> *mut c_void,
        init: unsafe extern "C" fn(*mut c_void, ScreenCaptureConfig) -> i32,
        start: unsafe extern "C" fn(*mut c_void) -> i32,
        stop: unsafe extern "C" fn(*mut c_void) -> i32,
        release: unsafe extern "C" fn(*mut c_void) -> i32,
        set_data: unsafe extern "C" fn(*mut c_void, Option<OnBufferAvailable>, *mut c_void) -> i32,
        set_mic: unsafe extern "C" fn(*mut c_void, bool) -> i32,
        buf_attr: unsafe extern "C" fn(*mut c_void, *mut CodecBufferAttr) -> i32,
        buf_addr: unsafe extern "C" fn(*mut c_void) -> *mut u8,
        buf_capacity: unsafe extern "C" fn(*mut c_void) -> i32,
        buf_destroy: unsafe extern "C" fn(*mut c_void) -> i32,
    }
    static API: std::sync::OnceLock<Option<Api>> = std::sync::OnceLock::new();
    extern "C" {
        fn dlopen(filename: *const std::ffi::c_char, flags: i32) -> *mut c_void;
        fn dlsym(handle: *mut c_void, symbol: *const std::ffi::c_char) -> *mut c_void;
    }
    fn api() -> Option<&'static Api> {
        API.get_or_init(|| unsafe {
            let hc = dlopen(b"libnative_avscreen_capture.so\0".as_ptr() as *const _, 1);
            let hm = dlopen(b"libnative_media_core.so\0".as_ptr() as *const _, 1);
            if hc.is_null() || hm.is_null() {
                log::warn!("OHOS audio: AVScreenCapture NDK 不可用");
                return None;
            }
            macro_rules! sym {
                ($h:expr, $name:literal) => {{
                    let p = dlsym($h, concat!($name, "\0").as_ptr() as *const _);
                    if p.is_null() {
                        return None;
                    }
                    std::mem::transmute(p)
                }};
            }
            Some(Api {
                create: sym!(hc, "OH_AVScreenCapture_Create"),
                init: sym!(hc, "OH_AVScreenCapture_Init"),
                start: sym!(hc, "OH_AVScreenCapture_StartScreenCapture"),
                stop: sym!(hc, "OH_AVScreenCapture_StopScreenCapture"),
                release: sym!(hc, "OH_AVScreenCapture_Release"),
                set_data: sym!(hc, "OH_AVScreenCapture_SetDataCallback"),
                set_mic: sym!(hc, "OH_AVScreenCapture_SetMicrophoneEnabled"),
                buf_attr: sym!(hm, "OH_AVBuffer_GetBufferAttr"),
                buf_addr: sym!(hm, "OH_AVBuffer_GetAddr"),
                buf_capacity: sym!(hm, "OH_AVBuffer_GetCapacity"),
                buf_destroy: sym!(hm, "OH_AVBuffer_Destroy"),
            })
        })
        .as_ref()
    }

    unsafe extern "C" fn on_buffer_available(
        _capture: *mut c_void,
        buffer: *mut c_void,
        buffer_type: i32,
        _timestamp: i64,
        user_data: *mut c_void,
    ) {
        if buffer.is_null() {
            return;
        }
        let Some(api) = api() else {
            return;
        };
        if buffer_type == BUFFERTYPE_AUDIO_INNER {
            let mut attr = CodecBufferAttr {
                pts: 0,
                size: 0,
                offset: 0,
                flags: 0,
            };
            let mut size = if (api.buf_attr)(buffer, &mut attr) == 0 {
                attr.size
            } else {
                0
            };
            if size <= 0 {
                size = (api.buf_capacity)(buffer);
            }
            let addr = (api.buf_addr)(buffer);
            if size > 0 && !addr.is_null() {
                if let Some(tx) = (user_data as *const SyncSender<Vec<u8>>).as_ref() {
                    let mut data = vec![0u8; size as usize];
                    std::ptr::copy_nonoverlapping(addr, data.as_mut_ptr(), size as usize);
                    let _ = tx.try_send(data);
                }
            }
        }
        let _ = BUFFERTYPE_VIDEO;
        let _ = (api.buf_destroy)(buffer);
    }

    fn display_size() -> (i32, i32) {
        if let Some((w, h)) = crate::platform::primary_display_size() {
            return (w, h);
        }
        (1920, 1080)
    }

    pub fn run(sp: EmptyExtraFieldService) -> ResultType<()> {
        RESTARTING.store(false, Ordering::SeqCst);
        let mut encoder = AudioEncoder::new(Encoder::new(
            SAMPLE_RATE,
            Stereo,
            magnum_opus::Application::LowDelay,
        )?);
        let (w, h) = display_size();
        let (tx, rx) = mpsc::sync_channel::<Vec<u8>>(64);
        let tx_box = Box::new(tx);
        let user_data = &*tx_box as *const SyncSender<Vec<u8>> as *mut c_void;

        let Some(api) = api() else {
            hbb_common::bail!("OHOS 缺少 AVScreenCapture NDK 库（音频内录不可用）");
        };
        let capture = unsafe { (api.create)() };
        if capture.is_null() {
            hbb_common::bail!("OH_AVScreenCapture_Create 失败（音频内录不可用）");
        }
        unsafe {
            let cfg = ScreenCaptureConfig {
                capture_mode: OH_CAPTURE_HOME_SCREEN,
                data_type: OH_ORIGINAL_STREAM,
                audio_info: AudioInfo {
                    mic_cap_info: AudioCaptureInfo {
                        sample_rate: 48000,
                        channels: 2,
                        source: 0,
                    },
                    inner_cap_info: AudioCaptureInfo {
                        sample_rate: 48000,
                        channels: 2,
                        source: OH_ALL_PLAYBACK,
                    },
                    audio_enc_info: AudioEncInfo {
                        bitrate: 0,
                        codecformat: 0,
                    },
                },
                video_info: VideoInfo {
                    cap: VideoCaptureInfo {
                        display_id: 0,
                        mission_ids: std::ptr::null_mut(),
                        mission_ids_len: 0,
                        width: w,
                        height: h,
                        video_source: OH_VIDEO_SOURCE_SURFACE_RGBA,
                    },
                    enc: VideoEncInfo {
                        codec: 0,
                        bitrate: 0,
                        frame_rate: 0,
                    },
                },
                recorder_info: RecorderInfo {
                    url: std::ptr::null_mut(),
                    url_len: 0,
                    file_format: 0,
                },
            };
            let ret = (api.init)(capture, cfg);
            if ret != 0 {
                (api.release)(capture);
                hbb_common::bail!("OH_AVScreenCapture_Init(audio) 失败: {}", ret);
            }
            let _ = (api.set_data)(capture, Some(on_buffer_available), user_data);
            let _ = (api.set_mic)(capture, false);
            let ret = (api.start)(capture);
            if ret != 0 {
                (api.release)(capture);
                hbb_common::bail!("OH_AVScreenCapture_StartScreenCapture(audio) 失败: {}", ret);
            }
            log::info!("OHOS 音频内录已启动 (48kHz stereo, S16LE→Opus, {}x{})", w, h);
        }

        sp.snapshot(|sps| {
            sps.send(create_format_msg(SAMPLE_RATE, 2));
            Ok(())
        })?;

        let mut acc: Vec<f32> = Vec::new();
        let mut total: u64 = 0;
        let mut logged = 0u64;
        while sp.ok() && !RESTARTING.load(Ordering::SeqCst) {
            match rx.recv_timeout(std::time::Duration::from_millis(200)) {
                Ok(bytes) => {
                    // 按 S16LE 立体声解析
                    let n = bytes.len() / 2;
                    acc.reserve(n);
                    for i in 0..n {
                        let v = i16::from_le_bytes([bytes[i * 2], bytes[i * 2 + 1]]);
                        acc.push(v as f32 / 32768.0);
                    }
                    total += bytes.len() as u64;
                    if logged == 0 || total / (48000 * 4) > logged {
                        logged = total / (48000 * 4);
                        log::info!("OHOS audio captured ~{}s", logged);
                    }
                    while acc.len() >= TARGET_SAMPLES {
                        let chunk: Vec<f32> = acc.drain(..TARGET_SAMPLES).collect();
                        send_f32(&chunk, &mut encoder, &sp);
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
        unsafe {
            let _ = (api.stop)(capture);
            let _ = (api.release)(capture);
        }
        drop(tx_box);
        log::info!("OHOS 音频内录已停止，共采集 {} 字节", total);
        Ok(())
    }
}

#[inline]
pub fn get_voice_call_input_device() -> Option<String> {
    VOICE_CALL_INPUT_DEVICE.lock().unwrap().clone()
}

#[inline]
pub fn set_voice_call_input_device(device: Option<String>, set_if_present: bool) {
    if !set_if_present && VOICE_CALL_INPUT_DEVICE.lock().unwrap().is_some() {
        return;
    }

    if *VOICE_CALL_INPUT_DEVICE.lock().unwrap() == device {
        return;
    }
    *VOICE_CALL_INPUT_DEVICE.lock().unwrap() = device;
    restart();
}

#[inline]
fn get_audio_input() -> String {
    VOICE_CALL_INPUT_DEVICE
        .lock()
        .unwrap()
        .clone()
        .unwrap_or(Config::get_option("audio-input"))
}

pub fn restart() {
    log::info!("restart the audio service, freezing now...");
    if RESTARTING.load(Ordering::SeqCst) {
        return;
    }
    RESTARTING.store(true, Ordering::SeqCst);
}

#[cfg(any(linux_desktop, target_os = "android"))]
mod pa_impl {
    use super::*;

    /// Reading the sample bytes back as `f32` needs a 4-byte aligned pointer.
    /// Returns an aligned copy only when `data` is not already aligned; `None`
    /// means the caller can reinterpret `data` where it is, with no copy.
    fn align_to_32_if_needed(data: &[u8]) -> Option<hbb_common::mem::AlignedU8Vec> {
        if (data.as_ptr() as usize & 3) == 0 {
            return None;
        }
        let mut buf = hbb_common::mem::aligned_u8_vec(data.len(), 4);
        buf.extend_from_slice(data);
        Some(buf)
    }

    #[tokio::main(flavor = "current_thread")]
    pub async fn run(sp: EmptyExtraFieldService) -> ResultType<()> {
        hbb_common::sleep(0.1).await; // one moment to wait for _pa ipc
        RESTARTING.store(false, Ordering::SeqCst);
        // The `_pa` ipc is served by the cm, which is not started at a login
        // screen, so connecting there fails and logs an error every second.
        // Wait here instead; audio starts once a user logs in. Poll slowly,
        // `is_prelogin` spawns a process on every call.
        #[cfg(linux_desktop)]
        while crate::platform::is_prelogin() {
            if !sp.ok() {
                return Ok(());
            }
            hbb_common::sleep(3.).await;
        }
        #[cfg(linux_desktop)]
        let mut stream = crate::ipc::connect(1000, "_pa").await?;
        let mut encoder = AudioEncoder::new(Encoder::new(
            crate::platform::PA_SAMPLE_RATE,
            Stereo,
            LowDelay,
        )?);
        #[cfg(linux_desktop)]
        allow_err!(
            stream
                .send(&crate::ipc::Data::Config((
                    "audio-input".to_owned(),
                    Some(super::get_audio_input())
                )))
                .await
        );
        #[cfg(linux_desktop)]
        let zero_audio_frame: Vec<f32> = vec![0.; AUDIO_DATA_SIZE_U8 / 4];
        #[cfg(target_os = "android")]
        let mut android_data = vec![];
        while sp.ok() && !RESTARTING.load(Ordering::SeqCst) {
            sp.snapshot(|sps| {
                sps.send(create_format_msg(crate::platform::PA_SAMPLE_RATE, 2));
                Ok(())
            })?;

            #[cfg(linux_desktop)]
            {
                // The `_pa` peer closing surfaces as `Err` here. Dropping it left the loop polling
                // a dead socket -- one 0-byte read per poll, ready at once and never `Pending` --
                // which burned a full core for the rest of the process lifetime.
                let data = stream.next_raw().await?;
                if data.len() == 0 {
                    send_f32(&zero_audio_frame, &mut encoder, &sp);
                    continue;
                }

                if data.len() != AUDIO_DATA_SIZE_U8 {
                    continue;
                }

                let data: Vec<u8> = data.into();
                let aligned = align_to_32_if_needed(&data);
                let bytes = aligned.as_deref().unwrap_or(&data[..]);
                // SAFETY: `bytes` is 4-byte aligned (either checked above or freshly
                // allocated with align 4), and only whole f32s are read from it.
                let data = unsafe {
                    std::slice::from_raw_parts::<f32>(bytes.as_ptr() as _, bytes.len() / 4)
                };
                send_f32(data, &mut encoder, &sp);
            }

            #[cfg(target_os = "android")]
            if scrap::android::ffi::get_audio_raw(&mut android_data, &mut vec![]).is_some() {
                // Keep `android_data` as the reusable receive buffer: overwriting it with
                // an exact-capacity aligned buffer only made the next `get_audio_raw`
                // reallocate it, which dropped the alignment again.
                let aligned = align_to_32_if_needed(&android_data);
                let bytes = aligned.as_deref().unwrap_or(&android_data[..]);
                // SAFETY: `bytes` is 4-byte aligned (either checked above or freshly
                // allocated with align 4), and only whole f32s are read from it.
                let data = unsafe {
                    std::slice::from_raw_parts::<f32>(bytes.as_ptr() as _, bytes.len() / 4)
                };
                send_f32(data, &mut encoder, &sp);
            } else {
                hbb_common::sleep(0.1).await;
            }
        }
        Ok(())
    }
}

#[inline]
#[cfg(feature = "screencapturekit")]
pub fn is_screen_capture_kit_available() -> bool {
    cpal::available_hosts()
        .iter()
        .any(|host| *host == cpal::HostId::ScreenCaptureKit)
}

#[cfg(audio_cpal)]
mod audio_capture;
#[cfg(audio_cpal)]
mod audio_capture_error;
#[cfg(audio_cpal)]
mod audio_capture_queue;

#[cfg(audio_cpal)]
mod cpal_impl {
    use self::service::{Reset, ServiceSwap};
    use super::audio_capture_error::CaptureErrorHandler;
    use super::*;
    use cpal::{
        traits::{DeviceTrait, HostTrait, StreamTrait},
        Device, Host, InputCallbackInfo, SupportedStreamConfig,
    };

    lazy_static::lazy_static! {
        static ref HOST: Host = cpal::default_host();
    }

    const AUDIO_PACKETS_PER_SECOND: usize = 100;

    #[cfg(feature = "screencapturekit")]
    lazy_static::lazy_static! {
        static ref HOST_SCREEN_CAPTURE_KIT: Result<Host, cpal::HostUnavailable> = cpal::host_from_id(cpal::HostId::ScreenCaptureKit);
    }

    #[derive(Default)]
    pub struct State {
        stream: Option<ActiveCaptureStream>,
    }

    struct ActiveCaptureStream {
        stream: Option<Box<dyn StreamTrait>>,
        format: Arc<Message>,
        _encoder_worker: audio_capture_queue::CaptureEncoderWorker,
        errors: CaptureErrorHandler,
    }

    impl Drop for ActiveCaptureStream {
        fn drop(&mut self) {
            self.stream.take();
        }
    }

    impl super::service::Reset for State {
        fn reset(&mut self) {
            self.stream.take();
        }
    }

    fn run_restart(sp: EmptyExtraFieldService, state: &mut State) -> ResultType<()> {
        state.reset();
        sp.snapshot(|_sps: ServiceSwap<_>| Ok(()))?;
        match &state.stream {
            None => {
                state.stream = Some(play(&sp)?);
            }
            _ => {}
        }
        if let Some(stream) = &state.stream {
            sp.send_shared(stream.format.clone());
            #[cfg(target_os = "macos")]
            log::info!("Audio capture stream recreated; replacement format sent");
        }
        RESTARTING.store(false, Ordering::SeqCst);
        Ok(())
    }

    fn run_serv_snapshot(sp: EmptyExtraFieldService, state: &mut State) -> ResultType<()> {
        sp.snapshot(|sps| {
            match &state.stream {
                None => {
                    state.stream = Some(play(&sp)?);
                }
                _ => {}
            }
            if let Some(stream) = &state.stream {
                sps.send_shared(stream.format.clone());
            }
            Ok(())
        })?;
        Ok(())
    }

    pub fn run(sp: EmptyExtraFieldService, state: &mut State) -> ResultType<()> {
        if let Some(stream) = &state.stream {
            if stream.errors.needs_restart() {
                // Recreate on the service thread, outside the capture callbacks.
                log::warn!("Recreating audio capture stream after an error");
                super::restart();
            }
        }
        if !RESTARTING.load(Ordering::SeqCst) {
            run_serv_snapshot(sp, state)
        } else {
            run_restart(sp, state)
        }
    }

    #[derive(Clone, Copy)]
    struct CaptureFrameProcessorConfig {
        input_rate: u32,
        output_rate: u32,
        device_channel: u16,
        encode_channel: u16,
    }

    struct CaptureFrameProcessor {
        config: CaptureFrameProcessorConfig,
        resampler: Option<crate::audio_resampler::FixedFrameAudioResampler>,
        sender: audio_capture_queue::CapturePcmSender,
        rechannel_buffer: Vec<f32>,
    }

    struct CaptureStreamOutput {
        sender: audio_capture_queue::CapturePcmSender,
        sample_rate: u32,
        encode_channel: magnum_opus::Channels,
    }

    impl CaptureFrameProcessor {
        fn new(
            config: CaptureFrameProcessorConfig,
            sender: audio_capture_queue::CapturePcmSender,
        ) -> ResultType<Self> {
            let resampler = if config.input_rate == config.output_rate {
                None
            } else {
                let output_frames = config.output_rate as usize / AUDIO_PACKETS_PER_SECOND;
                Some(crate::audio_resampler::FixedFrameAudioResampler::new(
                    crate::audio_resampler::AudioResamplerConfig {
                        input_rate: config.input_rate,
                        output_rate: config.output_rate,
                        channels: config.device_channel,
                    },
                    output_frames,
                )?)
            };
            Ok(Self {
                config,
                resampler,
                sender,
                rechannel_buffer: Vec::with_capacity(
                    capture_packet_layout(config.output_rate, config.encode_channel)?.1,
                ),
            })
        }

        fn process(&mut self, data: &[f32]) -> ResultType<()> {
            let config = self.config;
            let sender = &mut self.sender;
            let rechannel_buffer = &mut self.rechannel_buffer;
            let mut send_packet = |packet: &[f32]| {
                let packet =
                    audio_capture::rechannel(packet, config.device_channel, rechannel_buffer);
                sender.submit(packet);
            };
            if let Some(resampler) = self.resampler.as_mut() {
                resampler.process_with(data, send_packet).with_context(|| {
                    format!(
                        "Failed to resample captured audio from {} Hz to {} Hz",
                        config.input_rate, config.output_rate
                    )
                })?;
            } else {
                send_packet(data);
            }
            Ok(())
        }
    }

    fn capture_packet_layout(sample_rate: u32, channels: u16) -> ResultType<(usize, usize)> {
        if sample_rate < AUDIO_PACKETS_PER_SECOND as u32 || channels == 0 {
            bail!("Invalid audio capture layout: sample_rate={sample_rate}, channels={channels}");
        }
        let frames = sample_rate as usize / AUDIO_PACKETS_PER_SECOND;
        let samples = frames.checked_mul(channels as usize).with_context(|| {
            format!(
                "Audio capture frame size overflow: sample_rate={sample_rate}, channels={channels}"
            )
        })?;
        Ok((frames, samples))
    }

    #[cfg(feature = "screencapturekit")]
    fn get_device() -> ResultType<(Device, SupportedStreamConfig)> {
        let audio_input = super::get_audio_input();
        if !audio_input.is_empty() {
            return get_audio_input(&audio_input);
        }
        match screen_capture_kit_device() {
            Ok(Some(device)) => Ok(device),
            Ok(None) => {
                log::warn!(
                    "system audio loopback is unavailable, falling back to the default input device"
                );
                get_audio_input("")
            }
            Err(e) => {
                // 回环建不起来（没授权 / 系统太老）时不能整个音频服务起不来，
                // 退回默认输入设备（麦克风）至少还能用。
                log::warn!(
                    "system audio loopback failed ({}), falling back to the default input device",
                    e
                );
                get_audio_input("")
            }
        }
    }

    /// 用 ScreenCaptureKit 的「系统声音」回环设备。
    ///
    /// 不走这条路径时 `get_audio_input("")` 拿到的是默认**输入**设备，也就是麦克风：
    /// 对端听到的是房间噪音而不是这台机器播放的声音（用户报的「声音有杂音」）。
    /// 返回 `Ok(None)` 表示这台机器/这个授权状态下拿不到回环，调用方会退回麦克风。
    #[cfg(feature = "screencapturekit")]
    fn screen_capture_kit_device() -> ResultType<Option<(Device, SupportedStreamConfig)>> {
        if !is_screen_capture_kit_available() {
            return Ok(None);
        }
        let host = match HOST_SCREEN_CAPTURE_KIT.as_ref() {
            Ok(host) => host,
            Err(e) => return Err(anyhow!("{}", e)),
        };
        let Some(device) = host.default_input_device() else {
            return Ok(None);
        };
        let format = device
            .default_input_config()
            .map_err(|e| anyhow!(e))
            .with_context(|| "Failed to get input output format")?;
        log::info!(
            "System audio loopback device: {}",
            device.name().unwrap_or_default()
        );
        log::info!("Default input format: {:?}", format);
        Ok(Some((device, format)))
    }

    #[cfg(windows)]
    fn get_device() -> ResultType<(Device, SupportedStreamConfig)> {
        let audio_input = super::get_audio_input();
        if !audio_input.is_empty() {
            return get_audio_input(&audio_input);
        }
        // The pinned CPAL uses event-driven WASAPI loopback here. Windows versions
        // before Windows 10 1703 do not signal capture events, so system audio does
        // not work on Win7. #16095 kept the same CPAL revision and loopback path;
        // this limitation predates that PR.
        // Ordinary microphone input is supported on Win7 and uses the branch above.
        // #16095 added its callback-to-encoder wake dependency; see CapturePcmSender::wake
        // for the new scheduling risk, whose audible impact on Win7 is unmeasured.
        // https://learn.microsoft.com/en-us/windows/win32/coreaudio/loopback-recording
        // https://learn.microsoft.com/en-us/windows/win32/coreaudio/capturesharedeventdriven
        let device = HOST
            .default_output_device()
            .with_context(|| "Failed to get default output device for loopback")?;
        log::info!(
            "Default output device: {}",
            device.name().unwrap_or("".to_owned())
        );
        let format = device
            .default_output_config()
            .map_err(|e| anyhow!(e))
            .with_context(|| "Failed to get default output format")?;
        log::info!("Default output format: {:?}", format);
        Ok((device, format))
    }

    #[cfg(not(any(windows, feature = "screencapturekit")))]
    fn get_device() -> ResultType<(Device, SupportedStreamConfig)> {
        let audio_input = super::get_audio_input();
        get_audio_input(&audio_input)
    }

    fn get_audio_input(audio_input: &str) -> ResultType<(Device, SupportedStreamConfig)> {
        let mut device = None;
        #[cfg(feature = "screencapturekit")]
        if !audio_input.is_empty() && is_screen_capture_kit_available() {
            for d in HOST_SCREEN_CAPTURE_KIT
                .as_ref()?
                .devices()
                .with_context(|| "Failed to get audio devices")?
            {
                if d.name().unwrap_or("".to_owned()) == audio_input {
                    device = Some(d);
                    break;
                }
            }
        }
        if device.is_none() && !audio_input.is_empty() {
            for d in HOST
                .input_devices()
                .with_context(|| "Failed to get audio devices")?
            {
                if d.name().unwrap_or("".to_owned()) == audio_input {
                    device = Some(d);
                    break;
                }
            }
        }
        let device = device.unwrap_or(
            HOST.default_input_device()
                .with_context(|| "Failed to get default input device for loopback")?,
        );
        log::info!("Input device: {}", device.name().unwrap_or("".to_owned()));
        let format = device
            .default_input_config()
            .map_err(|e| anyhow!(e))
            .with_context(|| "Failed to get default input format")?;
        log::info!("Default input format: {:?}", format);
        Ok((device, format))
    }

    fn play(sp: &GenericService) -> ResultType<ActiveCaptureStream> {
        use cpal::SampleFormat::*;
        let (device, config) = get_device()?;
        let sp = sp.clone();
        // Sample rate must be one of 8000, 12000, 16000, 24000, or 48000.
        let sample_rate_0 = config.sample_rate().0;
        // 32k 以上一律用 48k：Opus 只认这几档，设备是 44.1k（macOS 最常见的
        // 内建/系统音频格式）时，旧逻辑会选 24k —— 那是**降采样**，
        // 而当前重采样后端是线性插值，12k 以上的内容会原样折叠进可听频段，
        // 听起来就是持续的「沙沙」底噪。44.1k→48k 是升采样，线性插值只是
        // 高频略微变暗，不会有混叠噪声。
        let sample_rate = if sample_rate_0 >= 32000 {
            48000
        } else if sample_rate_0 >= 24000 {
            24000
        } else if sample_rate_0 >= 16000 {
            16000
        } else if sample_rate_0 >= 12000 {
            12000
        } else {
            8000
        };
        let ch = if config.channels() > 1 { Stereo } else { Mono };
        let max_channels = config.channels().max(ch as u16);
        let (_, max_packet_samples) = capture_packet_layout(sample_rate, max_channels)?;
        let encoder_config = audio_capture_queue::CaptureEncoderConfig {
            sample_rate,
            encode_channel: ch,
            max_packet_samples,
        };
        let (sender, encoder_worker) =
            audio_capture_queue::start_capture_encoder(encoder_config, sp)?;
        let output = CaptureStreamOutput {
            sender,
            sample_rate,
            encode_channel: ch,
        };
        let (stream, errors) = match config.sample_format() {
            I8 => build_input_stream::<i8>(device, &config, output)?,
            I16 => build_input_stream::<i16>(device, &config, output)?,
            I32 => build_input_stream::<i32>(device, &config, output)?,
            I64 => build_input_stream::<i64>(device, &config, output)?,
            U8 => build_input_stream::<u8>(device, &config, output)?,
            U16 => build_input_stream::<u16>(device, &config, output)?,
            U32 => build_input_stream::<u32>(device, &config, output)?,
            U64 => build_input_stream::<u64>(device, &config, output)?,
            F32 => build_input_stream::<f32>(device, &config, output)?,
            F64 => build_input_stream::<f64>(device, &config, output)?,
            f => bail!("unsupported audio format: {:?}", f),
        };
        stream.play()?;
        #[cfg(target_os = "macos")]
        log::info!(
            "Audio capture start call succeeded: device {} Hz/{} ch -> encode {} Hz/{} ch",
            config.sample_rate().0,
            config.channels(),
            sample_rate,
            ch as u16
        );
        Ok(ActiveCaptureStream {
            stream: Some(Box::new(stream)),
            format: Arc::new(create_format_msg(sample_rate, ch as _)),
            _encoder_worker: encoder_worker,
            errors,
        })
    }

    fn convert_input_samples<T>(data: &[T]) -> impl Iterator<Item = f32> + '_
    where
        T: cpal::SizedSample,
        f32: cpal::FromSample<T>,
    {
        data.iter()
            .map(|sample| <f32 as cpal::FromSample<T>>::from_sample_(*sample))
    }

    #[cfg(target_os = "macos")]
    fn log_capture_startup<T>(
        data: &[T],
        received_samples: bool,
        received_signal: bool,
    ) -> (bool, bool)
    where
        T: cpal::SizedSample,
        f32: cpal::FromSample<T>,
    {
        // Starting capture does not guarantee sample delivery or audible data.
        if !received_samples && !data.is_empty() {
            log::info!(
                "Audio capture received first PCM block: {} samples",
                data.len()
            );
        }
        let has_signal = received_signal
            || convert_input_samples(data).any(|sample| sample.is_finite() && sample != 0.0);
        if !received_signal && has_signal {
            log::info!("Audio capture received first nonzero PCM");
        }
        (received_samples || !data.is_empty(), has_signal)
    }

    fn build_input_stream<T>(
        device: cpal::Device,
        config: &cpal::SupportedStreamConfig,
        output: CaptureStreamOutput,
    ) -> ResultType<(cpal::Stream, CaptureErrorHandler)>
    where
        T: cpal::SizedSample,
        f32: cpal::FromSample<T>,
    {
        let errors = CaptureErrorHandler::default();
        let callback_errors = errors.clone();
        let err_fn = move |err| callback_errors.handle(err);
        let processor_errors = errors.clone();
        #[cfg(target_os = "macos")]
        let (mut received_samples, mut received_signal) = (false, false);
        let sample_rate_0 = config.sample_rate().0;
        log::debug!("Audio sample rate : {}", output.sample_rate);
        let device_channel = config.channels();
        let (_, capture_frame_samples) = capture_packet_layout(sample_rate_0, device_channel)?;
        let mut frame = audio_capture::CaptureFrameBuffer::new(capture_frame_samples)?;
        let processor_config = CaptureFrameProcessorConfig {
            input_rate: sample_rate_0,
            output_rate: output.sample_rate,
            device_channel,
            encode_channel: output.encode_channel as _,
        };
        let mut processor = CaptureFrameProcessor::new(processor_config, output.sender)?;
        let timeout = None;
        let stream = device.build_input_stream(
            &config.config(),
            move |data: &[T], _: &InputCallbackInfo| {
                if processor_errors.needs_restart() {
                    return;
                }
                #[cfg(target_os = "macos")]
                {
                    (received_samples, received_signal) =
                        log_capture_startup(data, received_samples, received_signal);
                }
                frame.process(convert_input_samples(data), |frame| {
                    processor_errors.process_frame(|| processor.process(frame));
                });
            },
            err_fn,
            timeout,
        )?;
        Ok((stream, errors))
    }
}

fn create_format_msg(sample_rate: u32, channels: u16) -> Message {
    let format = AudioFormat {
        sample_rate,
        channels: channels as _,
        ..Default::default()
    };
    let mut misc = Misc::new();
    misc.set_audio_format(format);
    let mut msg = Message::new();
    msg.set_misc(misc);
    msg
}

// Use a per-encoder counter for the Noise(Zero) Gate Attack Time.
// every audio data length is set to 480
// MAX_AUDIO_ZERO_COUNT=800 is similar as Gate Attack Time 3~5s(Linux) || 6~8s(Windows)
const MAX_AUDIO_ZERO_COUNT: u16 = 800;

struct AudioEncoder {
    encoder: Encoder,
    zero_count: u16,
}

impl AudioEncoder {
    fn new(encoder: Encoder) -> Self {
        Self {
            encoder,
            zero_count: 0,
        }
    }

    fn should_encode(&mut self, data: &[f32]) -> bool {
        if data.iter().filter(|x| **x != 0.).next().is_some() {
            self.zero_count = 0;
        } else if self.zero_count > MAX_AUDIO_ZERO_COUNT {
            if self.zero_count == MAX_AUDIO_ZERO_COUNT + 1 {
                log::debug!("Audio Zero Gate Attack");
                self.zero_count += 1;
            }
            return false;
        } else {
            self.zero_count += 1;
        }
        true
    }
}

fn send_f32(data: &[f32], encoder: &mut AudioEncoder, sp: &GenericService) {
    if !encoder.should_encode(data) {
        return;
    }
    #[cfg(target_os = "android")]
    {
        // the permitted opus data size are 120, 240, 480, 960, 1920, and 2880
        // if data size is bigger than BATCH_SIZE, AND is an integer multiple of BATCH_SIZE
        // then upload in batches
        const BATCH_SIZE: usize = 960;
        let input_size = data.len();
        if input_size > BATCH_SIZE && input_size % BATCH_SIZE == 0 {
            let n = input_size / BATCH_SIZE;
            for i in 0..n {
                match encoder
                    .encoder
                    .encode_vec_float(&data[i * BATCH_SIZE..(i + 1) * BATCH_SIZE], BATCH_SIZE)
                {
                    Ok(data) => {
                        let mut msg_out = Message::new();
                        msg_out.set_audio_frame(AudioFrame {
                            data: data.into(),
                            ..Default::default()
                        });
                        sp.send(msg_out);
                    }
                    Err(error) => log::warn!("Failed to encode audio frame: {error:?}"),
                }
            }
        } else {
            log::debug!("invalid audio data size:{} ", input_size);
            return;
        }
    }

    #[cfg(not(target_os = "android"))]
    match encoder.encoder.encode_vec_float(data, data.len() * 6) {
        Ok(data) => {
            let mut msg_out = Message::new();
            msg_out.set_audio_frame(AudioFrame {
                data: data.into(),
                ..Default::default()
            });
            sp.send(msg_out);
        }
        Err(error) => log::warn!("Failed to encode audio frame: {error:?}"),
    }
}

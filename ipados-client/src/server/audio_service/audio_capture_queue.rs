use super::{send_f32, GenericService};
use hbb_common::{
    anyhow::{bail, Context, Result},
    log,
};
use magnum_opus::{Application::LowDelay, Channels, Encoder};
use std::{
    collections::VecDeque,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc, Mutex, OnceLock, TryLockError,
    },
    thread::{JoinHandle, Thread},
};

#[path = "audio_capture_encoder.rs"]
mod encoder;

const CAPTURE_PCM_QUEUE_PACKETS: usize = 20;
const CAPTURE_ENCODER_THREAD_NAME: &str = "audio-encoder";
/// 入队时的自旋次数上限。
///
/// 临界区本身只是 `VecDeque` 的 pop/push（几十纳秒），正常情况下自旋几次就能拿到锁。
/// 抢不到（worker 被调度器换下、正持锁）时不再「直接丢包」——丢一个 10ms PCM 包
/// 就是一次可听见的「咔哒」声，是「声音有杂音」的直接来源之一；改为暂存到
/// `CapturePcmSender` 里等下一次回调补发。
const CAPTURE_PCM_SPIN_TRIES: usize = 64;

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct CapturePcmLoss {
    pub(super) dropped: usize,
    pub(super) contention_dropped: usize,
    pub(super) oversized: usize,
    pub(super) recycle_failures: usize,
}

impl CapturePcmLoss {
    pub(super) fn is_empty(&self) -> bool {
        self.dropped == 0 && self.oversized == 0 && self.recycle_failures == 0
    }

    pub(super) fn add(&mut self, other: Self) {
        self.dropped += other.dropped;
        self.contention_dropped += other.contention_dropped;
        self.oversized += other.oversized;
        self.recycle_failures += other.recycle_failures;
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct CapturePcmStats {
    pub(super) loss: CapturePcmLoss,
    pub(super) max_queued_packets: usize,
}

impl CapturePcmStats {
    pub(super) fn is_empty(&self) -> bool {
        self.loss.is_empty() && self.max_queued_packets == 0
    }

    pub(super) fn add(&mut self, other: Self) {
        self.loss.add(other.loss);
        self.max_queued_packets = self.max_queued_packets.max(other.max_queued_packets);
    }
}

struct CapturePcmHandoff {
    buffers: Mutex<CapturePcmBuffers>,
    wake_thread: OnceLock<Thread>,
    other_dropped: AtomicUsize,
    contention_dropped: AtomicUsize,
    oversized: AtomicUsize,
    recycle_failures: AtomicUsize,
    max_queued_packets: AtomicUsize,
    max_samples: usize,
}

struct CapturePcmBuffers {
    available: Vec<Vec<f32>>,
    ready: VecDeque<(usize, Vec<f32>)>,
}

pub(super) struct CapturePcmSender {
    handoff: Arc<CapturePcmHandoff>,
    sequence: usize,
    /// 上一次回调没能入队、等着补发的包（就是所谓「暂存包」）。
    ///
    /// 采样回调里不能等锁，所以抢不到锁时不能阻塞；但也不能丢——丢了就是一段
    /// 10ms 的空洞。这里用一块预先分配好的缓冲接住它，下一次回调先补发旧的、
    /// 再处理新的，时间轴不会倒序。
    pending: PendingPacket,
}

struct PendingPacket {
    valid: bool,
    sequence: usize,
    samples: Vec<f32>,
}

impl PendingPacket {
    fn new(max_samples: usize) -> Self {
        Self {
            valid: false,
            sequence: 0,
            // 预留到最大包长：回调路径上不能再分配内存。
            samples: Vec::with_capacity(max_samples),
        }
    }

    fn store(&mut self, sequence: usize, input: &[f32]) {
        self.valid = true;
        self.sequence = sequence;
        self.samples.clear();
        self.samples.extend_from_slice(input);
    }
}

pub(super) struct CapturePcmReceiver {
    handoff: Arc<CapturePcmHandoff>,
}

pub(super) struct CaptureEncoderConfig {
    pub(super) sample_rate: u32,
    pub(super) encode_channel: Channels,
    pub(super) max_packet_samples: usize,
}

pub(super) struct CaptureEncoderWorker {
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl Drop for CaptureEncoderWorker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(handle) = self.handle.take() {
            // Owner-thread shutdown already waits via join(); see CapturePcmSender::wake for Win7.
            handle.thread().unpark();
            if let Err(error) = handle.join() {
                log::error!("Failed to join audio encoder thread: {error:?}");
            }
        }
    }
}

struct CaptureEncoderContext {
    receiver: CapturePcmReceiver,
    encoder: Encoder,
    service: GenericService,
    stop: Arc<AtomicBool>,
}

pub(super) fn new_pcm_handoff(
    capacity: usize,
    max_samples: usize,
) -> Result<(CapturePcmSender, CapturePcmReceiver)> {
    if capacity == 0 || max_samples == 0 {
        bail!("Audio capture PCM handoff requires nonzero capacity and packet size");
    }
    let handoff = Arc::new(CapturePcmHandoff {
        buffers: Mutex::new(CapturePcmBuffers {
            available: Vec::with_capacity(capacity),
            ready: VecDeque::with_capacity(capacity),
        }),
        wake_thread: OnceLock::new(),
        other_dropped: AtomicUsize::new(0),
        contention_dropped: AtomicUsize::new(0),
        oversized: AtomicUsize::new(0),
        recycle_failures: AtomicUsize::new(0),
        max_queued_packets: AtomicUsize::new(0),
        max_samples,
    });
    {
        // Initialize the mutex on this thread, including on platforms with lazy allocation.
        let mut buffers = handoff.buffers.lock().unwrap();
        for _ in 0..capacity {
            buffers.available.push(Vec::with_capacity(max_samples));
        }
    }
    Ok((
        CapturePcmSender {
            handoff: handoff.clone(),
            sequence: 0,
            pending: PendingPacket::new(max_samples),
        },
        CapturePcmReceiver { handoff },
    ))
}

impl CapturePcmSender {
    pub(super) fn set_wake_thread(&self, thread: Thread) -> Result<()> {
        if self.handoff.wake_thread.set(thread).is_err() {
            bail!("Audio capture PCM wake thread is already configured");
        }
        Ok(())
    }

    pub(super) fn submit(&mut self, input: &[f32]) {
        if input.len() > self.handoff.max_samples {
            self.handoff.oversized.fetch_add(1, Ordering::Relaxed);
            self.wake();
            return;
        }
        // 1) 先把上一回调暂存的（更旧的）包补发出去：顺序不能倒，
        //    否则编码端的时间轴会来回跳。
        if self.pending.valid {
            let sequence = self.pending.sequence;
            if self.try_push(sequence, &self.pending.samples) {
                self.pending.valid = false;
            } else {
                // 还是进不去（worker 一直被占 / 没有空闲缓冲）：丢掉更旧的那个包。
                // 宁可一次 10ms 的空洞，也不要让时间轴越拖越远。
                self.handoff
                    .contention_dropped
                    .fetch_add(1, Ordering::Relaxed);
                self.pending.valid = false;
            }
        }
        // 2) 再入队当前包；抢不到锁就暂存，等下一次回调补发。
        let sequence = self.sequence;
        self.sequence = self.sequence.wrapping_add(1);
        if !self.try_push(sequence, input) {
            self.pending.store(sequence, input);
        }
        self.wake();
    }

    /// 尝试把一包 PCM 放进 ready 队列。
    ///
    /// 只自旋有限次：采样回调是实时线程，不能无限等锁（上游 #16095 就是为此
    /// 才改成 try_lock 直接丢包的）。抢不到就返回 false，由调用方暂存。
    fn try_push(&self, sequence: usize, input: &[f32]) -> bool {
        let mut buffers = match self.handoff.buffers.try_lock() {
            Ok(buffers) => buffers,
            Err(TryLockError::WouldBlock) => {
                let mut buffers = None;
                for _ in 0..CAPTURE_PCM_SPIN_TRIES {
                    std::hint::spin_loop();
                    match self.handoff.buffers.try_lock() {
                        Ok(locked) => {
                            buffers = Some(locked);
                            break;
                        }
                        Err(TryLockError::WouldBlock) => continue,
                        Err(TryLockError::Poisoned(error)) => {
                            log::error!("Audio capture PCM handoff is poisoned: {error}");
                            self.handoff.other_dropped.fetch_add(1, Ordering::Relaxed);
                            return false;
                        }
                    }
                }
                match buffers {
                    Some(buffers) => buffers,
                    None => return false,
                }
            }
            Err(TryLockError::Poisoned(error)) => {
                self.handoff.other_dropped.fetch_add(1, Ordering::Relaxed);
                log::error!("Audio capture PCM handoff is poisoned: {error}");
                return false;
            }
        };
        let Some(mut buffer) = self.take_buffer(&mut buffers) else {
            // 缓冲池被 worker 占满：把这一包交回调用方暂存，不丢。
            return false;
        };
        buffer.clear();
        buffer.extend_from_slice(input);
        buffers.ready.push_back((sequence, buffer));
        self.handoff
            .max_queued_packets
            .fetch_max(buffers.ready.len(), Ordering::Relaxed);
        true
    }

    fn take_buffer(&self, buffers: &mut CapturePcmBuffers) -> Option<Vec<f32>> {
        buffers.available.pop().or_else(|| {
            let buffer = buffers.ready.pop_front().map(|(_, buffer)| buffer);
            if buffer.is_some() {
                self.handoff.other_dropped.fetch_add(1, Ordering::Relaxed);
            }
            buffer
        })
    }

    fn wake(&self) {
        if let Some(thread) = self.handoff.wake_thread.get() {
            // #16095 moved Opus encoding and message submission from the capture callback to a worker.
            // Previously, the callback did that work directly, with allocations and blocking locks.
            // On Win7 with Rust 1.75, if the worker is descheduled after publishing PARKED but before
            // NtWaitForKeyedEvent, unpark() waits in NtReleaseKeyedEvent until the worker enters that wait.
            // It does not wait for encoding; park_timeout() does not bound the callback's wait.
            // Delays can cause gaps or stall teardown; a Win7 microphone regression has not been measured.
            // System loopback already failed on Win7 before #16095 (see cpal_impl::get_device),
            // so the affected path is microphone/input-device capture, including outgoing voice calls.
            // Accept this risk to preserve Win7 input capture without a separate legacy notifier.
            // https://github.com/rust-lang/rust/blob/1.75.0/library/std/src/sys/windows/thread_parking.rs
            thread.unpark();
        }
    }
}

impl CapturePcmReceiver {
    fn pop_packet(&self) -> Option<(usize, Vec<f32>)> {
        self.handoff.buffers.lock().unwrap().ready.pop_front()
    }

    pub(super) fn recycle(&self, mut buffer: Vec<f32>) {
        buffer.clear();
        let mut buffers = self.handoff.buffers.lock().unwrap();
        if buffers.available.len() == buffers.available.capacity() {
            self.handoff
                .recycle_failures
                .fetch_add(1, Ordering::Relaxed);
        } else {
            buffers.available.push(buffer);
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.handoff.buffers.lock().unwrap().ready.is_empty()
    }

    pub(super) fn take_loss(&self) -> CapturePcmLoss {
        let contention_dropped = self.handoff.contention_dropped.swap(0, Ordering::Relaxed);
        CapturePcmLoss {
            dropped: self.handoff.other_dropped.swap(0, Ordering::Relaxed) + contention_dropped,
            contention_dropped,
            oversized: self.handoff.oversized.swap(0, Ordering::Relaxed),
            recycle_failures: self.handoff.recycle_failures.swap(0, Ordering::Relaxed),
        }
    }

    pub(super) fn take_stats(&self) -> CapturePcmStats {
        CapturePcmStats {
            loss: self.take_loss(),
            max_queued_packets: self.handoff.max_queued_packets.swap(0, Ordering::Relaxed),
        }
    }
}

pub(super) fn start_capture_encoder(
    config: CaptureEncoderConfig,
    service: GenericService,
) -> Result<(CapturePcmSender, CaptureEncoderWorker)> {
    let (sender, receiver) = new_pcm_handoff(CAPTURE_PCM_QUEUE_PACKETS, config.max_packet_samples)?;
    let encoder = Encoder::new(config.sample_rate, config.encode_channel, LowDelay)?;
    let stop = Arc::new(AtomicBool::new(false));
    let context = CaptureEncoderContext {
        receiver,
        encoder,
        service,
        stop: stop.clone(),
    };
    let handle = std::thread::Builder::new()
        .name(CAPTURE_ENCODER_THREAD_NAME.to_owned())
        .spawn(move || encoder::run_capture_encoder(context, config))
        .with_context(|| "Failed to start audio encoder thread")?;
    let wake_thread = handle.thread().clone();
    let worker = CaptureEncoderWorker {
        stop,
        handle: Some(handle),
    };
    sender.set_wake_thread(wake_thread)?;
    Ok((sender, worker))
}

#[cfg(test)]
#[path = "audio_capture_queue_tests.rs"]
mod tests;

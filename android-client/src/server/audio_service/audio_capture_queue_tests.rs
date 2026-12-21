use super::*;
use crate::audio_resampler::allocation_tests::assert_no_allocations;
use std::{sync::mpsc, time::Duration};

const PACKET_SAMPLES: usize = 4;
const TEST_TIMEOUT: Duration = Duration::from_secs(2);

struct WorkerPause {
    entered: mpsc::Sender<()>,
    resume: mpsc::Receiver<()>,
}

fn paused_worker(receiver: CapturePcmReceiver, pause: WorkerPause) -> CapturePcmReceiver {
    let consumed = {
        let mut buffers = receiver.handoff.buffers.lock().unwrap();
        let consumed = buffers.ready.pop_front().unwrap().1;
        pause.entered.send(()).unwrap();
        pause.resume.recv().unwrap();
        consumed
    };
    receiver.recycle(consumed);
    receiver
}

fn assert_callback_progress() {
    let (mut sender, receiver) =
        new_pcm_handoff(CAPTURE_PCM_QUEUE_PACKETS, PACKET_SAMPLES).unwrap();
    for sequence in 0..CAPTURE_PCM_QUEUE_PACKETS {
        sender.submit(&[sequence as f32; PACKET_SAMPLES]);
    }
    let (entered_tx, entered_rx) = mpsc::channel();
    let (resume_tx, resume_rx) = mpsc::channel();
    let pause = WorkerPause {
        entered: entered_tx,
        resume: resume_rx,
    };
    let worker = std::thread::spawn(move || paused_worker(receiver, pause));
    sender.set_wake_thread(worker.thread().clone()).unwrap();
    entered_rx.recv_timeout(TEST_TIMEOUT).unwrap();
    let (completed_tx, completed_rx) = mpsc::channel();
    let callback = std::thread::spawn(move || {
        let packet = [CAPTURE_PCM_QUEUE_PACKETS as f32; PACKET_SAMPLES];
        assert_no_allocations(|| sender.submit(&packet));
        completed_tx.send(()).unwrap();
        sender
    });
    let completed = completed_rx.recv_timeout(TEST_TIMEOUT);
    // Release and join both threads before asserting progress, including on failure.
    resume_tx.send(()).unwrap();
    let receiver = worker.join().unwrap();
    let mut sender = callback.join().unwrap();
    assert!(completed.is_ok(), "callback waited for the encoder worker");
    // 锁竞争时不再丢包：这一包被暂存下来，下一次回调补发。丢失只可能来自
    // 补发时缓冲池已满触发的 drop-oldest（见 assert_packets_after_contention）。
    assert_eq!(
        receiver.take_loss(),
        CapturePcmLoss::default(),
        "contention must not drop a captured packet"
    );
    assert_packets_after_contention(&mut sender, &receiver);
}

fn assert_packets_after_contention(sender: &mut CapturePcmSender, receiver: &CapturePcmReceiver) {
    let next_sequence = CAPTURE_PCM_QUEUE_PACKETS + 1;
    sender.submit(&[next_sequence as f32; PACKET_SAMPLES]);
    // 补发暂存的第 CAPTURE_PCM_QUEUE_PACKETS 包时池已满，drop-oldest 丢掉第 1 包。
    assert_eq!(
        receiver.take_loss(),
        CapturePcmLoss {
            dropped: 1,
            ..Default::default()
        }
    );
    // worker 先取走了 0，锁竞争期间暂存的是 CAPTURE_PCM_QUEUE_PACKETS。
    for expected in (2..CAPTURE_PCM_QUEUE_PACKETS)
        .chain(std::iter::once(CAPTURE_PCM_QUEUE_PACKETS))
        .chain(std::iter::once(next_sequence))
    {
        let (sequence, packet) = receiver.pop_packet().unwrap();
        assert_eq!(sequence, expected);
        assert_eq!(packet, [expected as f32; PACKET_SAMPLES]);
        receiver.recycle(packet);
    }
    assert!(receiver.is_empty());
    assert!(receiver.take_loss().is_empty());
    assert_pool_restored(receiver, CAPTURE_PCM_QUEUE_PACKETS);
}

fn assert_pool_restored(receiver: &CapturePcmReceiver, capacity: usize) {
    let buffers = receiver.handoff.buffers.lock().unwrap();
    assert_eq!(buffers.available.len(), capacity);
    assert!(buffers
        .available
        .iter()
        .all(|buffer| buffer.capacity() >= PACKET_SAMPLES));
}

#[test]
fn callback_finishes_while_worker_releases_a_ready_packet() {
    assert_callback_progress();
}

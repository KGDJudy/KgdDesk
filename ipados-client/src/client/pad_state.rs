//! 手柄状态聚合：把「逐键 / 逐轴」的输入整理成**整份状态快照**再发出去。
//!
//! 为什么必须这样：Windows KgdDesk 被控端只认 `GamepadEvent` 的快照字段
//! （`pad` / `buttons` 位掩码 / 4 个轴 / 2 个扳机），鸿蒙版就是这么发的。
//! iPad 早期直接发「button/axis 增量事件」，字段号相同但类型不同，被控端
//! 的 protobuf 会静默丢弃 —— 也就是用户看到的「手柄完全没反应」。
//!
//! 三个输入源都汇到这里：
//! * Dart 屏幕虚拟手柄（`flutter_ffi::session_gamepad_button/axis`）
//! * Swift `GameController` 实体手柄（`ffi_gamepad_ios` → `client::gamepad`）
//! * 桌面 gilrs 实体手柄（`client/gamepad.rs`）
//!
//! 槽位与鸿蒙版一致：`PAD_PHYSICAL = 0`（实体手柄），`PAD_SCREEN = 1`（屏幕手柄）。

use std::collections::HashMap;
use std::sync::Mutex;

use base::message_proto::GamepadEvent;
use hbb_common::log;

use crate::gamepad_ids::{axis, bit_of, btn};

/// 实体手柄的槽位。
pub const PAD_PHYSICAL: u32 = 0;
/// 屏幕虚拟手柄的槽位（与鸿蒙版一致）。
pub const PAD_SCREEN: u32 = 1;

/// 一次状态变化。`Button.index` 用 [`btn`]，`Axis.index` 用 [`axis`]。
#[derive(Clone, Copy, Debug)]
pub enum Input {
    Button { index: u32, pressed: bool },
    Axis { index: u32, value: i32 },
}

impl Input {
    pub fn button(index: u32, pressed: bool) -> Self {
        Self::Button { index, pressed }
    }

    pub fn axis(index: u32, value: i32) -> Self {
        Self::Axis { index, value }
    }
}

/// 一个手柄槽位的完整状态。
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
struct Snapshot {
    buttons: u32,
    left_x: i32,
    left_y: i32,
    right_x: i32,
    right_y: i32,
    left_trigger: u32,
    right_trigger: u32,
    connected: bool,
}

lazy_static::lazy_static! {
    /// 键是 `(会话 id, 槽位)`；会话结束由 [`forget_session`] 清掉，避免把上次
    /// 残留的按下状态带进下一次连接。
    static ref PADS: Mutex<HashMap<(String, u32), Snapshot>> = Mutex::new(HashMap::new());
}

/// 应用到某个手柄槽位，状态真的变了才发。
///
/// 返回 `true` 表示已把新快照交给会话（或被去重），`false` 表示会话不存在 /
/// 槽位非法。
pub fn apply<S: ToString + ?Sized>(session_id: &S, pad: u32, input: Input) -> bool {
    let session_id = session_id.to_string();
    if session_id.is_empty() || pad > PAD_SCREEN {
        return false;
    }
    let mut pads = match PADS.lock() {
        Ok(guard) => guard,
        Err(_) => return false,
    };
    let key = (session_id.clone(), pad);
    let mut snapshot = pads.get(&key).copied().unwrap_or_default();
    let before = snapshot;

    match input {
        Input::Button { index, pressed } => {
            if index == btn::LT || index == btn::RT {
                let level = if pressed { axis::TRIGGER_WIRE_MAX } else { 0 };
                if index == btn::LT {
                    snapshot.left_trigger = level;
                } else {
                    snapshot.right_trigger = level;
                }
            } else {
                let bit = bit_of(index);
                if bit == 0 {
                    // C / Z 在 XInput 里没有对应位，直接丢。
                    return false;
                }
                if pressed {
                    snapshot.buttons |= bit;
                } else {
                    snapshot.buttons &= !bit;
                }
            }
        }
        Input::Axis { index, value } => match index {
            axis::LEFT_X => snapshot.left_x = value.clamp(i16::MIN as i32, i16::MAX as i32),
            axis::LEFT_Y => snapshot.left_y = value.clamp(i16::MIN as i32, i16::MAX as i32),
            axis::RIGHT_X => snapshot.right_x = value.clamp(i16::MIN as i32, i16::MAX as i32),
            axis::RIGHT_Y => snapshot.right_y = value.clamp(i16::MIN as i32, i16::MAX as i32),
            axis::LEFT_TRIGGER => {
                snapshot.left_trigger = trigger_to_wire(value);
            }
            axis::RIGHT_TRIGGER => {
                snapshot.right_trigger = trigger_to_wire(value);
            }
            _ => return false,
        },
    }

    snapshot.connected = true;
    if snapshot == before {
        // 摇杆轻微抖动 / 重复按下：不发，省带宽也避免被控端刷屏。
        return true;
    }
    pads.insert(key, snapshot);
    drop(pads);
    flush(&session_id, pad, snapshot);
    true
}

/// 松开该槽位所有按键、摇杆回中、扳机归零，并告诉被控端这个手柄已断开。
pub fn reset<S: ToString + ?Sized>(session_id: &S, pad: u32) {
    let session_id = session_id.to_string();
    let mut pads = match PADS.lock() {
        Ok(guard) => guard,
        Err(_) => return,
    };
    let key = (session_id.clone(), pad);
    let before = pads.remove(&key).unwrap_or_default();
    if !before.connected && before == Snapshot::default() {
        return;
    }
    drop(pads);
    flush(&session_id, pad, Snapshot::default());
}

/// 会话结束时清掉所有槽位。
pub fn forget_session<S: ToString + ?Sized>(session_id: &S) {
    let session_id = session_id.to_string();
    if let Ok(mut pads) = PADS.lock() {
        pads.retain(|(id, _), _| id != &session_id);
    }
}

/// 0..=32767 的扳机值换算成协议上的 0..=255。
fn trigger_to_wire(value: i32) -> u32 {
    let clamped = value.clamp(0, axis::TRIGGER_MAX);
    (clamped as u32 * axis::TRIGGER_WIRE_MAX / axis::TRIGGER_MAX as u32)
        .min(axis::TRIGGER_WIRE_MAX)
}

fn flush(session_id: &str, pad: u32, snapshot: Snapshot) {
    let mut evt = GamepadEvent::new();
    evt.pad = pad as i32;
    evt.buttons = snapshot.buttons;
    evt.left_x = snapshot.left_x;
    evt.left_y = snapshot.left_y;
    evt.right_x = snapshot.right_x;
    evt.right_y = snapshot.right_y;
    evt.left_trigger = snapshot.left_trigger;
    evt.right_trigger = snapshot.right_trigger;
    evt.connected = snapshot.connected;

    // 留痕：屏幕/实体手柄的事件有没有真的出 Rust。前 20 条全记，之后每 200 条
    // 记一次，既不刷屏又能在日志里定位「客户端没发」还是「被控端丢了」。
    static SEQ: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
    if seq <= 20 || seq % 200 == 0 {
        log::info!(
            "gamepad state #{} pad={} buttons={:#06x} lx={} ly={} rx={} ry={} lt={} rt={} connected={}",
            seq,
            pad,
            snapshot.buttons,
            snapshot.left_x,
            snapshot.left_y,
            snapshot.right_x,
            snapshot.right_y,
            snapshot.left_trigger,
            snapshot.right_trigger,
            snapshot.connected
        );
    }

    #[cfg(feature = "flutter")]
    {
        if let Ok(uuid) = uuid::Uuid::parse_str(session_id) {
            if let Some(session) = crate::flutter::sessions::get_session_by_session_id(&uuid) {
                session.send_gamepad_event(evt);
            } else {
                log::warn!("gamepad state #{} dropped: session {} not found", seq, session_id);
            }
        } else {
            log::warn!("gamepad state #{} dropped: malformed session id {}", seq, session_id);
        }
    }
    #[cfg(not(feature = "flutter"))]
    {
        let _ = (session_id, evt, pad);
    }
}

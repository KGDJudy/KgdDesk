//! Platform-neutral gamepad identifiers.
//!
//! 协议上走的是「整份状态快照」（见 `libs/base/protos/message.proto` 的
//! `GamepadEvent`）：`pad` 槽位 + XInput 按钮位掩码 + 4 个摇杆轴 + 2 个扳机。
//! 这与鸿蒙版 `KgdDesk-Kaihong` 的字段定义逐字节一致 —— 被控端（Windows
//! KgdDesk）只认这一种，早期那套 `button/axis` 增量事件会被它静默丢弃。
//!
//! 本模块内部仍用「按键序号」组织输入（0..=18），因为 Swift / Dart / gilrs
//! 三端都是按序号上报的；发送前统一由 [`bit_of`] 转成 XInput 位掩码。

/// Digital buttons, indexed by the stable order shared with the Swift / Dart
/// input layers. Values are *indices*, not bit masks; see [`bit_of`].
pub mod btn {
    /// Bottom face button (Xbox A / PlayStation ✕).
    pub const A: u32 = 0;
    /// Right face button (Xbox B / PlayStation ○).
    pub const B: u32 = 1;
    /// Left face button (Xbox X / PlayStation □).
    pub const X: u32 = 2;
    /// Top face button (Xbox Y / PlayStation △).
    pub const Y: u32 = 3;
    /// Left shoulder / bumper (LB).
    pub const LB: u32 = 4;
    /// Right shoulder / bumper (RB).
    pub const RB: u32 = 5;
    /// Back / select / share.
    pub const BACK: u32 = 6;
    /// Start / options.
    pub const START: u32 = 7;
    /// Guide / home / PS button.
    pub const GUIDE: u32 = 8;
    /// Left stick click (L3).
    pub const L3: u32 = 9;
    /// Right stick click (R3).
    pub const R3: u32 = 10;
    pub const DPAD_UP: u32 = 11;
    pub const DPAD_DOWN: u32 = 12;
    pub const DPAD_LEFT: u32 = 13;
    pub const DPAD_RIGHT: u32 = 14;
    /// Extra face buttons some pads (NES/SNES style) expose. XInput has no
    /// counterpart, so they are dropped on the wire.
    pub const C: u32 = 15;
    pub const Z: u32 = 16;
    /// Analog triggers reported as digital buttons: they drive the matching
    /// trigger value to its maximum so pads without an analog trigger still
    /// work on the receiving side.
    pub const LT: u32 = 17;
    pub const RT: u32 = 18;

    /// Number of distinct button ids (`0..COUNT`).
    pub const COUNT: usize = 19;
}

/// Analog axes, values normalized to the signed 16-bit range.
pub mod axis {
    /// Left stick, horizontal. Negative is left.
    pub const LEFT_X: u32 = 0;
    /// Left stick, vertical. Negative is up.
    pub const LEFT_Y: u32 = 1;
    /// Right stick, horizontal. Negative is left.
    pub const RIGHT_X: u32 = 2;
    /// Right stick, vertical. Negative is up.
    pub const RIGHT_Y: u32 = 3;
    /// Left trigger, `0..=32767` on the input side (0..=255 on the wire).
    pub const LEFT_TRIGGER: u32 = 4;
    /// Right trigger, `0..=32767` on the input side (0..=255 on the wire).
    pub const RIGHT_TRIGGER: u32 = 5;

    /// Number of distinct axis ids (`0..COUNT`).
    pub const COUNT: usize = 6;

    /// Center value of a self-centering stick.
    pub const CENTER: i32 = 0;
    /// Maximum value of an analog trigger.
    pub const TRIGGER_MAX: i32 = 32767;
    /// Maximum value of a trigger on the wire (`GamepadEvent.left_trigger`).
    pub const TRIGGER_WIRE_MAX: u32 = 255;
}

/// XInput button bits, exactly as `XUSB_GAMEPAD_*` and the wire protocol.
pub mod xinput {
    pub const DPAD_UP: u32 = 0x0001;
    pub const DPAD_DOWN: u32 = 0x0002;
    pub const DPAD_LEFT: u32 = 0x0004;
    pub const DPAD_RIGHT: u32 = 0x0008;
    pub const START: u32 = 0x0010;
    pub const BACK: u32 = 0x0020;
    pub const LEFT_THUMB: u32 = 0x0040;
    pub const RIGHT_THUMB: u32 = 0x0080;
    pub const LEFT_SHOULDER: u32 = 0x0100;
    pub const RIGHT_SHOULDER: u32 = 0x0200;
    pub const GUIDE: u32 = 0x0400;
    pub const A: u32 = 0x1000;
    pub const B: u32 = 0x2000;
    pub const X: u32 = 0x4000;
    pub const Y: u32 = 0x8000;
}

/// XInput bit for a [`btn`] index, `0` when the button has no XInput peer.
pub fn bit_of(index: u32) -> u32 {
    match index {
        btn::A => xinput::A,
        btn::B => xinput::B,
        btn::X => xinput::X,
        btn::Y => xinput::Y,
        btn::LB => xinput::LEFT_SHOULDER,
        btn::RB => xinput::RIGHT_SHOULDER,
        btn::BACK => xinput::BACK,
        btn::START => xinput::START,
        btn::GUIDE => xinput::GUIDE,
        btn::L3 => xinput::LEFT_THUMB,
        btn::R3 => xinput::RIGHT_THUMB,
        btn::DPAD_UP => xinput::DPAD_UP,
        btn::DPAD_DOWN => xinput::DPAD_DOWN,
        btn::DPAD_LEFT => xinput::DPAD_LEFT,
        btn::DPAD_RIGHT => xinput::DPAD_RIGHT,
        _ => 0,
    }
}

/// Reverse of [`bit_of`], used by the controlled side to replay a snapshot
/// through the per-button backends (`src/server/gamepad/*`).
pub fn index_of(bit: u32) -> Option<u32> {
    Some(match bit {
        xinput::A => btn::A,
        xinput::B => btn::B,
        xinput::X => btn::X,
        xinput::Y => btn::Y,
        xinput::LEFT_SHOULDER => btn::LB,
        xinput::RIGHT_SHOULDER => btn::RB,
        xinput::BACK => btn::BACK,
        xinput::START => btn::START,
        xinput::GUIDE => btn::GUIDE,
        xinput::LEFT_THUMB => btn::L3,
        xinput::RIGHT_THUMB => btn::R3,
        xinput::DPAD_UP => btn::DPAD_UP,
        xinput::DPAD_DOWN => btn::DPAD_DOWN,
        xinput::DPAD_LEFT => btn::DPAD_LEFT,
        xinput::DPAD_RIGHT => btn::DPAD_RIGHT,
        _ => return None,
    })
}

/// Every XInput bit the protocol knows, in a stable order.
pub const XINPUT_BITS: [u32; 15] = [
    xinput::A,
    xinput::B,
    xinput::X,
    xinput::Y,
    xinput::LEFT_SHOULDER,
    xinput::RIGHT_SHOULDER,
    xinput::BACK,
    xinput::START,
    xinput::GUIDE,
    xinput::LEFT_THUMB,
    xinput::RIGHT_THUMB,
    xinput::DPAD_UP,
    xinput::DPAD_DOWN,
    xinput::DPAD_LEFT,
    xinput::DPAD_RIGHT,
];

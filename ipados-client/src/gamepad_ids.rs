//! Platform-neutral gamepad identifiers.
//!
//! The controlling side translates whatever the physical controller reports
//! (gilrs button / axis codes) into these stable ids, and the controlled side
//! translates them back into the target platform's virtual controller. Because
//! both ends use the same table the replay is a 1:1 passthrough and does not
//! depend on gilrs / evdev / HID usage numbering.
//!
//! The layout follows the standard Xbox / SDL gamepad order, which every
//! backend (uinput, ViGEm, HID report descriptor) can express directly.

/// Digital buttons.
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
    /// Extra face buttons some pads (NES/SNES style) expose.
    pub const C: u32 = 15;
    pub const Z: u32 = 16;
    /// Analog triggers reported as digital buttons: they also drive the
    /// matching trigger axis to its maximum so pads without an analog trigger
    /// still work on the receiving side.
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
    /// Left trigger, `0..=32767`.
    pub const LEFT_TRIGGER: u32 = 4;
    /// Right trigger, `0..=32767`.
    pub const RIGHT_TRIGGER: u32 = 5;

    /// Number of distinct axis ids (`0..COUNT`).
    pub const COUNT: usize = 6;

    /// Center value of a self-centering stick.
    pub const CENTER: i32 = 0;
    /// Maximum value of an analog trigger.
    pub const TRIGGER_MAX: i32 = 32767;
}

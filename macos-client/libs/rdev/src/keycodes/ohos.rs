//! OpenHarmony（KaihongOS）键码映射。
//!
//! 鸿蒙的 `KeyCode`（`multimodalinput/oh_key_code.h`）既不是 Linux evdev code，
//! 也不是 Windows VK：字母键是 2017..2042 的连续区间（A→Z 按字母序），
//! 功能键在 2000..2122，扩展键散落在 2600+。所以不能复用 `keycodes/linux.rs`。
//!
//! 这里同时提供两个方向：给注入用 `code_from_key`，给本地按键探测用 `key_from_code`。

use crate::rdev::Key;

macro_rules! decl_keycodes {
    ($($key:ident, $code:literal),*) => {
        pub fn code_from_key(key: Key) -> Option<u32> {
            match key {
                $(
                    Key::$key => Some($code),
                )*
                Key::Unknown(code) => Some(code),
                _ => None,
            }
        }

        #[allow(dead_code)]
        pub fn key_from_code(code: u32) -> Key {
            #[allow(unreachable_patterns)]
            match code {
                $(
                    $code => Key::$key,
                )*
                _ => Key::Unknown(code)
            }
        }
    };
}

// 取值全部来自 OHOS SDK 26 的 oh_key_code.h，改动时请对照该头文件。
#[rustfmt::skip]
decl_keycodes!(
    Alt, 2045,                 // KEYCODE_ALT_LEFT
    AltGr, 2046,               // 没有独立 AltGr，退化为右 Alt
    Backspace, 2055,           // KEYCODE_DEL
    CapsLock, 2074,
    ControlLeft, 2072,
    ControlRight, 2073,
    Delete, 2071,              // KEYCODE_FORWARD_DEL
    DownArrow, 2013,
    End, 2082,
    Escape, 2070,
    F1, 2090,
    F2, 2091,
    F3, 2092,
    F4, 2093,
    F5, 2094,
    F6, 2095,
    F7, 2096,
    F8, 2097,
    F9, 2098,
    F10, 2099,
    F11, 2100,
    F12, 2101,
    Home, 2081,
    LeftArrow, 2014,
    MetaLeft, 2076,
    MetaRight, 2077,
    PageDown, 2069,
    PageUp, 2068,
    Return, 2054,
    RightArrow, 2015,
    ShiftLeft, 2047,
    ShiftRight, 2048,
    Space, 2050,
    Tab, 2049,
    UpArrow, 2012,
    PrintScreen, 2079,         // KEYCODE_SYSRQ
    ScrollLock, 2075,
    Pause, 2080,               // KEYCODE_BREAK
    NumLock, 2102,
    BackQuote, 2056,           // KEYCODE_GRAVE
    Num1, 2001,
    Num2, 2002,
    Num3, 2003,
    Num4, 2004,
    Num5, 2005,
    Num6, 2006,
    Num7, 2007,
    Num8, 2008,
    Num9, 2009,
    Num0, 2000,
    Minus, 2057,
    Equal, 2058,
    KeyQ, 2033,
    KeyW, 2039,
    KeyE, 2021,
    KeyR, 2034,
    KeyT, 2036,
    KeyY, 2041,
    KeyU, 2037,
    KeyI, 2025,
    KeyO, 2031,
    KeyP, 2032,
    LeftBracket, 2059,
    RightBracket, 2060,
    KeyA, 2017,
    KeyS, 2035,
    KeyD, 2020,
    KeyF, 2022,
    KeyG, 2023,
    KeyH, 2024,
    KeyJ, 2026,
    KeyK, 2027,
    KeyL, 2028,
    SemiColon, 2062,
    Quote, 2063,
    BackSlash, 2061,
    IntlBackslash, 2602,       // KEYCODE_102ND
    IntlRo, 2603,              // KEYCODE_RO
    IntlYen, 2615,
    KanaMode, 2607,            // KEYCODE_KATAKANA_HIRAGANA
    KeyZ, 2042,
    KeyX, 2040,
    KeyC, 2019,
    KeyV, 2038,
    KeyB, 2018,
    KeyN, 2030,
    KeyM, 2029,
    Comma, 2043,
    Dot, 2044,
    Slash, 2064,
    Insert, 2083,
    KpReturn, 2119,
    KpMinus, 2115,
    KpPlus, 2116,
    KpMultiply, 2114,
    KpDivide, 2113,
    KpDecimal, 2117,
    KpEqual, 2120,
    KpComma, 2118,
    Kp0, 2103,
    Kp1, 2104,
    Kp2, 2105,
    Kp3, 2106,
    Kp4, 2107,
    Kp5, 2108,
    Kp6, 2109,
    Kp7, 2110,
    Kp8, 2111,
    Kp9, 2112,
    VolumeUp, 16,
    VolumeDown, 17,
    VolumeMute, 22,
    Lang1, 2613,               // KEYCODE_HANGUEL
    Lang2, 2614,               // KEYCODE_HANJA
    Lang3, 2604,               // KEYCODE_KATAKANA
    Lang4, 2605,               // KEYCODE_HIRAGANA
    Lang5, 2601,               // KEYCODE_ZENKAKU_HANKAKU
    Function, 2078,
    Apps, 2067,                // KEYCODE_MENU
    Cancel, 2648,
    Print, 2645,
    Help, 2625,
    Sleep, 2600,
    Convert, 2606,             // KEYCODE_HENKAN
    NonConvert, 2608           // KEYCODE_MUHENKAN
);

/// 反向补全：`key_from_code` 里 `KEYCODE_DPAD_CENTER` 之类没有直接对应的，
/// 统一落到 `Key::Unknown`，调用方按未知键处理即可。
#[allow(dead_code)]
pub fn is_modifier(key: Key) -> bool {
    matches!(
        key,
        Key::ShiftLeft
            | Key::ShiftRight
            | Key::ControlLeft
            | Key::ControlRight
            | Key::Alt
            | Key::AltGr
            | Key::MetaLeft
            | Key::MetaRight
            | Key::CapsLock
            | Key::NumLock
            | Key::ScrollLock
    )
}

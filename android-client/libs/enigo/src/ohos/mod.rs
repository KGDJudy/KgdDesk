//! OpenHarmony（KaihongOS）后端。
//!
//! 鸿蒙没有 X11/uinput，注入统一走系统 `multimodalinput` 的 `OH_Input_Inject*`，
//! 这些能力已经在 vendor 的 `rdev` 里实现好了（见 `rdev::ohos`），这里只是把
//! Enigo 的抽象翻译成 `rdev::simulate`，从而让 `server/input_service.rs` 一行不用改。
//!
//! 注意：注入需要用户授权（`OH_Input_RequestInjection`），未授权时
//! 所有调用会静默失败并返回 `Err`，上层会因此记录一次告警。

use crate::{Key, KeyboardControllable, MouseButton, MouseControllable, ResultType};
use rdev::{Button, EventType};
use std::collections::HashSet;

pub type CustomKeyboard = Box<dyn KeyboardControllable + Send>;
pub type CustomMouce = Box<dyn MouseControllable + Send>;

/// 鸿蒙上的输入注入器（委托给 `rdev::ohos` 的 multimodalinput 注入）。
pub struct Enigo {
    /// 当前按下的键。鸿蒙的注入接口没有「按住」概念，按下/抬起是两条独立事件，
    /// 这里只是记录状态，供 `get_key_state` 与退出时统一释放使用。
    pressed: HashSet<Key>,
    last_x: i32,
    last_y: i32,
    custom_keyboard: Option<CustomKeyboard>,
    custom_mouse: Option<CustomMouce>,
}

impl Default for Enigo {
    fn default() -> Self {
        Self {
            pressed: HashSet::new(),
            last_x: 0,
            last_y: 0,
            custom_keyboard: None,
            custom_mouse: None,
        }
    }
}

impl Enigo {
    /// 与 Linux 后端同名接口；鸿蒙上没有需要忽略的 X11 标志。
    pub fn set_ignore_flags(&mut self, _v: bool) {}

    /// 与 Linux 后端同名接口；鸿蒙没有 TFC 键码重映射表。
    pub fn tfc_clear_remapped(&mut self) {}

    /// 安装自定义键盘（当前版本未使用，保留接口）。
    pub fn set_custom_keyboard(&mut self, custom_keyboard: CustomKeyboard) {
        self.custom_keyboard = Some(custom_keyboard)
    }

    /// 安装自定义鼠标（当前版本未使用，保留接口）。
    pub fn set_custom_mouse(&mut self, custom_mouse: CustomMouce) {
        self.custom_mouse = Some(custom_mouse)
    }

    /// 取自定义键盘。
    pub fn get_custom_keyboard(&mut self) -> &mut Option<CustomKeyboard> {
        &mut self.custom_keyboard
    }

    /// 取自定义鼠标。
    pub fn get_custom_mouse(&mut self) -> &mut Option<CustomMouce> {
        &mut self.custom_mouse
    }

    fn inject(&self, event_type: EventType) -> ResultType {
        rdev::simulate(&event_type)
            .map_err(|_| "OHOS 注入失败（可能是缺少注入授权）".into())
    }
}

/// Enigo 的 `Key` → rdev 的 `Key`。鸿蒙键码表在 rdev 侧（`keycodes/ohos.rs`）。
fn to_rdev_key(key: Key) -> Option<rdev::Key> {
    use rdev::Key as K;
    Some(match key {
        Key::Alt | Key::Option => K::Alt,
        Key::Backspace => K::Backspace,
        Key::CapsLock => K::CapsLock,
        Key::Command | Key::Meta | Key::Super | Key::Windows => K::MetaLeft,
        Key::Control => K::ControlLeft,
        Key::RightControl => K::ControlRight,
        Key::RightShift => K::ShiftRight,
        Key::RightAlt => K::AltGr,
        Key::Delete => K::Delete,
        Key::DownArrow => K::DownArrow,
        Key::End => K::End,
        Key::Escape => K::Escape,
        Key::F1 => K::F1,
        Key::F2 => K::F2,
        Key::F3 => K::F3,
        Key::F4 => K::F4,
        Key::F5 => K::F5,
        Key::F6 => K::F6,
        Key::F7 => K::F7,
        Key::F8 => K::F8,
        Key::F9 => K::F9,
        Key::F10 => K::F10,
        Key::F11 => K::F11,
        Key::F12 => K::F12,
        Key::Home => K::Home,
        Key::LeftArrow => K::LeftArrow,
        Key::PageDown => K::PageDown,
        Key::PageUp => K::PageUp,
        Key::Return => K::Return,
        Key::RightArrow => K::RightArrow,
        Key::Shift => K::ShiftLeft,
        Key::Space => K::Space,
        Key::Tab => K::Tab,
        Key::UpArrow => K::UpArrow,
        Key::Numpad0 => K::Kp0,
        Key::Numpad1 => K::Kp1,
        Key::Numpad2 => K::Kp2,
        Key::Numpad3 => K::Kp3,
        Key::Numpad4 => K::Kp4,
        Key::Numpad5 => K::Kp5,
        Key::Numpad6 => K::Kp6,
        Key::Numpad7 => K::Kp7,
        Key::Numpad8 => K::Kp8,
        Key::Numpad9 => K::Kp9,
        Key::NumpadEnter => K::KpReturn,
        Key::Multiply => K::KpMultiply,
        Key::Add => K::KpPlus,
        Key::Subtract => K::KpMinus,
        Key::Decimal => K::KpDecimal,
        Key::Divide => K::KpDivide,
        Key::Equals => K::KpEqual,
        Key::Cancel => K::Cancel,
        Key::Clear => K::Clear,
        Key::Pause => K::Pause,
        Key::Kana => K::Kana,
        Key::Hangul => K::Hangul,
        Key::Junja => K::Junja,
        Key::Final => K::Final,
        Key::Hanja => K::Hanja,
        Key::Kanji => K::Hanji,
        Key::Convert => K::Convert,
        Key::Select => K::Select,
        Key::Print => K::Print,
        Key::Execute => K::Execute,
        Key::Snapshot => K::PrintScreen,
        Key::Insert => K::Insert,
        Key::Help => K::Help,
        Key::Sleep => K::Sleep,
        Key::Separator => K::Separator,
        Key::VolumeUp => K::VolumeUp,
        Key::VolumeDown => K::VolumeDown,
        Key::Mute => K::VolumeMute,
        Key::Scroll => K::ScrollLock,
        Key::NumLock => K::NumLock,
        Key::RWin => K::MetaRight,
        Key::Apps => K::Apps,
        Key::Layout(c) => layout_key(c)?,
        Key::Raw(code) => K::Unknown(code as u32),
    })
}

/// `Key::Layout(c)` 只覆盖 ASCII 可映射的字符；其余返回 None（上层会跳过）。
fn layout_key(c: char) -> Option<rdev::Key> {
    use rdev::Key as K;
    Some(match c.to_ascii_lowercase() {
        'a' => K::KeyA,
        'b' => K::KeyB,
        'c' => K::KeyC,
        'd' => K::KeyD,
        'e' => K::KeyE,
        'f' => K::KeyF,
        'g' => K::KeyG,
        'h' => K::KeyH,
        'i' => K::KeyI,
        'j' => K::KeyJ,
        'k' => K::KeyK,
        'l' => K::KeyL,
        'm' => K::KeyM,
        'n' => K::KeyN,
        'o' => K::KeyO,
        'p' => K::KeyP,
        'q' => K::KeyQ,
        'r' => K::KeyR,
        's' => K::KeyS,
        't' => K::KeyT,
        'u' => K::KeyU,
        'v' => K::KeyV,
        'w' => K::KeyW,
        'x' => K::KeyX,
        'y' => K::KeyY,
        'z' => K::KeyZ,
        '0' => K::Num0,
        '1' => K::Num1,
        '2' => K::Num2,
        '3' => K::Num3,
        '4' => K::Num4,
        '5' => K::Num5,
        '6' => K::Num6,
        '7' => K::Num7,
        '8' => K::Num8,
        '9' => K::Num9,
        ' ' => K::Space,
        '-' => K::Minus,
        '=' => K::Equal,
        ',' => K::Comma,
        '.' => K::Dot,
        '/' => K::Slash,
        ';' => K::SemiColon,
        '\'' => K::Quote,
        '[' => K::LeftBracket,
        ']' => K::RightBracket,
        '\\' => K::BackSlash,
        '`' => K::BackQuote,
        _ => return None,
    })
}

fn to_rdev_button(button: MouseButton) -> Button {
    match button {
        MouseButton::Left => Button::Left,
        MouseButton::Right => Button::Right,
        MouseButton::Middle => Button::Middle,
        _ => Button::Left,
    }
}

impl MouseControllable for Enigo {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_mut_any(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn mouse_move_to(&mut self, x: i32, y: i32) {
        if let Some(custom) = &mut self.custom_mouse {
            custom.mouse_move_to(x, y);
            return;
        }
        self.last_x = x;
        self.last_y = y;
        let _ = self.inject(EventType::MouseMove {
            x: x as f64,
            y: y as f64,
        });
    }

    fn mouse_move_relative(&mut self, x: i32, y: i32) {
        if let Some(custom) = &mut self.custom_mouse {
            custom.mouse_move_relative(x, y);
            return;
        }
        // 鸿蒙注入只接受绝对坐标：在本地记录的光标坐标上累加位移再注入。
        let nx = self.last_x.saturating_add(x).max(0);
        let ny = self.last_y.saturating_add(y).max(0);
        self.last_x = nx;
        self.last_y = ny;
        let _ = self.inject(EventType::MouseMove {
            x: nx as f64,
            y: ny as f64,
        });
    }

    fn mouse_down(&mut self, button: MouseButton) -> ResultType {
        if let Some(custom) = &mut self.custom_mouse {
            custom.mouse_down(button);
            return Ok(());
        }
        self.inject(EventType::ButtonPress(to_rdev_button(button)))
    }

    fn mouse_up(&mut self, button: MouseButton) {
        if let Some(custom) = &mut self.custom_mouse {
            custom.mouse_up(button);
            return;
        }
        let _ = self.inject(EventType::ButtonRelease(to_rdev_button(button)));
    }

    fn mouse_click(&mut self, button: MouseButton) {
        let _ = self.mouse_down(button);
        self.mouse_up(button);
    }

    fn mouse_scroll_x(&mut self, length: i32) {
        if let Some(custom) = &mut self.custom_mouse {
            custom.mouse_scroll_x(length);
            return;
        }
        let _ = self.inject(EventType::Wheel {
            delta_x: length as i64,
            delta_y: 0,
        });
    }

    fn mouse_scroll_y(&mut self, length: i32) {
        if let Some(custom) = &mut self.custom_mouse {
            custom.mouse_scroll_y(length);
            return;
        }
        let _ = self.inject(EventType::Wheel {
            delta_x: 0,
            delta_y: length as i64,
        });
    }
}

impl KeyboardControllable for Enigo {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_mut_any(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn key_sequence(&mut self, sequence: &str) {
        if let Some(custom) = &mut self.custom_keyboard {
            custom.key_sequence(sequence);
            return;
        }
        // 逐字符注入：小写直接映射，大写先按 Shift（鸿蒙注入没有「带修饰符的字符」接口）。
        for c in sequence.chars() {
            let (key, shift) = if c.is_ascii_uppercase() {
                (layout_key(c), true)
            } else {
                (layout_key(c), false)
            };
            if let Some(key) = key {
                if shift {
                    let _ = self.inject(EventType::KeyPress(rdev::Key::ShiftLeft));
                }
                let _ = self.inject(EventType::KeyPress(key));
                let _ = self.inject(EventType::KeyRelease(key));
                if shift {
                    let _ = self.inject(EventType::KeyRelease(rdev::Key::ShiftLeft));
                }
            }
        }
    }

    fn key_down(&mut self, key: Key) -> ResultType {
        if let Some(custom) = &mut self.custom_keyboard {
            return custom.key_down(key);
        }
        let rkey = to_rdev_key(key).ok_or_else(|| -> Box<dyn std::error::Error> {
            format!("OHOS 无法映射按键 {key:?}").into()
        })?;
        self.pressed.insert(key);
        self.inject(EventType::KeyPress(rkey))
    }

    fn key_up(&mut self, key: Key) {
        self.pressed.remove(&key);
        if let Some(custom) = &mut self.custom_keyboard {
            custom.key_up(key);
            return;
        }
        if let Some(rkey) = to_rdev_key(key) {
            let _ = self.inject(EventType::KeyRelease(rkey));
        }
    }

    fn key_click(&mut self, key: Key) {
        let _ = self.key_down(key);
        self.key_up(key);
    }

    fn get_key_state(&mut self, key: Key) -> bool {
        if let Some(custom) = &mut self.custom_keyboard {
            return custom.get_key_state(key);
        }
        // 鸿蒙不提供「查询全局按键状态」的接口，只能返回本进程自己注入过的键。
        self.pressed.contains(&key)
    }
}

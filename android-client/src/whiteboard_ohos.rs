//! 白板（多光标标注）在 OHOS 上的空实现。
//!
//! 上游白板是独立的 winit + softbuffer 窗口进程（X11/Win32 才能开透明覆盖窗），
//! 鸿蒙没有对应能力：第三方 HAP 无法在别的应用上叠加窗口。
//! 所以这里保留 `whiteboard::*` 的接口形状，行为退化为「不上报、不显示」，
//! 让 `server/input_service.rs` 的鼠标事件路径原样可用。

pub enum CustomEvent {
    Cursor(Cursor),
    Clear,
    Exit,
}

pub struct Cursor {
    pub x: f32,
    pub y: f32,
    pub argb: u32,
    pub btns: i32,
    pub text: String,
}

pub fn get_key_cursor(conn_id: i32) -> String {
    format!("{}-cursor", conn_id)
}

pub fn register_whiteboard(_k: String) {}

pub fn unregister_whiteboard(_k: String) {}

pub fn update_whiteboard(_k: String, _e: CustomEvent) {}

pub fn is_supported() -> bool {
    false
}

pub fn run() {
    hbb_common::log::info!("OHOS 不支持白板覆盖窗");
}

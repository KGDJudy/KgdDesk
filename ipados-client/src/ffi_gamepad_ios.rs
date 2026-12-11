//! 给 iOS `GameController` 框架调用的 C ABI（只有 iOS 目标编译）。
//!
//! 放在独立文件里而不是 `flutter_ffi.rs`：`flutter_rust_bridge_codegen` 会把
//! `flutter_ffi.rs` 里所有 `pub fn` 都当成 Flutter API 生成一圈 `wire_*` 包装，
//! 而这里的函数是给 Swift 直接 `@_silgen_name` 调用的，不需要（也不应该）出现
//! 在 Dart 绑定里。
//!
//! 事件语义见 `crate::gamepad_ids`：按键用 `btn::*`，轴用 `axis::*`，摇杆值域
//! -32767..=32767，扳机 0..=32767。

use crate::client::gamepad;

/// 实体手柄按键。返回 1 表示已转发给远端，0 表示直通关闭 / 没有活动会话。
#[no_mangle]
pub extern "C" fn kgd_gamepad_button(id: u32, index: u32, pressed: u32) -> u32 {
    gamepad::push_button(id, index, pressed != 0) as u32
}

/// 实体手柄摇杆 / 扳机。
#[no_mangle]
pub extern "C" fn kgd_gamepad_axis(id: u32, index: u32, value: i32) -> u32 {
    gamepad::push_axis(id, index, value) as u32
}

/// 松开该手柄全部按键、摇杆回中、扳机归零。
#[no_mangle]
pub extern "C" fn kgd_gamepad_reset(id: u32) {
    gamepad::push_reset(id);
}

/// 实体手柄直通是否已开启（Swift 侧断线 / 切后台时据此决定要不要先松键）。
#[no_mangle]
pub extern "C" fn kgd_gamepad_active() -> u32 {
    gamepad::is_gamepad_capture_running() as u32
}

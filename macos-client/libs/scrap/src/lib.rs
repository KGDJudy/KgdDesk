#[cfg(quartz)]
extern crate block;
#[macro_use]
extern crate cfg_if;
pub use hbb_common::libc;
#[cfg(dxgi)]
extern crate winapi;

pub use common::*;

#[cfg(quartz)]
pub mod quartz;

#[cfg(x11)]
pub mod x11;

#[cfg(all(x11, feature = "wayland"))]
pub mod wayland;

#[cfg(dxgi)]
pub mod dxgi;

#[cfg(target_os = "android")]
pub mod android;

mod common;

/// KgdDesk: Retina 采集被硬件编码上限挡下时的提示，只打一次。
#[cfg(quartz)]
pub(crate) fn log_retina_clamped_once(w: usize, h: usize, max_w: usize, max_h: usize) {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        hbb_common::log::info!(
            "KgdDesk: capture {}x{} exceeds hardware encoder limit {}x{} (software encode only, \
             a few fps), falling back to logical resolution",
            w,
            h,
            max_w,
            max_h
        );
    });
}

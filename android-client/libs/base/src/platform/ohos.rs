//! OpenHarmony（KaihongOS 等 OpenHarmony 发行版）平台适配。
//!
//! 这里只放「桌面 Linux 有、OHOS 没有」的最小替身：目前是崩溃时的系统提示框。
//! 真正的屏幕采集 / 输入注入在 scrap 与原生 NAPI 层实现，不在 base 里。

use hbb_common::ResultType;

/// OHOS 上没有 notify-send / zenity 这类桌面通知工具，退化为写日志。
pub fn system_message(title: &str, msg: &str, _forever: bool) -> ResultType<()> {
    log::error!("[system_message] {title}: {msg}");
    Ok(())
}

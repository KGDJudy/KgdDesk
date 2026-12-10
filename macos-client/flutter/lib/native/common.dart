import 'dart:io';

final isAndroid_ = Platform.isAndroid;
final isIOS_ = Platform.isIOS;
final isWindows_ = Platform.isWindows;
final isMacOS_ = Platform.isMacOS;

/// OpenHarmony / KaihongOS：Dart 侧 `Platform.operatingSystem` 报 `ohos`。
final isOhos_ = Platform.operatingSystem == 'ohos';

/// OHOS 走的是与桌面 Linux 相同的「通用 POSIX 桌面」分支（透明背景、标签页样式等），
/// 这样 UI 侧不会出现所有 OS 分支都不命中的空实现。
final isLinux_ = Platform.isLinux || isOhos_;
final isWeb_ = false;
final isWebDesktop_ = false;

final isDesktop_ =
    Platform.isWindows || Platform.isMacOS || Platform.isLinux || isOhos_;

final isWebOnWindows_ = false;
final isWebOnLinux_ = false;
final isWebOnMacOS_ = false;

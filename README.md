# KgdDesk 远程控制软件

[English](README.en.md) | 简体中文

KgdDesk 是一套自用的远程桌面软件，覆盖鸿蒙手机/平板控制端、Windows 被控端、macOS 客户端、iPadOS 控制端与 KaihongOS / 鸿蒙 PC 客户端 / 被控端，面向游戏串流、日常远控和现场排障场景。

KgdDesk is a self-hosted remote desktop suite: a HarmonyOS phone/tablet client, a Windows host, a macOS client, an iPadOS client, and a HarmonyOS PC host.

## 界面预览

### 鸿蒙手机 / 平板控制端

竖排连接信息浮窗 · 游戏模式（8.93 MB/s、71.6 fps、直连 TCP、硬解）：

![游戏模式与竖排连接信息浮窗](docs/screenshots/game-mode-vertical-panel.jpg)

横排连接信息浮窗贴屏幕底部单行显示：

![横排连接信息浮窗](docs/screenshots/remote-desktop-horizontal-panel.jpg)

应用内更新说明（按版本倒序，最新在上）：

![更新说明](docs/screenshots/release-notes-4.21.jpg)

### Windows 被控端

**显示** —— 虚拟显示器（ZakoVDD v0.18.2）状态与检查更新 / 卸载、分辨率（720p / 1080p / 1440p / 2160p）与刷新率（60 / 90 / 120 / 144Hz）、显示器配置：

<img src="docs/screenshots/windows-settings-display.png" width="760" alt="Windows 被控端 · 显示设置（虚拟显示器与分辨率）">

**关于 · 日志工具** —— 允许导出开关、一键导出诊断日志、删除历史日志（含文件数与总体积）；设备 ID 与指纹已隐藏：

<img src="docs/screenshots/windows-settings-about-log-tools.png" width="620" alt="Windows 被控端 · 关于与日志工具">

**输入与外设** —— 手柄直通（ViGEmBus 驱动状态）、触控板速度等：

<img src="docs/screenshots/windows-settings-input-gamepad.png" width="680" alt="Windows 被控端 · 输入与外设（手柄）">

### macOS 客户端（v2.0.4）

KgdDesk macOS 客户端 v2.0.4 设置界面：

关于页（版本 / 构建时间 / 导出日志，设备 ID 与指纹已隐藏）：

![macOS 关于页](docs/screenshots/macos-settings-about.png)

输入与设备：键盘模式、鼠标左右键交换、指针速度、手柄直通与摇杆死区：

![macOS 输入与设备](docs/screenshots/macos-settings-input.png)

显示：渲染模式（GPU 纹理 / CPU 软件）、画面缩放滤波、默认显示方式：

![macOS 显示设置](docs/screenshots/macos-settings-display.png)

显示：默认编解码（自动 / VP8 / VP9 / AV1 / H264 / H265）与其它默认选项：

![macOS 编解码设置](docs/screenshots/macos-settings-codec.png)

### KaihongOS 客户端 / 被控端（v1.0）

KaihongOS 6.0 及以上（x86_64 桌面版）客户端 / 被控端二合一，远控、设置与本机被控界面预览：

KgdDesk 远控 KaihongOS 被控端实拍，实时状态浮层显示速率、帧率、延迟、目标码率与编码：

<img src="docs/screenshots/kaihong-remote-control.jpg" width="880" alt="KaihongOS 客户端 / 被控端 · 远控实拍">

设置 → 远控体验 —— 分辨率、帧率、解码方式、超分辨率、体感助手、翻转 A/B、X/Y、显示本地鼠标指针、播放远端声音与音频采样率：

<img src="docs/screenshots/kaihong-settings-remote.png" width="700" alt="KaihongOS 客户端 · 设置与远控体验">

本机被控 —— 被控服务运行状态、本机 ID、临时密码与固定密码、设置固定密码 / 刷新临时密码 / 重新启动被控服务（ID 与密码已打码）：

<img src="docs/screenshots/kaihong-host.png" width="700" alt="KaihongOS 被控端 · 本机被控">

连接页 —— 连接远端、已保存连接（分组 / 排序 / 搜索 / 备份）与局域网设备：

<img src="docs/screenshots/kaihong-connect.png" width="700" alt="KaihongOS 客户端 · 连接页">

### Android 客户端 / 被控端（v1.0）

Android 7.0（API 24）及以上的手机 / 平板客户端与被控端二合一，被控服务默认关闭、按需授权，界面预览：

本机被控 —— 被控服务默认关闭；在「本机被控」页手动打开总开关并完成通知 / 悬浮窗 / 录屏授权后才会运行。页面显示运行状态、权限徽章（屏幕录制 / 输入控制 / 音频录制）、本机 ID、一次性密码与固定密码操作（ID 与密码已打码）：

<img src="docs/screenshots/android-host.png" width="360" alt="Android 被控端 · 本机被控">

远控实拍 —— Windows 控制端连接 Android 被控端（ID 已打码）：

<img src="docs/screenshots/android-remote-control.png" width="820" alt="Android 被控端 · 远控实拍">

设置 → 关于 —— 版本 1.0、构建日期、指纹、本机 ID、隐私声明、导出日志 / 日志开关 / 清除历史日志：

<img src="docs/screenshots/android-about.png" width="360" alt="Android 客户端 · 设置与关于">

## 子项目

| 目录 | 说明 | 平台 | 状态 |
| --- | --- | --- | --- |
| [`harmony-client/`](harmony-client/README.md) | 鸿蒙版客户端（ArkTS/ArkUI + C++ NAPI + Rust 核心） | HarmonyOS 手机 / 平板 | 已开源 |
| [`windows-client/`](windows-client/README.md) | Windows 客户端 / 被控端（含虚拟显示器 VDD） | Windows | 已开源 |
| [`macos-client/`](macos-client/README.md) | macOS 客户端 / 被控端 | macOS | 已开源 |
| [`ipados-client/`](ipados-client/README.md) | iPadOS 控制端（TrollStore 安装，iPadOS 16+） | iPadOS | 已开源 |
| [`kaihong-client/`](kaihong-client/README.md) | KaihongOS 客户端 / 被控端（ArkTS/ArkUI + C++ NAPI + Rust 核心） | KaihongOS / HarmonyOS PC（x86_64） | 已已开源 |
| [`android-client/`](android-client/README.md) | Android 客户端 / 被控端（Flutter + Kotlin 原生 + Rust 核心） | Android 7.0+ 手机 / 平板 | 已已开源 |

当前仓库已开放 **鸿蒙版客户端**、**Windows 被控端**、**macOS 客户端**、**iPadOS 控制端**、**KaihongOS 客户端 / 被控端** 与 **Android 客户端 / 被控端**；各端安装包均见 [Releases](https://github.com/KGDJudy/KgdDesk/releases)（iPadOS 端为未签名 IPA，经 TrollStore 侧载，iPadOS 16+，只做控制端；KaihongOS 端为 x86_64 HAP，要求 KaihongOS 6.0+；Android 端为 APK，要求 Android 7.0+，含通用包与 arm64-v8a / armeabi-v7a / x86_64 分发包），能力与构建说明见 [macos-client/README.md](macos-client/README.md)、[ipados-client/README.md](ipados-client/README.md)、[kaihong-client/README.md](kaihong-client/README.md)、[android-client/README.md](android-client/README.md)。

## 鸿蒙版客户端能力概览

- 连接 RustDesk 兼容的远程 ID，支持自建 ID / 中继 / API 服务器与 Server Key
- H.264 / H.265 / VP9 硬解码渲染，自适应分辨率按手机真实屏幕分辨率下发（不做 2 倍放大）
- 帧率可按上限锁定，游戏模式下追随用户设定（60 / 90 / 120）
- 多显示器切换，支持“以虚拟显示器当远端屏幕”的设备级开关
- 游戏模式：虚拟手柄、屏幕按键布局与编辑、性能优先、链路诊断
- 连接信息浮窗：速率、帧率、请求帧率、延迟、码率、编码、解码、链路等；位置可拖动并四边贴屏、排列可横竖切换且默认位分排列、显示项可勾选
- 鼠标 / 键盘 / 文本输入、双指缩放平移、剪切板文本同步、文件传输
- 一键导出 `KgdDesk-diagnostic-Harmony-<时间戳>.txt` 诊断日志

## Windows 被控端能力概览

- 虚拟显示器（ZakoVDD）：按需建屏、可设为主显示器，分辨率与刷新率可指定，无头机器也能出完整桌面
- 控制端可切换物理屏 / 虚拟屏，登录响应即携带完整显示器列表
- 60 / 90 / 120 fps 建屏，会话内刷新率只升不降，不被控制端的动态降帧拖回 60Hz
- 硬件编解码（NVENC / AMF / QSV）的 H.264 / H.265，单遍编码、一帧 VBV 码控
- DXGI 采集，访问丢失时原地重建采集器，不重启视频服务
- 鼠标 / 键盘 / 文本注入、剪切板文本同步、文件传输，兼容自建 ID / 中继服务器
- 日志工具：允许导出开关、一键导出、删除历史日志

### Windows 客户端（控制端）能力概览

同一个安装包同时具备控制端能力：`远程页 + 工具栏` 这套界面与协议实现沿用 RustDesk，装上就能反向控制别的机器。

- 连接任意 RustDesk 兼容的远程 ID，支持自建 ID / 中继 / API 服务器与 Server Key，直连优先、失败自动走中继
- 远程页窗口化与全屏切换、工具栏快捷操作，多显示器会话可在物理屏与虚拟屏之间切换
- 文本剪贴板同步与双向文件传输
- 键盘 / 鼠标操作注入到对端，控制端与被控端共用同一套输入映射
- 与鸿蒙版客户端、macOS 端互通，可互相控制

## macOS 客户端 / 被控端能力概览

macOS 端客户端与被控端合一：既能连别人的 RustDesk 兼容 ID，也能让这台 Mac 被鸿蒙手机 / Windows 端控制。界面 Flutter，采集、编解码、协议与输入注入在 Rust 层，走 VideoToolbox。

- 连接兼容 RustDesk 的远程 ID、中继与 API 服务器，可填自建服务器与 Server Key；直连优先，失败自动走中继
- 画面 H.265 优先，按对端能力回退 H.264 / VP9 / AV1 / VP8；GPU 纹理渲染，写入失败自动退回软件渲染；支持平滑 / 清晰两种缩放滤波
- 帧率可锁定上限，实际输出受本机解码能力约束，不为凑帧堆积延迟
- 声音：被控端用 ScreenCaptureKit 抓系统声音回环（48 kHz 立体声），拿不到回环时退回麦克风；Opus 编码
- 键鼠：`1:1 传输` 与 `Map` 字符两种键盘模式（被控端用中文 / 日文输入法需选 Map）、交换左右键、反转滚轮、指针速度，均即时生效
- 手柄直通：按键 / 摇杆 / 扳机原样转发，摇杆死区默认 8% 可调
- 文本剪贴板同步、双向文件传输
- 诊断：关于页日志开关、一键导出脱敏日志、清除历史日志

## iPadOS 控制端能力概览

iPad 端只做控制端：用 iPad 连接别人的 RustDesk 兼容 ID，或在局域网内直连。界面与协议沿用 KgdDesk 2.0.4 同源代码，安装包为未签名 IPA，经 TrollStore 自签装到 iPadOS 16 及以上的设备。**当前版本 1.0（构建号 11）**，从 1.0 起独立计数，不跟随 macOS 端。

- 连接兼容 RustDesk 的远程 ID、中继与 API 服务器，可填自建服务器与 Server Key；直连优先，失败自动走中继
- 画面 H.265 优先，按对端能力回退 H.264 / VP9 / AV1 / VP8；VideoToolbox 硬件解码，画面走 GPU 纹理渲染；平滑 / 清晰两种缩放滤波
- 帧率与码率会话内可调（帧率 5–240 FPS、码率 5–200 Mbps），实际输出受本机解码能力约束，不为凑帧堆积延迟
- 触屏直接映射为鼠标并支持双指滚动，蓝牙 / 妙控键盘支持 `1:1 传输` 与 `Map` 字符两种模式，指针速度、左右键交换、滚轮反转均可调
- 游戏模式：屏幕虚拟手柄（双摇杆 / 十字键 / ABXY / 肩键 / 扳机 / `STEAM`）、键位拖动与双指缩放、实体手柄直通、Steam 大屏
- 虚拟显示器：`⋮` 或游戏模式面板一次点击，给 Windows 被控端插一块虚拟屏并切过去
- 接收远端声音，麦克风上行可用于语音；文本剪贴板同步与双向文件传输
- 诊断：关于页一键导出脱敏日志（本机 ID、服务器地址、密码等已打码）、日志开关、清除历史日志；导出件在「文件」App → 我的 iPad → KgdDesk 里可取

界面预览（iPad 真机连 Windows 被控端，H.265、93 Mbps、4:2:0）：

游戏模式面板 —— 屏幕虚拟手柄开关、键位拖动与双指缩放改大小、Steam 大屏、物理手柄直通、虚拟显示器开关：

<img src="docs/screenshots/ipados-game-mode-panel.jpg" width="760" alt="iPadOS 控制端 · 游戏模式面板">

Steam 大屏模式下叠加屏幕虚拟手柄（14.4 MB/s、87 fps、延迟 20 ms、H.265）：

<img src="docs/screenshots/ipados-steam-bigpicture.jpg" width="760" alt="iPadOS 控制端 · Steam 大屏与屏幕虚拟手柄">

关于页 —— 版本 1.0、构建日期、导出日志 / 日志开关 / 清除历史日志（设备 ID 已打码）：

<img src="docs/screenshots/ipados-settings-about.jpg" width="760" alt="iPadOS 控制端 · 设置关于页">

会话菜单 —— 游戏模式、帧率、码率、以虚拟显示器当远端屏、系统密码、剪贴板、`Ctrl+Alt+Del`、重启 / 锁定、阻止用户输入、刷新画面、录屏、复制指纹：

<img src="docs/screenshots/ipados-session-menu.jpg" width="760" alt="iPadOS 控制端 · 会话菜单">

## KaihongOS 客户端 / 被控端能力概览

KaihongOS 6.0 及以上（x86_64 桌面版）客户端与被控端合一：既能连接别人的 RustDesk 兼容 ID，也能让这台机器被 Windows / macOS / 鸿蒙版等客户端控制。界面为 ArkTS/ArkUI，采集、编解码、协议与输入注入核心在 Rust 层。**当前版本 1.0**（versionCode `10000000`）。

- 连接兼容 RustDesk 的远程 ID，支持自建 ID / 中继 / API 服务器与 Server Key；直连优先，失败自动走中继
- 已保存连接支持分组、排序、搜索与备份，并提供局域网设备发现
- 远控体验可调：分辨率、帧率上限、解码方式、超分辨率、体感助手、翻转 A/B 与 X/Y、显示本地鼠标指针、播放远端声音与音频采样率
- 被控端启动后自动运行被控服务，显示本机 ID、临时密码与固定密码，支持设置固定密码、刷新临时密码、重新启动被控服务
- 屏幕采集基于 AVScreenCapture 原始 RGBA 流，关闭系统内容选择 Picker，并通过系统签名与 ACL 申请隐私授权豁免，连接后直接出画面
- 键鼠事件注入到本机，控制端与被控端共用同一套输入映射
- 诊断：一键导出 `KgdDesk-diagnostic-Kaihong-<时间戳>.txt`，记录权限、采集、连接生命周期与脱敏后的引擎日志

## Android 客户端 / 被控端能力概览

Android 7.0（API 24）及以上的手机 / 平板，客户端与被控端合一：界面为 Flutter（底部「连接 / 本机被控 / 设置」三页，主题色与图标沿用 KgdDesk 鸿蒙版 / KaihongOS 版），编解码、协议与网络核心为 Rust，屏幕采集、无障碍输入注入与前台服务由 Kotlin 原生层实现。**当前版本 1.0**（versionName `1.0`，通用包 versionCode `10000000`）。

- 连接 RustDesk 兼容的远程 ID，支持自建 ID / 中继 / API 服务器与 Server Key；已保存连接、扫码连接、文件管理、查看摄像头
- **被控默认关闭**：应用启动不会自动拉起被控服务，开机自启默认关闭；必须在「本机被控」页手动打开总开关，依次完成通知权限、悬浮窗权限与确认提示，再由系统 MediaProjection 弹出录屏授权，授权成功后才会启动前台服务；任一授权被拒绝都不会启动，关闭开关即停止
- 被控端显示本机 ID、一次性密码（可刷新）与固定密码设置，支持重启被控服务；权限徽章实时显示屏幕采集 / 输入控制 / 音频采集状态
- 屏幕采集走 MediaProjection + VirtualDisplay + ImageReader，采集帧交由 Rust 核心编码；远程键鼠通过无障碍服务「KgdDesk 输入控制」注入
- 可被 Windows / macOS / 鸿蒙版 / KaihongOS 等 RustDesk 兼容客户端控制
- 关于与日志：版本、构建日期、设备指纹、ID、隐私声明，导出日志 / 日志开关 / 清除历史日志
- 三种 ABI：arm64-v8a、armeabi-v7a、x86_64（通用包包含全部）

## 构建

- 鸿蒙版客户端：[harmony-client/README.md](harmony-client/README.md#构建)
- Windows 被控端：[windows-client/README.md](windows-client/README.md#构建)
- macOS 客户端：[macos-client/README.md](macos-client/README.md#从源码构建)
- iPadOS 控制端：[ipados-client/README.md](ipados-client/README.md#从源码构建)
- KaihongOS 客户端 / 被控端：[kaihong-client/README.md](kaihong-client/README.md#安装)
- Android 客户端 / 被控端：[android-client/README.md](android-client/README.md#从源码构建)

## 致谢

本项目的鸿蒙版客户端主要以「芝麻远控」（[oliverhy/StarRustDesk](https://github.com/oliverhy/StarRustDesk)）及原版 [RustDesk](https://github.com/rustdesk/rustdesk) 进行重新编译与二次开发，在此感谢「芝麻远控」作者 **oliverhy** 的大力支持与协助。

The HarmonyOS client is mainly a recompilation and secondary development based on “芝麻远控” (StarRustDesk by oliverhy) and the original RustDesk. Special thanks to oliverhy for the great support and assistance.

本项目的 KaihongOS 客户端 / 被控端沿用鸿蒙版客户端的界面风格与工程结构，被控端屏幕采集、键鼠注入与远程协议基于原版 RustDesk 核心二次开发。

本项目的 Android 客户端 / 被控端基于原版 RustDesk 的 Flutter 客户端与 Rust 核心二次开发，界面风格与配色参考 KgdDesk 鸿蒙版 / KaihongOS 客户端，被控端屏幕采集、无障碍输入注入与前台服务在 RustDesk Android 端基础上调整而来。

本项目的 Windows 被控端主要以 **Foundation Sunshine**（[AlkaidLab/foundation-sunshine](https://github.com/AlkaidLab/foundation-sunshine)）及原版 [RustDesk](https://github.com/rustdesk/rustdesk) 进行重新编译与二次开发，其编解码链路、低延迟编码参数与虚拟显示器方案（ZakoVDD，[qiin2333/zako-vdd](https://github.com/qiin2333/zako-vdd)）为本次改动提供了主要参考。

The Windows host is mainly a recompilation and secondary development based on Foundation Sunshine and the original RustDesk.

本项目的 macOS 客户端主要以「moonlight-macos-enhanced」（[skyhua0224/moonlight-macos-enhanced](https://github.com/skyhua0224/moonlight-macos-enhanced)）及原版 [RustDesk](https://github.com/rustdesk/rustdesk) 进行重新编译与二次开发：界面组织、设置项划分与串流体验参考前者，协议、采集编码链路与核心能力来自后者。

The macOS client is mainly a recompilation and secondary development based on "moonlight-macos-enhanced" and the original RustDesk.

## 许可证

尚未选择许可证。

No license has been selected yet. Add a license before publishing this project publicly.

## 免责声明

本项目为个人自用工具，按现状提供，不承诺可用性与安全性。请仅在你自己拥有或已获授权的设备上使用远程控制功能。

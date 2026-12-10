# KgdDesk 远程控制软件

[English](README.en.md) | 简体中文

KgdDesk 是一套自用的远程桌面软件，覆盖鸿蒙手机/平板控制端、Windows 被控端、macOS 客户端与鸿蒙 PC 被控端，面向游戏串流、日常远控和现场排障场景。

KgdDesk is a self-hosted remote desktop suite: a HarmonyOS phone/tablet client, a Windows host, a macOS client, and a HarmonyOS PC host.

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

## 子项目

| 目录 | 说明 | 平台 | 状态 |
| --- | --- | --- | --- |
| [`harmony-client/`](harmony-client/README.md) | 鸿蒙版客户端（ArkTS/ArkUI + C++ NAPI + Rust 核心） | HarmonyOS 手机 / 平板 | 已开源 |
| [`windows-client/`](windows-client/README.md) | Windows 客户端 / 被控端（含虚拟显示器 VDD） | Windows | 已开源 |
| [`macos-client/`](macos-client/README.md) | macOS 客户端 / 被控端 | macOS | 已开源 |
| `kaihong-client/` | 鸿蒙 PC 客户端 / 被控端 | KaihongOS / HarmonyOS PC | 规划中 |

当前仓库已开放 **鸿蒙版客户端**、**Windows 被控端** 与 **macOS 客户端**；macOS 端安装包见 [Releases](https://github.com/KGDJudy/KgdDesk/releases)，能力与构建说明见 [macos-client/README.md](macos-client/README.md)。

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

## 构建

- 鸿蒙版客户端：[harmony-client/README.md](harmony-client/README.md#构建)
- Windows 被控端：[windows-client/README.md](windows-client/README.md#构建)
- macOS 客户端：[macos-client/README.md](macos-client/README.md#从源码构建)

## 致谢

本项目的鸿蒙版客户端主要以「芝麻远控」（[oliverhy/StarRustDesk](https://github.com/oliverhy/StarRustDesk)）及原版 [RustDesk](https://github.com/rustdesk/rustdesk) 进行重新编译与二次开发，在此感谢「芝麻远控」作者 **oliverhy** 的大力支持与协助。

The HarmonyOS client is mainly a recompilation and secondary development based on “芝麻远控” (StarRustDesk by oliverhy) and the original RustDesk. Special thanks to oliverhy for the great support and assistance.

本项目的 Windows 被控端主要以 **Foundation Sunshine**（[AlkaidLab/foundation-sunshine](https://github.com/AlkaidLab/foundation-sunshine)）及原版 [RustDesk](https://github.com/rustdesk/rustdesk) 进行重新编译与二次开发，其编解码链路、低延迟编码参数与虚拟显示器方案（ZakoVDD，[qiin2333/zako-vdd](https://github.com/qiin2333/zako-vdd)）为本次改动提供了主要参考。

The Windows host is mainly a recompilation and secondary development based on Foundation Sunshine and the original RustDesk.

## 许可证

尚未选择许可证。

No license has been selected yet. Add a license before publishing this project publicly.

## 免责声明

本项目为个人自用工具，按现状提供，不承诺可用性与安全性。请仅在你自己拥有或已获授权的设备上使用远程控制功能。

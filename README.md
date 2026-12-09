# KgdDesk 远程控制软件

[English](README.en.md) | 简体中文

KgdDesk 是一套自用的远程桌面软件，覆盖鸿蒙手机/平板控制端、Windows 被控端与鸿蒙 PC 被控端，面向游戏串流、日常远控和现场排障场景。

KgdDesk is a self-hosted remote desktop suite: a HarmonyOS phone/tablet client, a Windows host, and a HarmonyOS PC host.

## 界面预览

竖排连接信息浮窗 · 游戏模式（8.93 MB/s、71.6 fps、直连 TCP、硬解）：

![游戏模式与竖排连接信息浮窗](docs/screenshots/game-mode-vertical-panel.jpg)

横排连接信息浮窗贴屏幕底部单行显示：

![横排连接信息浮窗](docs/screenshots/remote-desktop-horizontal-panel.jpg)

应用内更新说明（按版本倒序，最新在上）：

![更新说明](docs/screenshots/release-notes-4.21.jpg)

## 子项目

| 目录 | 说明 | 平台 | 状态 |
| --- | --- | --- | --- |
| [`harmony-client/`](harmony-client/README.md) | 鸿蒙版客户端（ArkTS/ArkUI + C++ NAPI + Rust 核心） | HarmonyOS 手机 / 平板 | 已开源 |
| [`windows-client/`](windows-client/README.md) | Windows 客户端 / 被控端（含虚拟显示器 VDD） | Windows | 待上传（占位说明） |
| [`macos-client/`](macos-client/README.md) | macOS 客户端 / 被控端 | macOS | 待上传（占位说明） |
| `kaihong-client/` | 鸿蒙 PC 客户端 / 被控端 | KaihongOS / HarmonyOS PC | 规划中 |

当前仓库已开放 **鸿蒙版客户端**；Windows 与 macOS 客户端目录已建好占位说明，代码整理后陆续提交。

## 鸿蒙版客户端能力概览

- 连接 RustDesk 兼容的远程 ID，支持自建 ID / 中继 / API 服务器与 Server Key
- H.264 / H.265 / VP9 硬解码渲染，自适应分辨率按手机真实屏幕分辨率下发（不做 2 倍放大）
- 帧率可按上限锁定，游戏模式下追随用户设定（60 / 90 / 120）
- 多显示器切换，支持“以虚拟显示器当远端屏幕”的设备级开关
- 游戏模式：虚拟手柄、屏幕按键布局与编辑、性能优先、链路诊断
- 连接信息浮窗：速率、帧率、请求帧率、延迟、码率、编码、解码、链路等；位置可拖动并四边贴屏、排列可横竖切换且默认位分排列、显示项可勾选
- 鼠标 / 键盘 / 文本输入、双指缩放平移、剪切板文本同步、文件传输
- 一键导出 `KgdDesk-diagnostic-Harmony-<时间戳>.txt` 诊断日志

## 构建

见 [鸿蒙版客户端构建说明](harmony-client/README.md#构建)。

## 致谢

本项目的鸿蒙版客户端主要以「芝麻远控」（[oliverhy/StarRustDesk](https://github.com/oliverhy/StarRustDesk)）及原版 [RustDesk](https://github.com/rustdesk/rustdesk) 进行重新编译与二次开发，在此感谢「芝麻远控」作者 **oliverhy** 的大力支持与协助。

The HarmonyOS client is mainly a recompilation and secondary development based on “芝麻远控” (StarRustDesk by oliverhy) and the original RustDesk. Special thanks to oliverhy for the great support and assistance.

## 许可证

尚未选择许可证。

No license has been selected yet. Add a license before publishing this project publicly.

## 免责声明

本项目为个人自用工具，按现状提供，不承诺可用性与安全性。请仅在你自己拥有或已获授权的设备上使用远程控制功能。

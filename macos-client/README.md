# macOS 客户端 · KgdDesk macOS Client（占位说明）

本目录用于存放 KgdDesk 的 macOS 端代码（客户端 / 被控端）。**代码尚未上传，此文件为占位说明。**

## 规划范围

- macOS 被控端：屏幕采集（ScreenCaptureKit）、硬件编码（VideoToolbox）、辅助功能与输入注入权限引导
- 客户端：连接 RustDesk 兼容的远程 ID，多显示器切换、缩放平移、键鼠与剪切板
- 与鸿蒙版客户端的协议互通：`TestDelay` / `SwitchDisplay` / `CaptureDisplays` / `Misc.toggle_virtual_display` 等
- 帧率与码率策略：锁定帧率上限、低码率高画质档位、延迟与链路诊断

## 目录规划

```
macos-client/
├── README.md          # 本文件
├── Sources/           # Swift / Objective-C 客户端与被控端
├── Resources/         # 权限描述、图标、打包脚本
├── scripts/           # 构建、签名、公证（notarize）脚本
└── docs/              # 构建与部署说明
```

## 构建与安装

上传后补充：Xcode 版本要求、依赖管理方式、`codesign` 与公证流程、屏幕录制与辅助功能权限的申请步骤。

## 说明

macOS 端需要「屏幕录制」与「辅助功能」系统权限，首次运行需在系统设置中手动授予。

## 致谢

与鸿蒙版客户端一致：本项目主要基于「芝麻远控」（[oliverhy/StarRustDesk](https://github.com/oliverhy/StarRustDesk)）及原版 [RustDesk](https://github.com/rustdesk/rustdesk) 重新编译与二次开发，感谢「芝麻远控」作者 **oliverhy** 的大力支持与协助。

## 许可证

尚未选择许可证（与仓库根保持一致）。

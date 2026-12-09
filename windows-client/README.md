# Windows 客户端 · KgdDesk Windows Client（占位说明）

本目录用于存放 KgdDesk 的 Windows 端代码（客户端 / 被控端）。**代码尚未上传，此文件为占位说明。**

## 规划范围

- Windows 被控端：屏幕采集与编码、多显示器枚举、输入注入、服务与托盘
- 虚拟显示器（VDD / 基地虚拟显示屏）：按需创建虚拟屏、可设为主屏、支持自定义分辨率与刷新率
- 与鸿蒙版客户端的协议互通：`TestDelay` / `SwitchDisplay` / `CaptureDisplays` / `Misc.toggle_virtual_display` 等
- 编码侧低延迟预设与码率自适应，配合客户端侧帧率锁定

## 目录规划

```
windows-client/
├── README.md          # 本文件
├── src/               # 采集 / 编码 / 输入 / 服务
├── vdd/               # 虚拟显示器驱动与安装脚本（zako_vdd 相关）
├── installer/         # 安装包与静默安装脚本
└── docs/              # 构建与部署说明
```

## 构建与安装

上传后补充：依赖（Visual Studio / Rust MSVC 工具链 / WDK）、构建命令、服务安装与卸载步骤、VDD 驱动安装注意事项。

## 说明

Windows 端涉及驱动与系统服务，请仅在已授权的设备上安装和使用。

## 致谢

与鸿蒙版客户端一致：本项目主要基于「芝麻远控」（[oliverhy/StarRustDesk](https://github.com/oliverhy/StarRustDesk)）及原版 [RustDesk](https://github.com/rustdesk/rustdesk) 重新编译与二次开发，感谢「芝麻远控」作者 **oliverhy** 的大力支持与协助。

## 许可证

尚未选择许可证（与仓库根保持一致）。

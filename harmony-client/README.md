# 鸿蒙版客户端 · KgdDesk HarmonyOS Client

KgdDesk 鸿蒙版客户端，运行于 HarmonyOS 手机与平板，用于连接 RustDesk 兼容的远程主机（Windows / 鸿蒙 PC）。界面为 ArkTS/ArkUI，桥接层为 C++ NAPI，网络与协议核心为 Rust。

## 版本

- 当前版本：`4.21`（versionCode `4210000`）
- 包名：`com.kgd.kgddesk`，入口 `EntryAbility`

## 界面预览

游戏模式下的竖排连接信息浮窗（8.93 MB/s、71.6 fps、直连 TCP、硬解）：

![游戏模式与竖排连接信息浮窗](docs/screenshots/game-mode-vertical-panel.jpg)

横排连接信息浮窗贴屏幕底部单行显示：

![横排连接信息浮窗](docs/screenshots/remote-desktop-horizontal-panel.jpg)

应用内更新说明（按版本倒序，最新在上）：

![更新说明](docs/screenshots/release-notes-4.21.jpg)

## 功能特性

- **远程连接**：兼容 RustDesk 协议的远程 ID，支持自建 ID 服务器、中继服务器、API 服务器与 Server Key
- **视频**：H.264 / H.265 / VP9，硬解码渲染；自适应分辨率按手机真实屏幕分辨率下发，不做 2 倍放大
- **帧率**：可锁定帧率上限，游戏模式下追随用户设定（60 / 90 / 120），并保留与服务端 QoS 解耦的独立 RTT 采样
- **多显示器**：远端屏幕列表实时刷新，支持切换，以及在已保存连接的 ⋯ 菜单里“以虚拟显示器当远端屏幕”
- **游戏模式**：虚拟手柄、屏幕按键布局与编辑、性能优先、链路诊断
- **连接信息浮窗**：速率、帧率、请求帧率、延迟、码率、编码、解码、链路等；位置可拖动并四边贴屏、排列可横竖切换且默认位分排列（竖排右上角 / 横排底部居中）、显示项可勾选
- **操作**：鼠标、实体/虚拟键盘、文本输入、双指缩放与平移、剪切板文本同步、文件传输
- **诊断**：一键导出 `KgdDesk-diagnostic-Harmony-<时间戳>.txt` 日志

## 构建

前置：DevEco Studio（含 OpenHarmony SDK）、Node.js、Rust 交叉编译目标 `aarch64-unknown-linux-ohos`。

```bash
# 1. 编译 Rust 核心
source ~/harmonyos-env/env.sh
cd entry/src/main/rust
cargo build --release --target aarch64-unknown-linux-ohos
cp target/aarch64-unknown-linux-ohos/release/librustdesk_core.a ../../libs/arm64-v8a/

# 2. 打包 HAP
cd ../../../..
./tools/build-release.sh
# 产物：dist/KgdDesk-<versionName>-<versionCode>.hap
```

只改 ArkTS/ArkUI（`.ets`）时不需要重编 Rust，直接跑第 2 步。

## 安装（hdc）

```bash
$HDC list targets
$HDC -t <target> install -r dist/KgdDesk-4.21-4210000.hap
$HDC -t <target> shell aa start -b com.kgd.kgddesk -a EntryAbility
```

必须使用 `install -r` 覆盖安装；卸载会清空已保存连接、密码与设置。

## 目录结构

```
AppScope/            应用级配置与资源（版本号在 app.json5）
entry/
├── src/main/ets/    ArkTS 界面与业务（RemotePage、ConnectionPage、widget/…）
├── src/main/cpp/    NAPI 桥接
├── src/main/rust/   Rust 网络与协议核心
└── libs/arm64-v8a/  预编译静态库
docs/                构建与发布说明、更新日志
tools/               打包脚本
design/              UI 设计稿与截图
dist/                构建产物（不入库）
```

## 更新说明

应用内「更新说明」按版本倒序展示，最新版本置顶；条目维护在 `entry/src/main/ets/widget/ReleaseNotesDialog.ets`。

## 致谢

本客户端主要以「芝麻远控」（[oliverhy/StarRustDesk](https://github.com/oliverhy/StarRustDesk)）及原版 [RustDesk](https://github.com/rustdesk/rustdesk) 进行重新编译与二次开发，感谢「芝麻远控」作者 **oliverhy** 的大力支持与协助。

## 许可证

尚未选择许可证。

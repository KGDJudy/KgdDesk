# Windows 被控端 · KgdDesk Windows Client

[English](#english) | 简体中文

KgdDesk 的 Windows 端，装在你**要被控制**的那台电脑上：屏幕采集与硬件编码、多显示器与虚拟显示器、输入注入，以系统服务常驻，供鸿蒙版客户端等控制端连接。

KgdDesk for Windows is the host side of the suite — screen capture and hardware encoding, multi-display and virtual display control, input injection, running as a background service.

[界面预览](#界面预览) · [能力概览](#能力概览) · [下载](#下载) · [构建](#构建) · [安装与卸载](#安装与卸载) · [配置与日志](#配置与日志) · [常见问题](#常见问题) · [致谢](#致谢)

## 界面预览

**虚拟显示器与分辨率**（显示 → 显示器配置 / 基地虚拟显示驱动 v0.18.2）

<img src="../docs/screenshots/windows-settings-display.png" width="760" alt="显示设置：显示器配置、虚拟显示器分辨率、刷新率与驱动状态">

**日志工具**（关于 → 允许导出日志 / 导出日志 / 删除历史日志）

<img src="../docs/screenshots/windows-settings-about-log-tools.png" width="620" alt="关于页：允许导出日志开关、导出日志、删除历史日志与日志文件统计">

**手柄直通**（输入与外设 → ViGEmBus 驱动）

<img src="../docs/screenshots/windows-settings-input-gamepad.png" width="680" alt="输入与外设：ViGEmBus 虚拟手柄驱动状态、重装最新版与卸载">

## 能力概览

- **虚拟显示器：** 基地虚拟显示驱动（开源 ZakoVDD）按需建屏，可指定分辨率与刷新率，并可**设为主显示器**——无头机器、云主机、拔掉显示器的笔记本也能输出完整桌面，且被控端物理屏不受影响。
- **分辨率与刷新率：** 档位 `1280×720` / `1920×1080` / `2560×1440` / `3840×2160`，刷新率 `60 / 90 / 120 / 144Hz` 可选，也可填自定义尺寸；默认「跟随控制端」，手机/平板远控时按控制端分辨率建屏，桌面分辨率与手机 1:1 对齐。
- **显示器配置：** 不更改 / 激活此显示器 / 设为主显示器 / 仅使用此显示器 四选，手机端远控时自动切到基地虚拟显示器。
- **控制端可切屏：** 登录响应即携带完整显示器列表（含虚拟屏），控制端菜单里能在物理屏与虚拟屏之间来回切换；切到物理屏时把主屏交还物理屏，不会留下一块空白的扩展区。
- **90 / 120 fps：** 虚拟屏按控制端帧率上限建屏，会话内刷新率**只升不降**——控制端的动态降帧只影响它自己的节流，不会把桌面刷新率拖回 60Hz。
- **硬件编解码：** 基于 NVENC / AMF / QSV 的 H.264 / H.265 编解码（`hwcodec` + `vram` 特性）：单遍编码、一帧 VBV 码控、关闭 lookahead 与 multipass，码率预算按实际帧率分配；1.7.8 起支持控制端下发的固定码率（`custom_bitrate`），不再受旧的 8 Mbps 上限限制，弱网时自动降码率、恢复后回到设定值。
- **采集鲁棒性：** DXGI 桌面复制为主，访问丢失时**原地重建采集器**（不重启视频服务、不断流），持续不可用时才退回 GDI。
- **手柄直通：** 依赖开源虚拟手柄驱动 ViGEmBus，设置页可一键「重装最新版」（自动从 GitHub 下载官方版，先卸载再安装，强制覆盖本地同版本或更高版本）与「卸载驱动」。
- **输入与基础能力：** 鼠标 / 键盘 / 文本注入、默认触控板速度可调、剪切板文本同步（1.7.7 起粘贴支持多行并保留空格与换行，`\r` / `\n` 会注入回车键，其余字符按 UTF-16 注入），文件传输（1.7.8 起修复文件传输卡死，见常见问题），沿用 RustDesk 的协议与实现；可接自建 ID / 中继服务器。
- **连接可靠性（→ 1.7.7）：** 首次连接遇到「被控端离线」或「中继超时」会自动重试（离线 45 秒窗口、中继超时 30 秒窗口，退避上限 8 秒）；连上后首帧迟迟不到时，先自动刷新关键帧（最多 2 次），再自动重连（最多 2 次），不再无限黑屏。
- **日志工具：** 「允许导出日志」开关、一键导出、删除历史日志，并在设置页显示现有日志文件数与占用体积。
- **关于页（1.7.8）：** 不再显示设备指纹（Fingerprint），只保留版本、构建日期与 ID。
- **图标：** 1.7.7 起桌面端 / 托盘 / 虚拟显示驱动安装器 / Flutter 资源（`icon.png` / `icon.ico` / `icon.svg`）以及 Android / iOS / macOS 的启动图标统一为 KgdDesk 图标，不再残留 RustDesk 蓝色图标。
- **驱动自维护：** 基地虚拟显示驱动支持「检查更新」（只读取 GitHub 版本号，安装/修复/更新时才下载）、「安装 / 修复 / 更新」与「卸载驱动」（连驱动包一并清理），卸载后远控回到修改物理屏分辨率的方式。全新安装会先入驱动库再自动创建 Root 枚举适配器节点，并在失败时把真实原因（pnputil 返回码 / 创建设备错误）带在提示里。

## 下载

从 [Releases](https://github.com/KGDJudy/KgdDesk/releases) 下载 `KgdDesk-1.7.8-Setup.exe`（当前 **1.7.8**）。

| 方式 | 命令 / 说明 |
| --- | --- |
| 图形安装 | 双击安装包按向导完成，需要管理员权限（安装服务与虚拟显示驱动） |
| 静默安装 | `KgdDesk-1.7.8-Setup.exe /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP-` |

系统要求：

- Windows 10 22H2 及以上，Windows 11 推荐；
- 显卡支持硬件编码（NVIDIA NVENC / AMD AMF / Intel QSV）时才有高帧率与低占用，否则退回软件编码；
- 安装虚拟显示驱动需要管理员权限，安装包会一并处理。

## 构建

### 前置依赖

| 依赖 | 说明 |
| --- | --- |
| Visual Studio 2022 生成工具 | MSVC v143 + Windows 10/11 SDK |
| Rust | stable，`x86_64-pc-windows-msvc` |
| Flutter | 3.x，`flutter doctor` 的 Windows 桌面项需通过 |
| vcpkg | ffmpeg 依赖，`hwcodec` 的 `vram` 特性需要 |
| Inno Setup 6 | 打包安装包时需要 |

### 编译

```powershell
# 1. Rust 核心（flutter 桥 + 硬件编解码）
cargo build --release --features flutter,hwcodec,vram --lib

# 2. Flutter 界面
cd flutter
flutter pub get
flutter build windows --release
```

版本号维护在三处，发布前一起改：`Cargo.toml`、`flutter/pubspec.yaml`（`version: <ver>+<build>`）、`version.txt`。

### 打包

Inno Setup 脚本 `installer/KgdDesk.iss`，配合 `installer/build_setup.ps1` 收集 payload 并替换版本号，产物为 `dist/KgdDesk-<version>-Setup.exe`。**本仓库当前安装包即 1.7.8。**

脚本里的工具链路径按开发机约定（`D:\kgd_ws\tools\...`），换机器构建时改 `build_setup.ps1` 顶部两行（`$Root`、`ISCC.exe` 路径）即可。

## 安装与卸载

| 位置 | 内容 |
| --- | --- |
| `C:\Program Files\KgdDesk\` | 程序、`librustdesk.dll`、Flutter 资源 |
| 服务 `KgdDesk` | 开机自启的系统服务（被控端主体） |
| `C:\ProgramData\KgdDesk\` | 配置，含显示输出偏好 `display_output.json` |
| 服务日志 | `C:\Windows\ServiceProfiles\LocalService\AppData\Roaming\KgdDesk\log\` |
| 用户侧日志 | `%APPDATA%\KgdDesk\log\` |

卸载：控制面板「应用」中卸载，或运行安装目录下的 `unins000.exe`；卸载会停止并移除服务。虚拟显示驱动可在设置页「卸载驱动」，或在「设备管理器 → 显示适配器」里卸载对应设备。

## 配置与日志

**显示输出偏好** `C:\ProgramData\KgdDesk\display_output.json`：

| 字段 | 取值 | 含义 |
| --- | --- | --- |
| `output` | `auto` / `physical` / `virtual` | 自动 / 只用物理屏 / 只用虚拟屏 |
| `layout` | `only` / `primary` / `extend` | 独占 / 虚拟屏当主屏且物理屏扩展 / 全扩展 |
| `virtual_mode` | `WxH@Hz` 或空 | 固定虚拟屏模式，空表示跟随控制端 |
| `last_mode` | `WxH@Hz` | 上一次实际使用的模式，登录时优先按它建屏 |

**命令行辅助**（在安装目录执行）：

```powershell
KgdDesk.exe --log-tools=state   # 开关状态、日志文件数、占用体积（JSON）
KgdDesk.exe --log-tools=off     # 关闭日志导出
KgdDesk.exe --log-tools=on      # 打开
KgdDesk.exe --log-tools=clear   # 删除历史日志
```

## 常见问题

- **控制端菜单里只有一块屏，切不到虚拟屏。** 1.7.3 起虚拟屏在登录前就建好并随登录响应下发，升级到 1.7.5 及以上即可。
- **切到物理屏后只看得到空白桌面。** 同样的旧版本问题，现在切物理屏会同时把主屏交还物理屏。
- **帧率停在 60 上不去。** 依次排查：显卡是否有硬件编码、控制端帧率上限是否设为 90 / 120、虚拟屏刷新率是否被降（1.7.5 起会话内只升不降）。服务端日志里 `video fps: target 90, sent …, encoded …, cap/conv/enc/send …` 会指出卡在取帧还是编码。
- **无头机器（无物理显示器）连上后没有画面。** 把「显示器配置」设为「仅使用此显示器」或「设为主显示器」，用虚拟屏当主屏。
- **手柄不识别。** 打开「输入与外设 → 手柄」，确认 ViGEmBus 驱动状态正常；异常时点「重装最新版」（需要管理员权限与联网）。
- **基地虚拟显示驱动一直安装失败（→ 1.7.6）。** 1.7.5 及以前在全新机器上执行完 `pnputil` 后，把「创建虚拟显示适配器」这一步错挂在了“设备已存在”判断下，导致设备节点从未创建、校验必然报「驱动安装未完成，请重启系统后重试」。1.7.6 起改为按“是否已有可用设备节点”判断并自动创建，失败提示也会带上 pnputil / 创建设备的具体错误；升级安装包后重新点「安装驱动」即可。
- **连多次才成功 / 提示被控端离线 / 一直黑屏（→ 1.7.7）。** 1.7.6 及以前首次连接不会自动重试，中继超时要等约 54 秒才报错，且首帧不到时没有任何超时处理，只能手动断开重连。1.7.7 起：首次连接也会自动重试；中继请求改为 5 次 × 6 秒；首帧看门狗每 4 秒检查一次，先刷新画面（最多 2 次）仍无画面就自动重连（最多 2 次）。
- **文件传输卡死，必须退出重开软件多试几次（→ 1.7.8）。** 被控端把文件操作委托给 `--cm` 连接管理器子进程，经命名管道 IPC 通信；此前 `start_ipc` 与 CM 侧都在同一个 `tokio::select!` 里既读又写同一条全双工管道，双向数据量大时（大文件、同时收发）双方都卡在 `send().await` 不再读，形成永久死锁，日志里会反复出现 `cm ipc connection closed: reset by the peer`。1.7.8 起把每条 IPC 连接的读、写拆成独立任务（写方向走无界队列 + 专用 writer task），读方向永不等待写，不再卡死。
- **Mac 控制 Windows 时码率被卡在 8M（→ 1.7.8）。** 控制端通过 `OptionMessage.custom_bitrate` 下发固定码率，此前 Windows 被控端不识别该字段，只能沿用按画质比例换算的旧上限。1.7.8 起完整支持：NVENC / VRAM / VPX / AOM 编码器均可直接设定目标码率（kbps），弱网拥塞时按 ABR 比例下调、网络恢复后回到设定值。
- **安装后服务启动失败。** 多为安全软件拦截服务注册或驱动安装，添加信任后重装；也请确认安装包来自本仓库 Releases。

## 目录结构

源码为本项目实际使用的 RustDesk 1.7.8 工作树快照（含全部本地改动），`libs/hbb_common` 已由子模块改为内置源码，克隆后可直接编译：

```text
windows-client/
├── README.md       本文件
├── src/            采集 / 编码 / 输入 / 服务 / 显示输出（display_output.rs、zako_vdd.rs、server/）
├── libs/scrap/     屏幕采集与编码封装（DXGI / GDI / hwcodec / vram）
├── flutter/        Flutter 界面（桌面设置页、远程页、工具栏）
├── installer/      安装包脚本（KgdDesk.iss / build_setup.ps1）
└── docs/           构建部署说明
```

主要本地改动集中在 `src/display_output.rs`（虚拟显示器输出与多显示器拓扑）、`src/zako_vdd.rs`（ZakoVDD 驱动）、`src/gamepad.rs` 与 `src/vigem_manager.rs`（手柄直通）、`src/server/`（切屏、帧率与编码参数）、`flutter/lib/desktop/`（设置页）。上游原始 README 保留为 `README.upstream.md`。

## 致谢

本 Windows 端主要以 **Foundation Sunshine**（[AlkaidLab/foundation-sunshine](https://github.com/AlkaidLab/foundation-sunshine)）及原版 **RustDesk**（[rustdesk/rustdesk](https://github.com/rustdesk/rustdesk)）进行重新编译与二次开发：

- 编解码链路与低延迟参数参考 Foundation Sunshine 的做法——单遍编码、一帧 VBV、关闭 lookahead / multipass、按实际帧率分配码率预算；
- 虚拟显示器能力基于同源的 ZakoVDD 驱动（[qiin2333/zako-vdd](https://github.com/qiin2333/zako-vdd)），手柄直通基于 ViGEmBus（[nefarius/ViGEmBus](https://github.com/nefarius/ViGEmBus)）；
- 采集、输入、协议、服务与界面来自 RustDesk。

感谢上述项目作者与贡献者的开源工作。本项目为个人自用衍生，与上游项目无隶属关系；相关问题请反馈到本仓库。

## 许可证

本目录代码衍生自 RustDesk，沿用上游的 **AGPL-3.0** 许可，`LICENCE` 保留上游原文；仓库其余部分的许可选择见根 README。

## 免责声明

本项目为个人自用工具，按现状提供，不承诺可用性与安全性。请仅在你自己拥有或已获授权的设备上使用远程控制功能。

## English

KgdDesk for Windows is the host side of the KgdDesk remote desktop suite, targeting Windows 10 22H2 / Windows 11. It handles DXGI screen capture, hardware H.264/H.265 encoding, multi-display and virtual display output (including headless machines), gamepad passthrough via ViGEmBus, input injection, and runs as a background service. Virtual display modes come in 720p/1080p/1440p/2160p at 60/90/120/144 Hz, follow the controller by default, and the refresh rate is never downgraded within a session.

This project is mainly a recompilation and secondary development based on [Foundation Sunshine](https://github.com/AlkaidLab/foundation-sunshine) and the original [RustDesk](https://github.com/rustdesk/rustdesk). The source stays under AGPL-3.0 as required by upstream.

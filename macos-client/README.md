<div align="center">

# KgdDesk for macOS

**KgdDesk macOS 客户端 / 被控端** · Flutter 界面 + Rust 核心 · 兼容 RustDesk 协议

![Version](https://img.shields.io/badge/version-2.0.9-blue)
![macOS](https://img.shields.io/badge/macOS-12.3%2B-black)
![Arch](https://img.shields.io/badge/arch-Intel%20x86__64-lightgrey)
![Codec](https://img.shields.io/badge/H.264%20%2F%20H.265-VideoToolbox-green)
![License](https://img.shields.io/badge/license-AGPL--3.0-orange)

简体中文 | [English](README.en.md)

</div>

`KgdDesk macOS` 是 KgdDesk 远程桌面套件的 macOS 端，客户端与被控端合一：既能连接别人的 RustDesk 兼容 ID，也能让这台 Mac 被鸿蒙手机 / Windows 端控制。界面用 Flutter 构建，屏幕采集、硬件编解码、协议与输入注入在 Rust 层，编码解码走 VideoToolbox。

**目录**：[界面预览](#界面预览) · [当前版本](#当前版本) · [功能](#功能) · [安装](#安装) · [显示与渲染](#显示与渲染) · [声音](#声音) · [键鼠与手柄](#键鼠与手柄) · [日志与诊断](#日志与诊断) · [已知限制](#已知限制) · [从源码构建](#从源码构建) · [问题反馈](#问题反馈) · [致谢](#致谢)

## 界面预览

设置 → 关于：版本与构建时间、设备指纹、ID，以及一键导出脱敏日志、日志总开关、清除历史日志。

<p align="center"><img src="docs/images/settings-about.png" width="880" alt="设置 · 关于：导出日志、日志开关、清除历史日志"></p>

设置 → 输入与设备：键盘传输模式、鼠标按键与滚轮方向、指针速度；手柄直通与摇杆死区。

<p align="center"><img src="docs/images/settings-input.png" width="880" alt="设置 · 输入与设备：键盘模式、鼠标、手柄"></p>

设置 → 显示：渲染模式可在 GPU 纹理与软件渲染之间切换，缩放滤波可选平滑或清晰。

<p align="center"><img src="docs/images/settings-display.png" width="880" alt="设置 · 显示：渲染模式与画面缩放滤波"></p>

设置 → 显示：默认编解码优先 H.265，对端不支持时自动回退 H.264 / VP9。

<p align="center"><img src="docs/images/settings-codec.png" width="880" alt="设置 · 显示：默认编解码与其它默认选项"></p>

## 当前版本

**2.0.9**（构建号 24）

- **自动码率修复**：修复点击「自动码率」被设置成固定 5 Mbps 的问题——前端 `_apply` 对所有值都做 `clamp(5000, 500000)`，把表示自动的 0 抬成了 5000；Rust 端 `custom_bitrate_kbps()` 读取配置时也做了同样的 clamp。现在 0 原样下发并正确识别为自动码率，恢复按画质档位与网络自适应。
- **帧率上不去修复**：自动模式不再被 30fps 封顶：自动模式不再被 30fps 封顶——客户端在连接/切画质时把自动上限（60fps，且不超过主屏刷新率）显式发给被控端（被控端缺省按 30 封顶），初始帧率直接取「解码能力 5/6 余量」与上限的较小值，负载低时每次 +25% 回升；解码能力不足或队列积压 >1/5 秒才降档。60Hz 屏自动跑到 60fps，日志 `Set fps to ... (cap c, decode_cap d, queue q)` 可直接核对。
- **延迟与操作卡顿修复**：`save_image_quality` 不再把帧率打回 30；队列深度触发降档阈值从 `decode_fps/2`（80fps 时等于 40 帧，几乎不生效）改为约 1/5 秒（至少 6 帧），避免积压拖高延迟。
- **自定义码率保护**：默认档改为 10 Mbps，快捷档 8/10/15/20/30 Mbps，弹窗提示 1440p 建议 8–30 Mbps（50–500 Mbps 实测解码单帧 20–45 ms，只剩 7–8fps）；旧版被控端不支持 `custom_bitrate` 时，等效画质比例上限压到 2.5×（1440p H.265 约 8–9 Mbps），避免 50–500 Mbps 档把旧端编码/传输拖垮。
- **码率自愈防误报**：仅在本机有实际帧率（≥5fps）且速率 ≥80 kB/s 时检查；静止画面不再每 8 秒刷 `image quality re-asserted: speed 0 kB/s`。
- **解码**：VideoToolbox 硬解出的 `CVPixelBuffer` 零拷贝直接交给 Flutter 纹理；1440p 单帧拷贝约 0.5 ms。
- **声音**：被控端用 ScreenCaptureKit 抓系统声音回环，48 kHz 立体声直通；拿不到回环时退回麦克风并记录日志。
- **采集**：Intel Mac 的 VideoToolbox 硬编有分辨率上限，超出时自动退回逻辑分辨率采集（6K 屏 6016×3384 → 3008×1692）。
- **日志**：关于页支持日志开关与清除历史日志；`video perf` 行包含 `net=` 实时接收速率。

## 功能

- **连接**：兼容 RustDesk 的远程 ID、中继与 API 服务器，可填自建服务器与 Server Key；直连优先，失败自动走中继。
- **画面**：H.265 优先，按对端能力回退 H.264 / VP9 / AV1 / VP8；GPU 纹理渲染，写入失败自动退回软件渲染；平滑（双线性）与清晰（最近邻）两种缩放滤波；默认原始尺寸或适应窗口。
- **码率**：工具栏「码率」可选自动码率（按画质档位与网络自适应）或自定义固定码率 5–500 Mbps（拖动 / 输入数值，1440p 建议 8–30 Mbps）。
- **帧率**：自动模式最高 60fps（不超过主屏刷新率）并按解码能力自动升降；也可手动锁定上限。
- **声音**：系统声音回环（被控端）与麦克风两种来源，Opus 48 kHz 编码。
- **键鼠**：1:1 物理位置与 Map 字符两种键盘模式（被控端用中文 / 日文输入法时要选 Map）；交换鼠标左右键、反转滚轮、指针速度调节，均即时生效。
- **手柄**：把本机手柄的按键、摇杆与扳机原样转发到被控端，不做按键映射；摇杆死区默认 8%，可调。
- **文件与剪贴板**：文本剪贴板同步、双向文件传输。
- **诊断**：一键导出脱敏日志；关闭日志开关后不再写盘；可清除历史日志释放空间。

## 安装

系统要求：建议 macOS 12.3 或更高 —— 系统声音回环依赖 ScreenCaptureKit，更早的系统仍可运行，但被控端只能采麦克风。当前发布包为 Intel `x86_64`，Apple 芯片机器通过 Rosetta 运行。

**第 1 步 · 下载**　从 Releases 下载 `KgdDesk-<版本>-macos-x64.dmg`。

**第 2 步 · 安装**　打开 DMG，把 `KgdDesk.app` 拖进「应用程序」。

**第 3 步 · 首次启动**　应用使用自签名证书，未做 Apple 公证。若提示「已损坏」或无法打开，右键应用选「打开」，或前往 **系统设置 → 隐私与安全性** 点「仍要打开」；仍被拦截时执行：

```bash
xattr -dr com.apple.quarantine /Applications/KgdDesk.app
```

**第 4 步 · 授予权限**　首次作为被控端连接时，按提示在 **系统设置 → 隐私与安全性** 中开启：

| 权限 | 用途 | 不授予的后果 |
| --- | --- | --- |
| 屏幕录制 | 采集桌面画面 | 被控端黑屏，只能看到壁纸或空白 |
| 辅助功能 | 注入键盘鼠标事件 | 能看不能操作 |
| 麦克风 | 仅麦克风音频模式 | 系统声音回环不受影响 |

## 显示与渲染

在 `设置 → 显示` 选择渲染模式：

- **自动（推荐）**：优先 GPU 纹理，纹理写入失败时自动退回软件渲染
- **纹理渲染（GPU）**：画面由 Flutter 引擎直接呈现，延迟最低
- **软件渲染（CPU）**：兼容性最好，画面全灰或花屏时选它

渲染模式在重新连接会话后生效；画面缩放滤波立即生效。默认编解码建议保持「自动」：优先 H.265 省带宽、画质更好，对端不支持时自动回退 H.264 / VP9。

## 声音

被控端默认采集**系统声音**（ScreenCaptureKit 回环，48 kHz 立体声），适合放视频、放音乐、游戏串流；需要说话时可在连接工具栏切换到麦克风。若系统版本过低或未授予权限，会自动退回默认输入设备并在日志中打印 `System audio loopback device` 或回退原因。

## 键鼠与手柄

- **键盘模式**：`1:1 传输` 按物理位置发送，适合游戏与快捷键；`Map` 按字符发送，被控端使用中文 / 日文输入法时必须选它，否则组词会乱。
- **鼠标**：交换左右键适合左手用户；反转滚轮适配 macOS 自然滚动方向，新连接生效。
- **手柄**：连接时自动开启直通，按键、摇杆、扳机原样转发；摇杆回中不准、画面自己漂移时把死区调大，想更灵敏就调小。

## 日志与诊断

- `设置 → 关于 → 导出日志`：把当前日志与历史日志脱敏后打包，可直接发给开发者。
- `日志开关`：关闭后不再写入本地日志，排查问题前记得重新打开。
- `清除历史日志`：删除历史日志与旧导出包，保留当前会话日志。

主控端日志里的 `video perf:` 一行包含 `recv/show/drop/decode/convert/copy/frame/queue`、`cap=`（解码吞吐上限）与 `net=`（实际接收速率）。`show` 长期低于 `recv`、`drop` 持续增长时，瓶颈通常在本机解码而不是网络；画面糊但 `net=` 远低于当前画质应有码率时，日志里会出现 `image quality re-asserted`，客户端会自动让被控端恢复码率。

## 已知限制

- 发布包只有 Intel 单架构，Apple 芯片需安装 Rosetta 2；通用二进制（universal）在计划中。
- 未做 Apple 公证，首次启动需手动放行，见「安装」第 3 步。
- Intel Mac 的 VideoToolbox 硬编存在分辨率上限（约 4096×2304），超出时会自动降低采集分辨率，避免硬编失败后回退软编。
- 解码走 VideoToolbox（FFmpeg 接口），解码后的 `CVPixelBuffer` 已零拷贝进入 Flutter 纹理（纹理合成本身在 FlutterMacOS 内走 Metal）；尚未做到把解码结果直接绑定为 Metal 纹理（需要 `CVMetalTextureCache` 自建渲染管线），当前不是性能瓶颈。
- 被控端只支持 macOS 自身的屏幕与输入，暂不支持虚拟显示器。
- 自定义固定码率需被控端为支持 `custom_bitrate` 的版本才精确生效；旧版被控端按等效画质比例近似（上限 2.5×，1440p H.265 约 8–9 Mbps）。1440p 下码率过高会让单帧解码耗时线性上升，反而掉帧，建议 8–30 Mbps。

## 从源码构建

依赖：Xcode 命令行工具、Flutter 3.x、Rust 工具链、vcpkg、libsodium。

```bash
git clone https://github.com/KGDJudy/KgdDesk.git
cd KgdDesk/macos-client

# 关键：screencapturekit 特性负责系统声音回环，漏掉它被控端只能抓麦克风
export VCPKG_ROOT="$PWD/vcpkg"
cargo build --release --features flutter,hwcodec,screencapturekit

# 一键打包（改版本号、编译、签名、生成 DMG）
./build_kgddesk.sh --no-bump
```

产物在 `dist/KgdDesk-<版本>-macos-x64.dmg`。`build_kgddesk.sh` 的 `ROOT` 自动取脚本所在目录，换机器不必改路径；签名身份 `KgdDesk Self Signed` 换成自己的证书即可（找不到证书时退回 ad-hoc 签名，代价是覆盖升级后系统权限要重新授权）。

## 目录结构

`libs/hbb_common` 是 git 子模块，克隆后先初始化：

```bash
git submodule update --init --recursive
```

```text
macos-client/
├── src/               协议、采集、编解码、输入注入与服务（macOS 平台适配在 src/platform/macos.rs）
├── libs/scrap/        屏幕采集与编码封装（ScreenCaptureKit / VideoToolbox / hwcodec）
├── flutter/           Flutter 界面（macOS Runner、设置页、远程页、工具栏）
├── res/               图标、资源与打包脚本
├── tools/             环境与签名辅助脚本（setup_signing.sh 用于生成自签名证书）
├── build_kgddesk.sh   一键打包（改版本号、编译、签名、生成 DMG）
├── Cargo.toml         Rust 核心与特性开关（flutter / hwcodec / screencapturekit）
└── README.upstream.md 上游 RustDesk 原始 README
```

`target/`、`vcpkg/`、`dist/`、`flutter/build/` 均为本地构建产物，不入库；`vcpkg` 需自行 clone 到 `macos-client/vcpkg` 并执行一次 `./bootstrap-vcpkg.sh`。

## 问题反馈

提交 Issue 时请附上：

- macOS 版本、机型与芯片（Intel / Apple 芯片）
- 对端系统与版本（鸿蒙 / Windows / macOS）
- 复现步骤，画面类问题附截图
- `设置 → 关于 → 导出日志` 生成的日志包

## 致谢

本项目的 macOS 客户端主要以「[moonlight-macos-enhanced](https://github.com/skyhua0224/moonlight-macos-enhanced)」及原版 [RustDesk](https://github.com/rustdesk/rustdesk) 进行重新编译与二次开发：界面组织、设置项划分与串流体验参考前者，协议、采集编码链路与核心能力来自后者。感谢两位作者的开源工作。

The macOS client is mainly a recompilation and secondary development based on "moonlight-macos-enhanced" and the original RustDesk.

## 许可证

本项目沿袭上游 RustDesk，采用 **AGPL-3.0** 许可证。二次分发或修改后提供网络服务时，需同样以 AGPL-3.0 开源。

<div align="center">

# KgdDesk for iPadOS

**KgdDesk iPadOS 控制端** · Flutter 界面 + Rust 核心 · 兼容 RustDesk 协议

![Version](https://img.shields.io/badge/version-1.0-blue)
![iPadOS](https://img.shields.io/badge/iPadOS-16.0%2B-black)
![Arch](https://img.shields.io/badge/arch-arm64-lightgrey)
![Install](https://img.shields.io/badge/install-TrollStore-green)
![License](https://img.shields.io/badge/license-AGPL--3.0-orange)

简体中文 | [English](README.en.md)

</div>

`KgdDesk iPadOS` 是 KgdDesk 远程桌面套件的 iPad 端，**只做控制端**：用 iPad 连接别人的 RustDesk 兼容 ID，或在局域网内直连这台设备。界面沿用 KgdDesk 的 Flutter 设置页与远程页，协议、解码、输入编码在 Rust 层，与 macOS 端同源。

源码基线是 KgdDesk 2.0.4（`macos-client/`），iPadOS 侧只做必要的平台适配，业务逻辑与界面不做分叉。

**目录**：[当前版本](#当前版本) · [功能](#功能) · [游戏模式](#游戏模式) · [安装](#安装) · [日志与诊断](#日志与诊断) · [与-macos-端的差异](#与-macos-端的差异) · [从源码构建](#从源码构建) · [相对上游的改动](#相对上游的改动) · [已知限制](#已知限制) · [问题反馈](#问题反馈) · [致谢](#致谢)

## 当前版本

**1.0**（构建号 11）

iPadOS 端从 **1.0** 开始独立计数，不跟随 macOS 端的 2.x：两端功能集差别大，绑在一起只会让版本号失去意义。要改版本号，改 `flutter/lib/mobile/pages/settings_page.dart` 里的 `kIpadOsVersion`，并在打包时同步 `--build-name`。

- **基线**：与 `macos-client/` 的 2.0.4 同一份源码，2.0.4 的全部修复（声音回环、帧率与 IDR 策略、纹理复用、日志工具）一并带过来；iPad 端受平台限制，其中与采集相关的部分不生效，见[与 macOS 端的差异](#与-macos-端的差异)。
- **安装包**：`arm64` 单架构、`MinimumOSVersion 16.0`、`UIDeviceFamily [iPhone, iPad]`，未签名，供 TrollStore 自签安装。
- **标识**：Bundle ID `com.kgd.kgddesk`，显示名 `KgdDesk`，图标与 macOS 端同一套（盾牌 + 显示器 + 手柄）。
- **关于页**：版本号显示 1.0，右侧链接改为项目地址 `https://github.com/KGDJudy/KgdDesk`。
- **日志**：隐私声明下方新增「导出日志 / 日志开关 / 清除历史日志」，导出内容自动脱敏；导出时会弹出系统的「存储到文件」面板，由你自行选择保存位置（本机、iCloud 云盘、外接盘均可），取消则文件留在沙盒 `Documents/exports`。

> 界面截图待真机验证通过后补充。

## 功能

- **连接**：兼容 RustDesk 的远程 ID、中继与 API 服务器，可填自建服务器与 Server Key；直连优先，失败自动走中继。
- **画面**：H.265 优先，按对端能力回退 H.264 / VP9 / AV1 / VP8；GPU 纹理渲染，写入失败自动退回软件渲染；平滑（双线性）与清晰（最近邻）两种缩放滤波。
- **帧率**：会话内「⋮ → 帧率」可选自动 / 30 / 60 / 90 / 120 FPS 或自定义（5–240），实际输出仍受 iPad 解码能力约束，不会为了凑帧堆积延迟。
- **码率**：会话内「⋮ → 码率」可选自动，或 5–200 Mbps 自定义；内部按被控端真实分辨率换算成 RustDesk 的码率比例，对话框里同时显示该分辨率下的协议上限。
- **游戏模式**：`⋮ → 游戏模式` 提供屏幕虚拟手柄（双摇杆 / 十字键 / ABXY / 肩键 / 扳机 / Steam 大屏按钮）、键位拖动与缩放、实体手柄直通，详见[游戏模式](#游戏模式)。
- **虚拟显示器**：`⋮ → 以虚拟显示器当远端屏（已开启 / 已关闭）`，被控端是装了 IDD 驱动的 Windows 时，一次点击即插一块虚拟屏并切过去。**连接时不会自动创建副屏**，只在手动开启时插屏。
- **声音**：接收远端声音；麦克风上行可用于语音（需授权麦克风）。
- **键鼠**：蓝牙 / 妙控键盘按 1:1 物理位置或 Map 字符两种模式发送；触屏直接映射为鼠标，支持双指滚动；指针速度、左右键交换、滚轮反转均可调。
- **文件与剪贴板**：文本剪贴板同步、双向文件传输，接收的文件可存入「文件」App。
- **诊断**：关于页一键导出脱敏日志、日志开关、清除历史日志；导出时可自己选保存位置，取消则留在「文件」App 的 `exports` 目录。
- **深链**：`KgdDesk://<对方ID>` 直接发起连接，可在 Safari、快捷指令或其他 App 里打开。

## 游戏模式

入口在远控会话的 `⋮` 菜单里，几块能力各自独立开关：

- **屏幕虚拟手柄**：叠加在远控画面上的一整套手柄，包括左右摇杆、十字键、ABXY、LB/RB/LT/RT、返回/菜单键和一个 `STEAM` 按钮。按键与摇杆按 `src/gamepad_ids.rs` 的编号，由 `src/client/pad_state.rs` 聚合成**整份状态快照**再以 `gamepad_event` 发给被控端，由被控端回放成一个本地虚拟手柄。
- **协议与鸿蒙版逐字节一致**：`GamepadEvent` 是快照而不是增量事件——`pad` 槽位（**实体手柄 0 / 屏幕手柄 1**）、`buttons` 用 XInput 位掩码（A=4096、B=8192、X=16384、Y=32768、LB=256、RB=512、BACK=32、START=16、GUIDE=1024、L3=64、R3=128、十字键 1/2/4/8）、四根摇杆 `-32768..32767`、扳机 `0..255`。字段号相同但类型不同时 protobuf 会静默丢弃，这正是早期"手柄完全没反应"的原因；现在与 `KgdDesk-Kaihong` 的 proto 完全对齐，鸿蒙能用的被控端 iPad 也能用。
- **键位修改**：`⋮ → 游戏模式 → 虚拟手柄键位修改`，每个键位都能拖动摆位、双指缩放改大小，布局存在本地选项里，退出会话后仍然保留，可一键恢复默认。手柄区域会独占触摸，不会顺带点到远端桌面。
- **Steam 大屏**：`STEAM` 按钮或 `游戏模式 → 打开 Steam 大屏模式` 会让 Windows 被控端执行 `steam://open/bigpicture`（走 Win+R，不需要在被控端装任何东西）。
- **物理手柄直通**：iPadOS 用系统 `GameController` 框架采集 Xbox / DualShock / DualSense / MFi 手柄，按键与摇杆按同一张编号表推给 Rust（槽位 0），再由 `pad_state` 聚合成快照直通给被控端，不做按键重映射。手柄先按系统设置里的蓝牙配对，配好后 `游戏模式` 里会显示已连接的设备名。
- **虚拟显示器开关**：`游戏模式 → 以虚拟显示器当远端屏（已开启 / 已关闭）`，和 `⋮` 菜单里的是同一个开关；连上 Windows 被控端时不会自动插屏，要在这里（或 `⋮`）主动打开。

直通能否生效，取决于**被控端**有没有手柄回放能力：必须是带手柄后端的 KgdDesk 构建（**原版 RustDesk 没有这套后端，收到 `gamepad_event` 会直接忽略**）。Windows 还需要 ViGEmBus 驱动与 `ViGEmClient.dll`，Linux 用 `uinput`（内核自带），macOS 需要带 `com.apple.developer.hid.virtual.device` 权限的签名。被控端不具备时手柄事件会被丢弃，屏幕虚拟手柄和实体手柄都不会有反应；iPad 侧日志里仍能看到 `gamepad state #N pad=1 buttons=0x1000 ...`，可据此判断事件确实已发出。

## 安装

系统要求：iPadOS **16.0** 及以上；设备需已安装 **TrollStore**（利用 CoreTrust 漏洞永久签名，支持 iPadOS 14.0 – 17.0 的部分版本，具体可用性以 TrollStore 官方兼容表为准）。**未越狱亦可**，但必须能装 TrollStore。

**第 1 步 · 取包**　从 Releases 下载 `KgdDesk-<版本>-ipados16-trollstore.ipa`。

> 1.0 的 IPA 尚未发布到 Releases（等待真机验证），需要时按[从源码构建](#从源码构建)自行打包；发布后此处的下载入口即生效。

**第 2 步 · 安装**（三种任选）

1. **Filza**：把 IPA 拷进 iPad，在 Filza 中点开该 IPA → 选择「用 TrollStore 打开」→ Install。
2. **文件 App / 隔空投送**：把 IPA 隔空投送到 iPad 并保存到「文件」，在 TrollStore 中点右上角 `+` → 选择该 IPA。
3. **URL 安装**：把 IPA 放到可直链的地址，在 TrollStore 的安装地址栏粘贴链接。

TrollStore 会自动完成签名与安装，无需 Apple ID，也不会过期。

**第 3 步 · 首次启动授权**

| 权限 | 用途 | 不授予的后果 |
| --- | --- | --- |
| 本地网络 | 局域网内发现与直连远端 | 只能走中继，局域网直连失效 |
| 麦克风 | 语音上行 | 只能听不能说 |
| 照片（仅添加） | 保存远端截图 / 接收的文件 | 存文件需改用「文件」App |

**注意**：卸载重装不会清除 TrollStore 的签名缓存；若换用其他 IPA 覆盖安装，请先在 TrollStore 中卸载旧版本，避免残留的 `com.kgd.kgddesk` 数据冲突。

## 日志与诊断

`设置 → 关于` 的隐私声明下面有三项，与 macOS 端一致：

- **导出日志**：把主日志与 `server/`、`cm/` 等子目录日志汇总成一个 txt，并把**本机 ID、服务器地址、`password` / `pwd` / `token` / `secret` 的值替换成 `***`**，可以直接发给开发者。导出完成后会弹出系统的「存储到文件」面板，保存位置由你选。
- **日志开关**：关闭后 Rust 侧把日志级别置为 `Off`，一行都不写盘；状态记在本地配置里，下次启动自动生效。排查问题前记得打开。
- **清除历史日志**：删掉除当前正在写的日志以外的历史文件，以及 `exports/` 里的旧导出件，并提示释放了多少空间。

iOS 沙盒里没有可写的系统日志目录，所以日志放在：

```text
Documents/logs/     日志与轮转文件（按天 + 单文件 16 MB 轮转，保留 90 个）
Documents/exports/  导出的 KgdDesk-logs-ios-<时间戳>.txt
```

`Info.plist` 打开了 `UIFileSharingEnabled` 与 `LSSupportsOpeningDocumentsInPlace`，这两个目录在 **「文件」App → 我的 iPad → KgdDesk** 里可见。导出日志时会拉起系统的「存储到文件」面板（`UIDocumentPickerViewController` 的导出模式），可以自己选保存目录；取消保存时文件仍留在 `Documents/exports`，也可以在「文件」App 里长按分享。

帧率、码率、手柄事件都会留痕：`flutter: set custom fps -> N`、`flutter: set custom image quality -> percent N`、`gamepad state #N pad=1 buttons=0x1000 lx=... connected=true`。排查「点了没生效」时先看这三行有没有出现——出现了说明指令已经出了 iPad，问题在被控端；没出现才是界面没发出去。

日志正文里的 `video perf:` 一行包含 `recv/show/drop/decode/convert/copy/frame/queue` 与 `cap=`（解码吞吐上限）。`show` 长期低于 `recv`、`drop` 持续增长时，瓶颈通常在本机解码而不是网络——这一条直接告诉你解码器吃不吃得下。`show` 现在在软渲染路径上也会计数（原先只有纹理渲染会计，移动端日志里恒为 0），所以 `recv>0 而 show=0` 就是「解码出来了但没送到界面」，`recv=0 且 show=0` 才是对端没发帧。

解码后端在建立会话时就会写明，搜 `decoder ready`：

| 日志 | 含义 |
| --- | --- |
| `decoder ready: hevc codec=H265 device=AV_HWDEVICE_TYPE_VIDEOTOOLBOX (硬件解码)` | 走的是 VideoToolbox，解码在媒体引擎上，CPU 基本不参与 |
| `decoder ready: hevc codec=H265 device=AV_HWDEVICE_TYPE_NONE (软件解码)` | 回退到了 libavcodec 软解；配合 `hardware decoder ... unavailable` 能看到失败原因 |
| `hwram frame: pixfmt AV_PIX_FMT_NV12 ...` | 硬解帧 transfer 到内存后的格式（软解出的是 `AV_PIX_FMT_YUV420P`） |

> 界面右上角的 `H265` 表示**远端用什么编码**（协商结果），不是本机用什么解码。解码方式只看上面这三行。

画面卡住排查看这四行：

| 日志 | 含义 |
| --- | --- |
| `video queue backlog (...), drop oldest, wait for key frame` | 队列堆到软上限，丢了最老的帧。丢帧=丢了参考帧，只能等对端的关键帧 |
| `request key frame for display #N, waited X.Xs` | 正在向被控端要关键帧；`waited` 是已经等了多久。**持续出现说明对端一直没给关键帧**，请求被丢，或者被控端正在重建编码器 |
| `key frame received, drop N stale frames queued before it` | 关键帧到了，顺手把排在它前面、已经失效的旧帧倒掉（否则解码器会报 `Could not find ref with POC`） |
| `no key frame for X.Xs, stop discarding and let the decoder resync` | 等够 6 秒还没等到，放弃干等，让解码器自己复位重同步 |

## 与 macOS 端的差异

同一份源码，iPadOS 受系统限制，以下几项**不能**与 macOS 端对齐，不是缺陷也不是待办：

| 能力 | macOS 端 | iPadOS 端 | 原因 |
| --- | --- | --- | --- |
| 被控端（让别人控制这台设备） | 支持 | **不支持** | iOS 沙盒不允许第三方 App 做全屏采集与系统级输入注入，上游 RustDesk 同样如此 |
| 手柄直通 | 支持（gilrs） | **支持（GameController）** | 采集端换成 iOS 系统框架，事件编号与协议不变；是否生效取决于被控端的虚拟手柄回放能力（见[游戏模式](#游戏模式)） |
| 硬件解码 | VideoToolbox | **VideoToolbox（默认开启）** | 上游 vcpkg 的 iOS ffmpeg 端口按 `--disable-videotoolbox` 构建，本项目改 `res/vcpkg/ffmpeg/portfile.cmake` 的 iOS 分支打开了 `h264/hevc_videotoolbox` hwaccel，`libs/scrap` 的 iOS 分支把 VideoToolbox 报给 hwcodec；建不起来时自动回退软解 |
| 系统声音回环 | ScreenCaptureKit | **不支持** | 被控端专属能力，控制端不需要 |
| 导出日志选目录 | 系统文件对话框 | **支持**（系统「存储到文件」面板） | 用 `UIDocumentPickerViewController` 导出模式实现，可选本机 / iCloud / 外接盘；取消时文件仍留在 `Documents/exports` |
| 版本号 | 2.0.4 | **1.0（独立计数）** | 两端功能集不同，不共享版本序列 |
| 虚拟显示器 | 客户端未提供开关 | **支持**（`⋮` / 游戏模式开关） | 虚拟屏必须由被控端的 IDD 驱动提供，所以仅对 Windows 被控端有意义；iPadOS 侧只负责插屏 + 切换显示，且**连接时不自动创建** |
| 签名与分发 | 自签名 + DMG | 未签名 IPA + TrollStore | iPadOS 无法侧载未签名应用，需要 TrollStore 提供 CoreTrust 签名 |

**实践建议**：iPad 上 H.264 / H.265 都走 VideoToolbox 硬件解码（媒体引擎），1080p 120fps、1440p 90fps 都在能力范围内，发热比软解低一个量级。若日志里出现 `decoder ready: ... (软件解码)`，说明 VT 在这台设备上没建起来（已自动回退，画面能看但会吃 CPU）。

## 从源码构建

依赖：Xcode 15.x（含 iOS SDK）、Flutter 3.24.x、Rust 工具链、vcpkg、libsodium、CocoaPods。

```bash
git clone https://github.com/KGDJudy/KgdDesk.git
cd KgdDesk/ipados-client
git submodule update --init --recursive
```

**第 1 步 · Rust 依赖（libc 补丁）**

上游 libc 不导出 iOS 需要的几个 Darwin 常量，直接编译会失败。脚本会从 cargo 缓存复制 `libc 0.2.191` 到 `vendor/libc/`，并把 4 处 `target_os = "macos"` 放宽为 `any(macos, ios)`（幂等，可重复执行）：

```bash
./tools/prepare_ios_deps.sh
```

**第 2 步 · iOS 依赖（vcpkg 交叉编译）**

```bash
# 重要：vcpkg 的 ffmpeg 端口拒绝含空格的路径，仓库必须放在无空格目录下
export VCPKG_ROOT="$PWD/vcpkg"          # vcpkg 需自行 clone 到此并 ./bootstrap-vcpkg.sh

"$VCPKG_ROOT/vcpkg" install --triplet arm64-ios \
  --x-install-root="$VCPKG_ROOT/installed"
```

**第 3 步 · Rust 静态库**

```bash
rustup target add aarch64-apple-ios

# IPHONEOS_DEPLOYMENT_TARGET 必须显式给出：aom / zstd 等预编译产物按 iOS 17.2
# 构建，链接器默认按 10.0 链接，会缺 ___chkstk_darwin 而链接失败。
export IPHONEOS_DEPLOYMENT_TARGET=16.0

cargo build --features flutter,hwcodec \
  --release --target aarch64-apple-ios --lib
```

注意这里**不要**加 `--locked`：打过 libc 补丁后 `Cargo.lock` 需要重新解析（`libc` 变成路径依赖），首次编译会由 cargo 自动改写。

产物在 `target/aarch64-apple-ios/release/liblibrustdesk.a`（约 210 MB），Xcode 工程已按这个相对路径链接。

> **改过 vcpkg 里的 ffmpeg 端口后必须连带重编 hwcodec。** rustc 会把 `-lstatic=avcodec/avutil/avformat` 的目标文件**捆进** `librustdesk.a`，而这份拷贝存在 hwcodec 的 rlib 里；`cargo clean -p` 对 git 依赖的 hwcodec 无效（会提示 `Removed 0 files`），结果就是新 ffmpeg 已经装好、静态库里却还是旧的 `hwcontext.o`（没有 VideoToolbox 引用，硬解静默退回软解）。删掉 `target/<triple>/release/build/hwcodec*` 与 `target/<triple>/release/deps/*hwcodec*` 再编一次即可，验证方法是 `ar t librustdesk.a | grep videotoolbox` 应出现 `videotoolbox.o` 与 `hwcontext_videotoolbox.o`。
>
> Xcode 侧同样需要 `-framework VideoToolbox`（以及 CoreVideo / CoreMedia / CoreFoundation），否则上述目标文件里的 `VTDecompressionSessionCreate` 无处解析；本仓库的 `Runner.xcodeproj` 已经加上。

**第 4 步 · CocoaPods**

```bash
cd flutter
flutter pub get
cd ios && pod install
```

大陆网络下 `cdn.cocoapods.org` 常被阻断，`Podfile` 支持用环境变量指向本地 Specs 镜像：

```bash
export KGD_SPECS_REPO=~/kgd-deps/cocoapods-specs.git   # 任意本地 Specs 裸仓库
pod install
```

不设置该变量时走默认 CDN，其他机器与 CI 可直接构建。

**第 5 步 · 打包 IPA（必须签名）**

```bash
./tools/build_ipa.sh                        # 默认 VERSION=1.0 BUILD=1
VERSION=1.1 BUILD=3 ./tools/build_ipa.sh    # 换版本
```

脚本做三件事：`flutter build ipa --release --no-codesign` → 逐个 framework 做 ad-hoc 签名 → 打 `Payload/` zip。

**这一步不能省，也不能只 zip 不签名。** `--no-codesign` 产出的 `.app` 里主二进制与 19 个 plugin framework 全都没有代码签名，而 iOS 15+ 的 dyld 在加载嵌入 framework 前会校验签名，未签名直接 SIGKILL——表现就是「装得上、点开就退回桌面」。TrollStore 的 ldid 只覆盖主二进制，不保证递归签 framework。

手动等价命令：

```bash
APP=flutter/build/ios/archive/Runner.xcarchive/Products/Applications/Runner.app
mkdir -p /tmp/ipa/Payload && cp -R "$APP" /tmp/ipa/Payload/KgdDesk.app
cd /tmp/ipa/Payload
for fw in KgdDesk.app/Frameworks/*.framework; do codesign -f -s - "$fw"; done
codesign -f -s - KgdDesk.app
codesign --verify --deep --strict KgdDesk.app      # 必须全绿
cd .. && zip -qryX KgdDesk-<版本>-ipados16-trollstore.ipa Payload
```

`zip` 的 `-X` 不能去：`codesign` 会顺带写入 `com.apple.provenance` 扩展属性，带进包会让体积膨胀且不必。

`--build-name` / `--build-number` 决定 `CFBundleShortVersionString` 与 `CFBundleVersion`；不传就会取 `pubspec.yaml` 里那份给 macOS 用的 2.0.4+19。Flutter 会把 `1.0` 规整成 `1.0.0`，脚本里用 `PlistBuddy` 写回字面值。

`Info.plist` 中的 `MinimumOSVersion` 由工程里的 `IPHONEOS_DEPLOYMENT_TARGET = 16.0` 决定，不要手工改，改工程设置后重新打包。

## 相对上游的改动

iPadOS 端与 `macos-client/` 的差异只有下面这些，其余文件逐字节相同。改 `macos-client/` 时把这些改动同步过来即可。

| 文件 | 改动 | 原因 |
| --- | --- | --- |
| `Cargo.toml` | 由 `tools/prepare_ios_deps.sh` 追加 `[patch.crates-io] libc = { path = "vendor/libc" }` | 上游 libc 仅在 `target_os = "macos"` 下导出 `sockaddr_ctl` / `CTLIOCGINFO` / `SYSPROTO_*` / `RTM_IFINFO2`，而 webrtc 依赖的 `nix`、`sysinfo` 在 iOS 目标上照样引用 |
| `patches/0001-ios-libc-constants.patch` | 上述 `Cargo.toml` 一段，加上 libc `src/unix/bsd/apple/mod.rs` 的 4 处 cfg 放宽 | 同上；macOS 行为不变 |
| `tools/prepare_ios_deps.sh` | 从 cargo 缓存取 `libc-0.2.191` 复制到 `vendor/libc/` 并打上面的补丁，幂等 | 不必把 5.7 MB 依赖整份塞进仓库 |
| `src/client.rs` | `gamepad` 模块按 `#[cfg(not(any(android, ios)))]` 保留原实现，iOS/Android 用 stub，stub 里补上 `push_button` / `push_axis` / `push_reset` 与「当前会话 + 直通开关」状态 | `gilrs` 无 iOS 后端，事件改由系统框架 / Flutter 推上来 |
| `src/client/io_loop.rs` | iOS 上跳过首帧后的 `virtual-display` 自动补发 | 上游会把「上次开过的虚拟屏」在重连时自动插上，iPad 端只在用户主动开启时才创建 |
| `src/client/io_loop.rs` | 丢帧后不再「只请求一次关键帧 + 2 秒限频」，改为**还处在丢弃态就每秒补发一次**，并在关键帧到达时倒掉排在它前面的失效旧帧 | 原先那次请求一旦落在被控端重建编码器的时间窗里被丢掉，客户端就一直跳过所有 P 帧干等，画面定格（实测卡过 66 秒）。限频只防重建风暴，不能防「请求丢失」 |
| `src/client.rs` | 视频线程给「等关键帧」加了 6 秒兜底：等不到就放开丢弃、重新要一次关键帧，让解码器复位重同步 | 硬件编码器 GOP 可以无限大，干等就是永久定格 |
| `src/flutter.rs` | 软渲染缓冲区（供 Dart 取帧）超过 2 秒没被取走就强行覆盖；软渲染路径也开始累加 `show` 计数 | 一帧缓冲的语义下，Dart 侧一次卡顿/丢事件就会让之后每一帧都被跳过，表现为画面定格 |
| `res/vcpkg/ffmpeg/portfile.cmake` | iOS 分支去掉 `--disable-hwaccels` / `--disable-videotoolbox`，改为 `--enable-videotoolbox` + `--enable-hwaccel=h264_videotoolbox,hevc_videotoolbox`，并把 `-mios-version-min` 提到 16.0、去掉已无用的 `-fembed-bitcode` | 上游 iOS 端口把 VideoToolbox 整个关掉，导致 iPad 只能软解；编码器仍全部关闭（iPad 只做客户端） |
| `libs/scrap/src/common/hwcodec.rs` | iOS 分支的 `HwCodecConfig::get()` 不再返回空配置，而是直接上报 `h264` / `hevc` + `AV_HWDEVICE_TYPE_VIDEOTOOLBOX`；`HwRamDecoder::new` 增加软解回退与 `decoder ready` 日志 | 空配置会让 `try_get` 永远拿到 `CodecInfo::soft()`；VT 不可用时若没有回退，这条 display 会直接黑屏 |
| `libs/scrap/src/common/codec.rs` | `enable_hwcodec_option()` 在 iOS 上由恒 `false` 改为恒 `true` | 这个开关是硬解的总闸，关着的话即使配置里有 VideoToolbox 也会被跳过 |
| `src/ffi_gamepad_ios.rs` | 新增：给 Swift `@_silgen_name` 调用的 C ABI（`kgd_gamepad_button` / `_axis` / `_reset` / `_active`） | Swift 采集到的手柄事件要能直接进 Rust；单独成文件是为了不被 `flutter_rust_bridge` 当成 Flutter API 生成包装 |
| `libs/base/protos/message.proto` | `GamepadEvent` 从「`button`/`axis` 增量事件」改为**整份状态快照**（`pad` / `buttons` 位掩码 / 四轴 / 双扳机 / `connected`），字段号与类型逐字对齐 `KgdDesk-Kaihong` 的 `vendor/hbb_common` | 被控端 Windows KgdDesk 只认快照；旧定义字段号相同但类型不同，protobuf 会静默丢弃，表现为「手柄完全没反应」 |
| `src/gamepad_ids.rs` | 保留按键序号（0..=18）供 Swift / Dart / gilrs 使用，新增 XInput 位常量与 `bit_of` / `index_of` 映射 | 输入层按序号上报，协议层按位掩码发送，两端各自清楚 |
| `src/client/pad_state.rs` | 新增：按 `(会话, 槽位)` 维护完整快照，逐键/逐轴更新后只在状态变化时发一条 `GamepadEvent`，并打 `gamepad state #N` 日志；槽位约定实体 0 / 屏幕 1 | 屏幕手柄、Swift 实体手柄、gilrs 三个输入源汇到一处，协议只有一份实现，重复/抖动自动去重 |
| `src/client.rs`、`src/client/gamepad.rs`、`src/flutter_ffi.rs` | 三个输入源改为调用 `pad_state`，删除各自的 `GamepadEvent` 构造；`session_gamepad_button/axis/reset` 签名不变 | 输入层不需要知道协议细节；Dart 侧改动最小 |
| `src/server/gamepad.rs` | `handle_gamepad` 收到快照后与上一份快照 diff，再按按键序号调用 uinput / ViGEm / 虚拟 HID 后端 | 后端仍是逐键/逐轴注入，协议换成快照后由这里还原 |
| `src/flutter_ffi.rs` | 新增 `session_gamepad_button` / `session_gamepad_axis` / `session_gamepad_reset` | 屏幕虚拟手柄走这三个函数，事件统一进 `pad_state` |
| `flutter/lib/mobile/widgets/kgd_game_mode.dart` | 新增：游戏模式面板（含虚拟显示器开关）、帧率面板、码率面板、屏幕虚拟手柄与键位编辑；面板状态放在 `show` 的 builder 外 | 本次功能的界面实现；状态写在 builder 里会被每次 `setState` 重置，表现为「点了没反应」 |
| `flutter/lib/mobile/pages/remote_page.dart` | `⋮` 菜单加入游戏模式 / 帧率 / 码率 / 虚拟显示器四项，会话中叠加虚拟手柄，进入会话后恢复手柄与画质设置 | 同上 |
| `flutter/ios/Runner/AppDelegate.swift` | 新增 `KgdGamepadBridge`：`GCController` 采集、按键/轴编号映射、`kgd/gamepad` 通道上报连接状态 | iOS 实体手柄直通 |
| `src/bridge_generated.rs`、`src/bridge_generated.io.rs`、`flutter/lib/generated_bridge.dart`、`flutter/{ios,macos}/Runner/bridge_generated.h` | 用 `flutter_rust_bridge_codegen 1.80.1` 重新生成，并去掉 cbindgen 重复输出的 X11 `XID` / `XserverRegion` / `XRectangle` typedef | 三个新手柄 FFI 需要绑定；重复 typedef 会让 iOS 的 PCH 编译失败 |
| `src/lib.rs` | `mod log_export` 的平台条件从「非 android/ios」放宽到「非 android」 | 让 iPadOS 也能导出脱敏日志 |
| `src/flutter_ffi.rs` | 四个日志 FFI（导出 / 开关 / 查状态 / 清除）同上放宽；`main_get_data_dir_ios` 里补 `init_log` 与「上次的日志开关」 | 文件日志要等 `APP_DIR` 就绪才能定路径，且 iOS 原先没有初始化文件日志 |
| `src/log_export.rs` | `sw_vers`、`system_profiler` 只在 macOS 上探测，其它平台直接给占位 | iOS 上没有这两个可执行文件 |
| `libs/hbb_common/src/config.rs` | `Config::log_path()` 增加 iOS 分支 → `Documents/logs`，并 `create_dir_all` | 默认分支会落到容器根目录，既不可预期，也进不了「文件」App |
| `flutter/lib/mobile/pages/settings_page.dart` | 版本显示改 1.0（`kIpadOsVersion`）、链接改项目地址、隐私声明下新增日志三项；导出日志后调原生面板选保存位置 | 版本独立计数 + 日志工具对齐 macOS 端 |
| `flutter/ios/Runner/AppDelegate.swift` | 新增 `KgdFileBridge`：`kgd/files` 通道 + `UIDocumentPickerViewController` 导出模式 | 让日志导出可以自定义保存位置 |
| `flutter/ios/Podfile` | `platform :ios, '16.0'`；`IPHONEOS_DEPLOYMENT_TARGET = '16.0'`；可选 `KGD_SPECS_REPO` 镜像 | iPadOS 16 最低版本 + 大陆网络可用 |
| `flutter/ios/Runner.xcodeproj/project.pbxproj` | 3 处部署目标 15.0 → 16.0；3 处 Bundle ID → `com.kgd.kgddesk` | 标识与最低系统 |
| `flutter/ios/Runner/Info.plist` | 显示名 → `KgdDesk`；新增本地网络 / 麦克风 / 相册三项权限描述与 `LSSupportsOpeningDocumentsInPlace`；删除 `UIApplicationSceneManifest` | 运行时授权、让 Documents 在「文件」App 里可浏览、回退到经典生命周期 |
| `flutter/ios/Runner/AppDelegate.swift` | `GeneratedPluginRegistrant.register` 放在 `didFinishLaunchingWithOptions`，删掉 `sceneWillConnect` | Flutter 3.24 的引擎按非 Scene 设计，手写 Scene 适配会让插件收到两次 launch 回调 |
| `flutter/ios/Runner/SceneDelegate.swift` | 改为自洽实现（自行建窗口），不再回调 `AppDelegate` | Info.plist 没有 Scene 配置时它不会被实例化，仅为工程完整保留 |
| `tools/build_ipa.sh` | 构建 + 逐 framework ad-hoc 签名 + 打 zip | `--no-codesign` 的产物未签名，装到 iOS 上点开即退 |
| `flutter/ios/Runner/Runner.entitlements` | 删除 `aps-environment` | TrollStore 自签带推送 entitlement 会安装失败 |
| `flutter/ios/Runner/bridge_generated.h` | 新增（从 `flutter/macos/Runner/` 复制） | iOS 侧 `bindings.h` 引用它，上游工程缺这个文件 |
| `flutter/ios/Runner/Assets.xcassets/AppIcon.appiconset/` | 24 张图标由 macOS 的 `AppIcon.icns` 重新生成（透明通道拍平为白底） | 与 macOS 端图标一致；iOS 图标不能带 alpha |
| `flutter/ios/exportOptions.plist` | Bundle ID → `com.kgd.kgddesk` | 签名 / 导出配置 |

`flutter/ios/Podfile.lock` **不入库**（其中的 Specs 仓库地址与机器相关），首次 `pod install` 自行生成；`Cargo.lock` 保持与 `macos-client/` 一致，打过 libc 补丁后由 cargo 在本地改写，同样不入库。

## 目录结构

`libs/hbb_common` 是 git 子模块，克隆后先初始化：

```bash
git submodule update --init --recursive
```

```text
ipados-client/
├── src/               协议、编解码、输入编码、日志导出（iOS 适配见 client.rs 与 log_export.rs）
├── libs/scrap/        采集与编码封装（iPad 端只用解码链路）
├── flutter/           Flutter 界面（ios Runner、设置页、远程页、工具栏）
├── patches/           iOS 构建补丁（libc 的 Darwin 常量 cfg 放宽）
├── tools/             prepare_ios_deps.sh：生成 vendor/libc 并打补丁
├── res/               图标、资源与打包脚本
├── Cargo.toml         Rust 核心与特性开关（flutter / hwcodec）
└── README.upstream.md 上游 RustDesk 原始 README
```

`target/`、`vcpkg/`、`dist/`、`flutter/build/`、`flutter/ios/Pods/`、`vendor/`（由准备脚本生成）均为本地构建产物，不入库。

## 已知限制

- 只能做控制端，不能作为被控端，见[与 macOS 端的差异](#与-macos-端的差异)。
- 实体手柄直通的**采集**在 iPad 侧已经实现，能否真正打到游戏里取决于被控端有没有虚拟手柄回放（Windows 需 ViGEmBus、Linux 用 uinput、macOS 需虚拟 HID 签名）。被控端不具备时屏幕虚拟手柄仍然可用，但同样依赖这套回放。
- 码率以 RustDesk 的「基准码率 × 比例」表达，不是绝对限速；某分辨率下能到的上限由协议决定（1080p 约 83 Mbps、4K 约 200 Mbps），对话框会给出当前分辨率的上限。
- 「以虚拟显示器当远端屏」依赖被控端的 IDD 驱动，且只对 Windows 被控端有效（当前 fork 的 `virtual_display_manager` 只在 Windows 上实现）。
- 视频优先走 VideoToolbox 硬解；VT 建不起来时会自动回退到 libavcodec 软解，此时高码率 H.265 会明显发热、掉帧（日志搜 `decoder ready` 可确认实际走了哪条）。
- 未签名 IPA，必须经 TrollStore 安装；无法在未装 TrollStore 的设备上运行。
- 版本号从 1.0 独立计数，与 macOS 端不共享序列，比较功能时请以提交记录为准。
- 未做真机回归（发布时的构建与校验只在包结构、`Info.plist`、图标、框架依赖与符号层面完成）。真机若闪退，优先检查 TrollStore 签名状态与权限描述是否完整。

## 问题反馈

提交 Issue 时请附上：

- iPad 型号与 iPadOS 版本、TrollStore 版本
- 对端系统与版本（macOS / Windows / 鸿蒙）
- 复现步骤，画面类问题附截图
- `设置 → 关于 → 导出日志` 生成的日志包（已脱敏）

## 致谢

本项目的 iPadOS 端由 `macos-client/` 的 2.0.4 源码适配而来，而 macOS 端主要以「[moonlight-macos-enhanced](https://github.com/skyhua0224/moonlight-macos-enhanced)」及原版 [RustDesk](https://github.com/rustdesk/rustdesk) 进行重新编译与二次开发：界面组织、设置项划分与串流体验参考前者，协议、采集编码链路与核心能力来自后者。感谢两位作者的开源工作。

The iPadOS client is adapted from the macOS 2.0.4 source tree, which is mainly a recompilation and secondary development based on "moonlight-macos-enhanced" and the original RustDesk.

## 许可证

本项目沿袭上游 RustDesk，采用 **AGPL-3.0** 许可证。二次分发或修改后提供网络服务时，需同样以 AGPL-3.0 开源。

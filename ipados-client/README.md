<div align="center">

# KgdDesk for iPadOS

**KgdDesk iPadOS 控制端** · Flutter 界面 + Rust 核心 · 兼容 RustDesk 协议

![Version](https://img.shields.io/badge/version-2.0.4-blue)
![iPadOS](https://img.shields.io/badge/iPadOS-16.0%2B-black)
![Arch](https://img.shields.io/badge/arch-arm64-lightgrey)
![Install](https://img.shields.io/badge/install-TrollStore-green)
![License](https://img.shields.io/badge/license-AGPL--3.0-orange)

简体中文 | [English](README.en.md)

</div>

`KgdDesk iPadOS` 是 KgdDesk 远程桌面套件的 iPad 端，**只做控制端**：用 iPad 连接别人的 RustDesk 兼容 ID，或在局域网内直连这台设备。界面沿用 KgdDesk 的 Flutter 设置页与远程页，协议、解码、输入编码在 Rust 层，与 macOS 端同源。

源码基线是 KgdDesk 2.0.4（`macos-client/`），iPadOS 侧只做必要的平台适配，业务逻辑与界面不做分叉。

**目录**：[当前版本](#当前版本) · [功能](#功能) · [安装](#安装) · [与-macos-端的差异](#与-macos-端的差异) · [从源码构建](#从源码构建) · [相对上游的改动](#相对上游的改动) · [已知限制](#已知限制) · [问题反馈](#问题反馈) · [致谢](#致谢)

## 当前版本

**2.0.4**（构建号 19）

- **基线**：与 `macos-client/` 的 2.0.4 同一份源码，2.0.4 的全部修复（声音回环、帧率与 IDR 策略、纹理复用、日志开关）一并带过来；iPad 端受平台限制，其中与采集相关的部分不生效，见[与 macOS 端的差异](#与-macos-端的差异)。
- **安装包**：`arm64` 单架构、`MinimumOSVersion 16.0`、`UIDeviceFamily [iPhone, iPad]`，未签名，供 TrollStore 自签安装。
- **标识**：Bundle ID `com.kgd.kgddesk`，显示名 `KgdDesk`，图标为 KgdDesk 全套 24 张 iOS 尺寸。
- **权限声明**：补齐本地网络、麦克风、相册三项 `UsageDescription`；移除 `aps-environment`（TrollStore 自签带推送 entitlement 会装不上）。

> 界面截图待真机验证通过后补充。

## 功能

- **连接**：兼容 RustDesk 的远程 ID、中继与 API 服务器，可填自建服务器与 Server Key；直连优先，失败自动走中继。
- **画面**：H.265 优先，按对端能力回退 H.264 / VP9 / AV1 / VP8；GPU 纹理渲染，写入失败自动退回软件渲染；平滑（双线性）与清晰（最近邻）两种缩放滤波。
- **帧率**：可锁定帧率上限，实际输出受 iPad 解码能力约束，不会为了凑帧堆积延迟。
- **声音**：接收远端声音；麦克风上行可用于语音（需授权麦克风）。
- **键鼠**：蓝牙 / 妙控键盘按 1:1 物理位置或 Map 字符两种模式发送；触屏直接映射为鼠标，支持双指滚动；指针速度、左右键交换、滚轮反转均可调。
- **文件与剪贴板**：文本剪贴板同步、双向文件传输，接收的文件可存入「文件」App。
- **诊断**：一键导出脱敏日志；关闭日志开关后不再写盘；可清除历史日志释放空间。

## 安装

系统要求：iPadOS **16.0** 及以上；设备需已安装 **TrollStore**（利用 CoreTrust 漏洞永久签名，支持 iPadOS 14.0 – 17.0 的部分版本，具体可用性以 TrollStore 官方兼容表为准）。**未越狱亦可**，但必须能装 TrollStore。

**第 1 步 · 取包**　从 Releases 下载 `KgdDesk-<版本>-ipados16-trollstore.ipa`。

> 2.0.4 的 IPA 尚未发布到 Releases（等待真机验证），需要时按[从源码构建](#从源码构建)自行打包；发布后此处的下载入口即生效。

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

## 与 macOS 端的差异

同一份源码，iPadOS 受系统限制，以下几项**不能**与 macOS 端对齐，不是缺陷也不是待办：

| 能力 | macOS 端 | iPadOS 端 | 原因 |
| --- | --- | --- | --- |
| 被控端（让别人控制这台设备） | 支持 | **不支持** | iOS 沙盒不允许第三方 App 做全屏采集与系统级输入注入，上游 RustDesk 同样如此 |
| 手柄直通 | 支持（gilrs） | **空实现** | `gilrs` 没有 iOS 后端，Rust 层用 stub 兜住调用，UI 不报错但不生效 |
| 硬件解码 | VideoToolbox | **软解** | vcpkg 的 iOS ffmpeg 端口按 `--disable-videotoolbox` 构建；需要硬解得改 `res/vcpkg/ffmpeg/portfile.cmake` 的 iOS 分支并重编 |
| 系统声音回环 | ScreenCaptureKit | **不支持** | 同上，被控端专属能力，控制端不需要 |
| 虚拟显示器 | 不支持 | 不支持 | 两端都没有 |
| 签名与分发 | 自签名 + DMG | 未签名 IPA + TrollStore | iPadOS 无法侧载未签名应用，需要 TrollStore 提供 CoreTrust 签名 |

**实践建议**：iPad 上软解 H.264 很轻松，H.265 高码率 4K 会吃 CPU、发热偏高。远端编码建议优先设成 H.264；确实要用 H.265 时把分辨率压到 1440p 以内。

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

cargo build --features flutter,hwcodec \
  --release --target aarch64-apple-ios --lib
```

注意这里**不要**加 `--locked`：打过 libc 补丁后 `Cargo.lock` 需要重新解析（`libc` 变成路径依赖），首次编译会由 cargo 自动改写。

产物在 `target/aarch64-apple-ios/release/liblibrustdesk.a`（约 210 MB），Xcode 工程已按这个相对路径链接。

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

**第 5 步 · 打包 IPA**

```bash
cd .. && cd ..     # 回到 ipados-client/
flutter build ipa --release --no-codesign
```

产物是 `flutter/build/ios/archive/Runner.xcarchive`。TrollStore 只要求标准 `Payload/` 结构，未签名即可：

```bash
cd flutter/build/ios/archive/Runner.xcarchive/Products/Applications
mkdir -p /tmp/ipa/Payload && cp -R Runner.app /tmp/ipa/Payload/KgdDesk.app
cd /tmp/ipa && zip -qry KgdDesk-2.0.4-ipados16-trollstore.ipa Payload
```

`Info.plist` 中的 `MinimumOSVersion` 由 `IPHONEOS_DEPLOYMENT_TARGET = 16.0` 决定，不要手工改，改工程设置后重新打包。

## 相对上游的改动

iPadOS 端与 `macos-client/` 的差异只有下面这些，其余文件逐字节相同。改 `macos-client/` 时把这些改动同步过来即可。

| 文件 | 改动 | 原因 |
| --- | --- | --- |
| `Cargo.toml` | 由 `tools/prepare_ios_deps.sh` 追加 `[patch.crates-io] libc = { path = "vendor/libc" }` | 上游 libc 仅在 `target_os = "macos"` 下导出 `sockaddr_ctl` / `CTLIOCGINFO` / `SYSPROTO_*` / `RTM_IFINFO2`，而 webrtc 依赖的 `nix`、`sysinfo` 在 iOS 目标上照样引用 |
| `patches/0001-ios-libc-constants.patch` | 上述 `Cargo.toml` 一段，加上 libc `src/unix/bsd/apple/mod.rs` 的 4 处 cfg 放宽 | 同上；macOS 行为不变 |
| `tools/prepare_ios_deps.sh` | 从 cargo 缓存取 `libc-0.2.191` 复制到 `vendor/libc/` 并打上面的补丁，幂等 | 不必把 5.7 MB 依赖整份塞进仓库 |
| `src/client.rs` | `gamepad` 模块按 `#[cfg(not(any(android, ios)))]` 保留原实现，iOS/Android 走空实现 stub | `gilrs` 无 iOS 后端 |
| `flutter/ios/Podfile` | `platform :ios, '16.0'`；`IPHONEOS_DEPLOYMENT_TARGET = '16.0'`；可选 `KGD_SPECS_REPO` 镜像 | iPadOS 16 最低版本 + 大陆网络可用 |
| `flutter/ios/Runner.xcodeproj/project.pbxproj` | 3 处部署目标 15.0 → 16.0；3 处 Bundle ID → `com.kgd.kgddesk` | 标识与最低系统 |
| `flutter/ios/Runner/Info.plist` | 显示名 → `KgdDesk`；新增本地网络 / 麦克风 / 相册三项权限描述 | 上架与运行时授权都需要 |
| `flutter/ios/Runner/Runner.entitlements` | 删除 `aps-environment` | TrollStore 自签带推送 entitlement 会安装失败 |
| `flutter/ios/Runner/bridge_generated.h` | 新增（从 `flutter/macos/Runner/` 复制） | iOS 侧 `bindings.h` 引用它，上游工程缺这个文件 |
| `flutter/ios/Runner/Assets.xcassets/AppIcon.appiconset/` | 24 张图标换成 KgdDesk 图标 | 品牌一致性 |
| `flutter/ios/exportOptions.plist` | Bundle ID → `com.kgd.kgddesk` | 签名 / 导出配置 |

`flutter/ios/Podfile.lock` **不入库**（其中的 Specs 仓库地址与机器相关），首次 `pod install` 自行生成；`Cargo.lock` 保持与 `macos-client/` 一致，打过 libc 补丁后由 cargo 在本地改写，同样不入库。

## 目录结构

`libs/hbb_common` 是 git 子模块，克隆后先初始化：

```bash
git submodule update --init --recursive
```

```text
ipados-client/
├── src/               协议、编解码、输入编码（iOS 适配见 src/client.rs 的 gamepad stub）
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
- 手柄直通为空实现，UI 保留但无效。
- 视频为软解，高码率 H.265 会明显发热、掉帧。
- 未签名 IPA，必须经 TrollStore 安装；无法在未装 TrollStore 的设备上运行。
- 未做真机回归（本项目发布时的构建与校验只在包结构、`Info.plist`、框架依赖与符号层面完成）。真机若闪退，优先检查 TrollStore 签名状态与权限描述是否完整。

## 问题反馈

提交 Issue 时请附上：

- iPad 型号与 iPadOS 版本、TrollStore 版本
- 对端系统与版本（macOS / Windows / 鸿蒙）
- 复现步骤，画面类问题附截图
- `设置 → 关于 → 导出日志` 生成的日志包

## 致谢

本项目的 iPadOS 端由 `macos-client/` 的 2.0.4 源码适配而来，而 macOS 端主要以「[moonlight-macos-enhanced](https://github.com/skyhua0224/moonlight-macos-enhanced)」及原版 [RustDesk](https://github.com/rustdesk/rustdesk) 进行重新编译与二次开发：界面组织、设置项划分与串流体验参考前者，协议、采集编码链路与核心能力来自后者。感谢两位作者的开源工作。

The iPadOS client is adapted from the macOS 2.0.4 source tree, which is mainly a recompilation and secondary development based on "moonlight-macos-enhanced" and the original RustDesk.

## 许可证

本项目沿袭上游 RustDesk，采用 **AGPL-3.0** 许可证。二次分发或修改后提供网络服务时，需同样以 AGPL-3.0 开源。

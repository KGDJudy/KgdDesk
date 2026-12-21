# Android 客户端 / 被控端 · KgdDesk Android Client

KgdDesk Android 客户端 / 被控端二合一，运行于 Android 7.0（API 24）及以上的手机与平板。既能作为控制端连接 RustDesk 兼容的远程主机，也能让本机被其他 KgdDesk / RustDesk 客户端远程控制。界面为 Flutter，编解码、协议与网络核心为 Rust，屏幕采集、输入注入与前台服务由 Android 原生层（Kotlin）实现。

## 版本

- 当前版本：`1.0`
- 包名：`com.kgd.kgddesk`，应用名 `KgdDesk`
- 系统要求：Android 7.0（API 24）及以上，targetSdk 36
- 支持架构：`arm64-v8a` / `armeabi-v7a` / `x86_64`（通用包包含全部）
- 安装包：`KgdDesk-1.0-android-universal.apk` 及各 ABI 分发包，见 [Releases](https://github.com/KGDJudy/KgdDesk/releases)

## 界面预览

本机被控 —— 被控服务默认关闭，手动开启并完成授权后显示运行状态与权限徽章（屏幕录制 / 输入控制 / 音频录制），以及本机 ID、一次性密码、设置固定密码 / 刷新随机密码 / 重启被控服务（ID 与密码已打码）：

<img src="../docs/screenshots/android-host.png" width="360" alt="Android 被控端 · 本机被控">

远控实拍 —— Windows 控制端连接 Android 被控端（ID 已打码）：

<img src="../docs/screenshots/android-remote-control.png" width="820" alt="Android 被控端 · 远控实拍">

设置 → 关于 —— 版本 1.0、构建日期、指纹、本机 ID、隐私声明、导出日志 / 日志开关 / 清除历史日志：

<img src="../docs/screenshots/android-about.png" width="360" alt="Android 客户端 · 设置与关于">

## 功能特性

### 控制端

- 连接 RustDesk 兼容的远程 ID，支持自建 ID / 中继 / API 服务器与 Server Key
- 远程画面实时渲染，触控映射鼠标、软键盘与剪贴板输入
- 已保存连接、扫码连接、文件管理、查看摄像头等客户端页面
- 设置页覆盖安全、隐私、网络、显示、音频与日志；关于页支持导出日志、日志开关与清除历史日志

### 被控端（本机被控）

- **默认关闭**：应用启动不会自动拉起被控服务，开机自启默认关闭；只有用户在「本机被控」页手动打开开关并完成系统授权后才会运行
- **开启流程**：打开开关 → 请求通知权限（Android 13+）与悬浮窗权限 → 弹出确认框说明将采集屏幕并接收输入控制 → 同意后触发系统录屏（MediaProjection）授权弹窗 → 授权成功后启动被控前台服务；任意一步拒绝都不会启动，关闭开关即停止服务
- **屏幕采集**：MediaProjection + VirtualDisplay + ImageReader，采集帧交给 Rust 核心编码后推给控制端
- **输入控制**：无障碍服务「KgdDesk 输入控制」注入鼠标 / 键盘事件，可在「本机被控」页的权限列表跳转开启
- **状态与凭据**：本机 ID、一次性密码（可刷新）、固定密码设置、重启被控服务；权限徽章实时显示屏幕采集 / 输入控制 / 音频采集状态
- 可被 Windows / macOS / 鸿蒙版 / KaihongOS 以及其他 RustDesk 兼容客户端控制

## 安装

```bash
# 通用包（含三种 ABI，体积较大）
adb install -r KgdDesk-1.0-android-universal.apk
# 或按设备架构选择分发包
adb install -r KgdDesk-1.0-android-arm64-v8a.apk
```

也可以把 APK 拷到手机上，允许「安装未知来源应用」后直接安装。

1. 首次启动授予通知权限（Android 13+ 建议允许，被控运行时的常驻通知依赖它）
2. 打开底部「本机被控」，打开被控服务总开关，按引导完成通知 / 悬浮窗 / 录屏授权
3. 在「本机被控」的权限列表里开启无障碍「KgdDesk 输入控制」，才能接受远程键鼠操作
4. 在「连接」页输入对方 ID 与密码即可远控其他机器；同一台设备也可以同时作为控制端使用

## 从源码构建

前置：

- Flutter 3.24.5（需应用 `.github/patches/flutter_3.24.4_dropdown_menu_enableFilter.diff`）
- Android SDK Platform 36、Build-Tools 36.0.0、NDK 28.2.13676358、JDK 21、Gradle 8.11.1
- Rust 工具链与 Android 目标：`aarch64-linux-android`、`armv7-linux-androideabi`、`x86_64-linux-android`，以及 `cargo-ndk 3.1.2`
- macOS / Linux 主机及 `vcpkg`（Android overlay triplet 在 `res/vcpkg-triplets/`）

```bash
# 1. Flutter 依赖
cd flutter && flutter pub get

# 2. vcpkg 依赖（每个 ABI 一次）
export ANDROID_NDK_HOME=$HOME/Library/Android/sdk/ndk/28.2.13676358
export VCPKG_ROOT=/path/to/vcpkg
../flutter/build_android_deps.sh arm64-v8a   # 另有 armeabi-v7a / x86_64

# 3. 编译 Rust 核心并放入 jniLibs
NDK=$ANDROID_NDK_HOME
TC=$NDK/toolchains/llvm/prebuilt/darwin-x86_64
export CLANG_PATH=$TC/bin/clang
export BINDGEN_EXTRA_CLANG_ARGS="--sysroot=$TC/sysroot -I$TC/sysroot/usr/include -I$TC/sysroot/usr/include/aarch64-linux-android -target aarch64-linux-android24"
cargo ndk --platform 24 --target aarch64-linux-android build --locked --release --features flutter,hwcodec
mkdir -p flutter/android/app/src/main/jniLibs/arm64-v8a
cp target/aarch64-linux-android/release/liblibrustdesk.so flutter/android/app/src/main/jniLibs/arm64-v8a/librustdesk.so
cp $TC/sysroot/usr/lib/aarch64-linux-android/libc++_shared.so flutter/android/app/src/main/jniLibs/arm64-v8a/
# armeabi-v7a：--target armv7-linux-androideabi --features flutter,hwcodec
# x86_64：--target x86_64-linux-android --features flutter

# 4. Gradle wrapper 与签名
# 将 Flutter 缓存中的 gradlew / gradle/ 复制到 flutter/android（wrapper 指向 gradle-8.11.1-bin.zip）
# 在 flutter/android/key.properties 写入自己的 keystore（storeFile / storePassword / keyAlias / keyPassword）

# 5. 打包
cd flutter
flutter build apk --release --target-platform android-arm64 --split-per-abi
# 或通用包：flutter build apk --release --target-platform android-arm64,android-arm,android-x64
```

产物位于 `flutter/build/app/outputs/flutter-apk/`（分 ABI 包为 `app-arm64-v8a-release.apk` 等，通用包为 `app-release.apk`）。

## 目录结构

```
flutter/lib/                          Flutter 界面与业务（mobile/pages：连接 / 本机被控 / 设置）
flutter/android/                      Android 工程（Gradle、Manifest、资源、jniLibs）
flutter/android/app/src/main/kotlin/com/carriez/flutter_hbb/
                                      MainActivity、MainService（被控前台服务）、InputService（无障碍注入）、
                                      BootReceiver、FloatingWindowService、ffi.kt 等原生代码
src/                                  Rust 核心与移动端 FFI
libs/                                 采集 / 编解码 / 输入等 Rust 子库（hwcodec、scrap 等）
res/vcpkg/                            编解码与音频依赖的 vcpkg 端口定义
```

- `flutter/android/app/src/main/jniLibs/<abi>/` 下的 `librustdesk.so` 与 `libc++_shared.so` 为构建产物，不入库；按上面第 3 步生成后放入即可（也可从 Release 安装包的 `lib/<abi>/` 里取出复用）。
- `flutter/android/key.properties` 与本机 keystore 不入库，请使用自己的签名密钥；Release 安装包由作者自有密钥签发。

## 说明

- 版本号固定为 `1.0`：`versionName "1.0"`，`versionCode` 取自 `pubspec.yaml` 的 `1.0.0+10000000`（通用包 `10000000`，分 ABI 包由 Flutter 追加偏移：armv7 `10001000`、arm64 `10002000`、x86_64 `10004000`）。同一台设备切换通用包与分 ABI 包时注意 versionCode 差异。
- 被控服务依赖 MediaProjection 录屏授权，系统不会为后台应用自动续期，应用进程被系统回收或设备重启后需重新手动开启；这是「被控默认关闭、按需授权」的设计约束。
- 屏幕采集与输入控制均需用户显式授权，首次开启被控时请按页面提示逐项完成。

## 致谢

本客户端基于原版 [RustDesk](https://github.com/rustdesk/rustdesk) 的 Flutter 客户端与 Rust 核心进行重新编译与二次开发，界面风格与配色参考 KgdDesk 鸿蒙版 / KaihongOS 客户端；被控端屏幕采集、无障碍输入注入与前台服务在 RustDesk Android 端基础上调整而来。感谢 RustDesk 开源社区。

## 许可证

尚未选择许可证。

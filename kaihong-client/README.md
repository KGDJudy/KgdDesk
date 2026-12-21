# KaihongOS 客户端 / 被控端 · KgdDesk KaihongOS Client

KgdDesk KaihongOS 客户端 / 被控端二合一，运行于 KaihongOS 6.0 及以上（x86_64 桌面版）。既能作为控制端连接 RustDesk 兼容的远程主机，也能让本机被其他 KgdDesk / RustDesk 客户端远程控制。界面为 ArkTS/ArkUI，桥接层为 C++ NAPI，屏幕采集、编解码、协议与输入注入核心为 Rust。

## 版本

- 当前版本：`1.0`（versionCode `10000000`，从 1.0 重新起算；高于此前 2.0.x 预览包，可直接覆盖安装）
- 包名：`com.kgd.kgddesk`，入口 `EntryAbility`
- 系统要求：KaihongOS 6.0 及以上（minAPIVersion 20），x86_64
- 安装包：`KgdDesk-1.0-kaihong-x64.hap`，见 [Releases](https://github.com/KGDJudy/KgdDesk/releases)

## 界面预览

KgdDesk 远控 KaihongOS 被控端实拍，实时状态浮层显示速率、帧率、延迟、目标码率与编码：

<img src="../docs/screenshots/kaihong-remote-control.jpg" width="880" alt="KaihongOS 客户端 / 被控端 · 远控实拍">

设置 → 远控体验 —— 分辨率、帧率、解码方式、超分辨率、体感助手、翻转 A/B、X/Y、显示本地鼠标指针、播放远端声音与音频采样率：

<img src="../docs/screenshots/kaihong-settings-remote.png" width="700" alt="KaihongOS 客户端 · 设置与远控体验">

本机被控 —— 被控服务运行状态、本机 ID、临时密码与固定密码、设置固定密码 / 刷新临时密码 / 重新启动被控服务（ID 与密码已打码）：

<img src="../docs/screenshots/kaihong-host.png" width="700" alt="KaihongOS 被控端 · 本机被控">

连接页 —— 连接远端输入框与连接选项、已保存连接（分组 / 排序 / 搜索 / 备份）、局域网设备：

<img src="../docs/screenshots/kaihong-connect.png" width="700" alt="KaihongOS 客户端 · 连接页">

## 功能特性

### 控制端

- **远程连接**：连接 RustDesk 兼容的远程 ID，支持自建 ID 服务器、中继服务器、API 服务器与 Server Key，直连优先、失败自动走中继
- **已保存连接**：分组、排序、搜索、备份，局域网设备发现
- **远控体验**：分辨率（自动等）、帧率上限（30 FPS 等）、解码方式（自动）、超分辨率、体感助手、翻转 A/B、X/Y、显示本地鼠标指针、播放远端声音与音频采样率
- **操作**：鼠标与键盘控制、远端画面实时渲染
- **界面**：沿用 KgdDesk 鸿蒙版的设置与连接风格，底部「连接 / 设置 / 本机被控」三页切换
- **诊断**：关于与反馈页一键导出 `KgdDesk-diagnostic-Kaihong-<时间戳>.txt` 脱敏日志

### 被控端

- **被控服务**：应用启动后自动拉起被控引擎，「本机被控」页显示运行状态、本机 ID、临时密码与固定密码；支持设置固定密码、刷新临时密码、重新启动被控服务
- **屏幕采集**：基于 AVScreenCapture 原始 RGBA 流，关闭系统内容选择 Picker，并通过系统签名与 ACL 申请屏幕采集隐私授权豁免，连接后直接出画面
- **键鼠注入**：接收控制端鼠标与键盘事件，可被 Windows / macOS / 鸿蒙版等 RustDesk 兼容客户端控制
- **权限与诊断**：屏幕采集、输入注入等权限状态写入诊断日志；连接生命周期（新连接、认证、登录失败原因、会话结束）一并记录，便于排查

## 安装（hdc）

```bash
hdc list targets
hdc install -r "KgdDesk-1.0-kaihong-x64.hap"
hdc shell aa start -b com.kgd.kgddesk -a EntryAbility
```

- 目标设备：KaihongOS 6.0 及以上 x86_64 桌面版，需开启开发者模式并允许安装开发者签名应用
- 首次启动按提示允许屏幕采集与输入注入相关权限；随后在「本机被控」页即可看到本机 ID、临时密码或设置固定密码
- 控制端在「连接」页输入对方 ID 与密码即可发起远控
- 若设备上装过 2.0.x 预览包，本版 versionCode 更高，可直接 `hdc install -r` 覆盖安装，保留已保存连接与设置

## 源码与构建

本目录即 KaihongOS 客户端 / 被控端的完整原生工程源码（ArkTS/ArkUI + C++ NAPI + Rust 桥接，DevEco Studio / hvigor 工程）：

```
AppScope/                 应用级配置与资源（包名、版本号、图标）
entry/src/main/ets/       ArkTS 界面与业务（连接页、本机被控 HostPage、设置页、远控页等）
entry/src/main/cpp/       C++ NAPI 桥接、AVScreenCapture 屏幕采集、输入注入与第三方编解码库
entry/src/main/rust/      Rust 侧桥接与 vendor 依赖
entry/libs/x86_64/        预编译 Rust 核心 librustdesk.so、libc++_shared.so 与 librustdesk_core.a
entry/libs/arm64-v8a/     预编译 librustdesk_core.a
docs/ tools/ design/      构建与发布说明、打包/校验脚本、界面设计稿
```

- `build-profile.json5` 不入库（含本机签名配置）；首次构建时把 `build-profile.json5.kaihong` 复制为 `build-profile.json5`，在 DevEco Studio 中配置本机签名即可。
- 仅修改 `.ets` / C++ 时无需重编 Rust 核心；如修改了仓库根目录的 RustDesk 核心（`src/`、`libs/`、`libs/scrap`、`libs/hwcodec`），需重新交叉编译 KaihongOS x86_64 目标并替换 `entry/libs/x86_64/librustdesk.so`。
- 构建产物 HAP 不入库，见 [Releases](https://github.com/KGDJudy/KgdDesk/releases)。

## 诊断日志

设置与反馈 → 导出日志，生成 `KgdDesk-diagnostic-Kaihong-<时间戳>.txt`；被控端为其他平台时附加 `-WIN` / `-MAC` 等标识，本机导出不再重复 `Kaihong`。日志包含权限状态、采集状态（`[host-screen] av ...`）、键鼠注入状态、连接生命周期（`server_conn_new` / `server_authed` / `login_error` / `server_session_close`）以及脱敏后的引擎日志尾部。

## 说明

- 被控端屏幕采集与键鼠注入依赖系统级权限：安装包使用 OpenHarmony 调试证书与 `system_core` profile 签名，并通过 ACL 申请 `CAPTURE_SCREEN`、`EXEMPT_CAPTURE_SCREEN_AUTHORIZE`、`INJECT_INPUT_EVENT`、`CONTROL_DEVICE`、`SIMULATE_USER_INPUT` 等权限，仅面向 KaihongOS 6.0 及以上 x86_64 桌面版
- 如设备策略不允许安装 `system_core` 签名包，可联系作者改用降权签名（被控端采集 / 注入能力会相应受限，控制端不受影响）

## 致谢

本客户端沿用 KgdDesk 鸿蒙版（主要基于「芝麻远控」[oliverhy/StarRustDesk](https://github.com/oliverhy/StarRustDesk) 与原版 [RustDesk](https://github.com/rustdesk/rustdesk)）的界面风格与工程结构；被控端屏幕采集、键鼠注入与远程协议基于原版 RustDesk 核心二次开发。感谢「芝麻远控」作者 **oliverhy** 的大力支持与协助。

## 许可证

尚未选择许可证。

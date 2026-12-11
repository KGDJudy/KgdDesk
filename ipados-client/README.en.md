<div align="center">

# KgdDesk for iPadOS

**KgdDesk iPadOS viewer client** · Flutter UI + Rust core · RustDesk-compatible protocol

![Version](https://img.shields.io/badge/version-1.0-blue)
![iPadOS](https://img.shields.io/badge/iPadOS-16.0%2B-black)
![Arch](https://img.shields.io/badge/arch-arm64-lightgrey)
![Install](https://img.shields.io/badge/install-TrollStore-green)
![License](https://img.shields.io/badge/license-AGPL--3.0-orange)

[简体中文](README.md) | English

</div>

`KgdDesk iPadOS` is the iPad client of the KgdDesk remote desktop suite. It is **viewer-only**: use an iPad to connect to any RustDesk-compatible ID, or to a host on the same LAN. The UI reuses KgdDesk's Flutter settings and remote pages; protocol, decoding and input encoding live in the Rust layer, shared with the macOS client.

The source baseline is KgdDesk 2.0.4 (`macos-client/`). The iPadOS port only adds the platform adaptations it truly needs — no fork of the UI or business logic.

**Contents:** [Current Release](#current-release) · [Features](#features) · [Installation](#installation) · [Logs and Diagnostics](#logs-and-diagnostics) · [Differences from macOS](#differences-from-macos) · [Build from Source](#build-from-source) · [Changes vs. Upstream](#changes-vs-upstream) · [Known Limitations](#known-limitations) · [Feedback](#feedback) · [Credits](#credits)

## Current Release

**1.0** (build 11)

The iPadOS build counts from **1.0** on its own and does not follow macOS 2.x: the two clients have quite different capability sets, so a shared sequence would only make the number meaningless. To bump it, change `kIpadOsVersion` in `flutter/lib/mobile/pages/settings_page.dart` and pass the matching `--build-name`.

- **Baseline** — same source tree as `macos-client/` 2.0.4, so every 2.0.4 fix (audio loopback, frame pacing and IDR policy, texture reuse, log tools) ships here too. The capture-related ones have no effect on iPad, see [Differences from macOS](#differences-from-macos).
- **Package** — `arm64` only, `MinimumOSVersion 16.0`, `UIDeviceFamily [iPhone, iPad]`, unsigned, self-signed by TrollStore.
- **Identity** — Bundle ID `com.kgd.kgddesk`, display name `KgdDesk`, and the same icon set as the macOS build (shield + monitor + gamepad).
- **About page** — version shows 1.0, and the link on the right points at `https://github.com/KGDJudy/KgdDesk`.
- **Logs** — Export Logs / log switch / clear history sit right below the privacy statement, with redaction on export; an export raises the system "Save to Files" sheet so you pick the destination (on-device, iCloud Drive, external drive), and cancelling leaves the file in the sandbox `Documents/exports`.

> Screenshots will be added after on-device verification.

## Features

- **Connection** — RustDesk-compatible remote IDs, relay and API servers, custom server and Server Key; direct connection first, automatic relay fallback.
- **Video** — H.265 preferred, falling back to H.264 / VP9 / AV1 / VP8 per peer capability; GPU texture rendering with automatic software fallback; smooth (bilinear) and sharp (nearest) scaling filters.
- **Frame rate** — per-session `⋮ → Frame rate`: auto / 30 / 60 / 90 / 120 FPS or a custom 5–240; real output is still bounded by iPad decoding capacity rather than queued into latency.
- **Bitrate** — per-session `⋮ → Bitrate`: auto, or 5–200 Mbps custom, converted to RustDesk's bitrate ratio for the peer's actual resolution; the dialog shows the protocol ceiling for that resolution.
- **Game mode** — `⋮ → Game mode`: on-screen gamepad (two sticks, d-pad, ABXY, bumpers, triggers, Steam Big Picture button), draggable/resizable key layout and physical gamepad passthrough, see [Game mode](#game-mode).
- **Virtual display** — `⋮ → Use virtual display as remote screen (on / off)` plugs a virtual monitor on a Windows peer with an IDD driver and switches to it in one tap. **No extra screen is created on connect** — only when you turn it on.
- **Audio** — remote audio output; microphone uplink for voice chat (permission required).
- **Input** — Bluetooth / Magic Keyboard in either 1:1 physical or character-map mode; touch mapped to the mouse, two-finger scrolling; pointer speed, button swap and wheel inversion.
- **Files and clipboard** — text clipboard sync and two-way file transfer; received files can be saved to the Files app.
- **Diagnostics** — one-click redacted log export, a log switch and clear-history on the About page; an export lets you pick the destination, and cancelling keeps it under `exports` in the Files app.
- **Deep link** — `KgdDesk://<peer-id>` connects directly; openable from Safari, Shortcuts or any other app.

## Game mode

All four pieces live in the session's `⋮` menu and are independent toggles:

- **On-screen gamepad** — two sticks, d-pad, ABXY, LB/RB/LT/RT, back/start and a `STEAM` button drawn over the remote canvas. Buttons and sticks use the ids from `src/gamepad_ids.rs`; `src/client/pad_state.rs` folds them into a **full state snapshot** that is sent as `gamepad_event` and replayed by the peer as a local virtual pad.
- **Wire-compatible with the HarmonyOS client** — `GamepadEvent` carries state, not deltas: a `pad` slot (**physical 0 / on-screen 1**), `buttons` as an XInput bitmask (A=4096, B=8192, X=16384, Y=32768, LB=256, RB=512, BACK=32, START=16, GUIDE=1024, L3=64, R3=128, d-pad 1/2/4/8), four sticks in `-32768..32767` and triggers in `0..255`. Same field numbers with different types make protobuf drop the field silently, which is exactly why the pad used to do nothing at all; the definition now matches `KgdDesk-Kaihong` byte for byte, so any peer that works with the HarmonyOS client works here too.
- **Key layout editor** — `⋮ → Game mode → Edit gamepad layout`: drag any key, pinch to resize, layout is stored in local options and restored next session, with a reset to default. The pad claims touch input, so tapping it never clicks the remote desktop underneath.
- **Steam Big Picture** — the `STEAM` button (or `Game mode → Open Steam Big Picture`) makes a Windows peer run `steam://open/bigpicture` through Win+R; nothing needs to be installed on the peer.
- **Physical gamepad passthrough** — iPadOS captures Xbox / DualShock / DualSense / MFi controllers with the system `GameController` framework and forwards buttons and axes with the same id table to slot 0, where `pad_state` folds them into a snapshot, 1:1, no remapping. Pair the controller in system Bluetooth settings first; connected device names show up in Game mode.
- **Virtual display switch** — `Game mode → Use virtual display as remote screen (on / off)` is the same toggle as in the `⋮` menu; nothing is plugged in on connect, you open it explicitly here or in `⋮`.

Whether passthrough reaches the game depends on the **peer** running a KgdDesk build that includes the gamepad backend — **stock RustDesk has none and silently ignores `gamepad_event`**. On Windows it additionally needs the ViGEmBus driver plus `ViGEmClient.dll`; Linux uses `uinput`, macOS needs a HID device signed with `com.apple.developer.hid.virtual.device`. Without it nothing reaches the game, neither from the on-screen pad nor from a physical controller; the iPad log still shows `gamepad state #N pad=1 buttons=0x1000 ...`, which tells you the events did leave the device.

## Installation

Requires iPadOS **16.0** or later and a device with **TrollStore** installed (CoreTrust-based permanent signing; availability depends on the TrollStore compatibility table). **No jailbreak is needed**, but TrollStore itself must be installable on the device.

**Step 1 · Download** — grab `KgdDesk-<version>-ipados16-trollstore.ipa` from Releases.

> The 1.0 IPA is not published to Releases yet (pending on-device verification). Build it yourself via [Build from Source](#build-from-source); the download entry here goes live once it is published.

**Step 2 · Install** — any of the following:

1. **Filza** — copy the IPA onto the iPad, tap it in Filza → "Open with TrollStore" → Install.
2. **Files app / AirDrop** — AirDrop the IPA to the iPad, save to Files, then tap `+` in TrollStore and pick the IPA.
3. **URL install** — host the IPA at a direct link and paste that link into TrollStore's install field.

TrollStore handles signing and installation; no Apple ID is involved and the app does not expire.

**Step 3 · First launch permissions**

| Permission | Purpose | If denied |
| --- | --- | --- |
| Local Network | Discover and connect to hosts on the LAN | Relay only, no direct LAN connections |
| Microphone | Voice uplink | You can hear but not speak |
| Photos (add only) | Save remote screenshots / received files | Use the Files app instead |

**Note** — reinstalling over an existing copy should go through TrollStore's uninstall first; leftover `com.kgd.kgddesk` data can conflict.

## Logs and Diagnostics

`Settings → About` carries three entries below the privacy statement, mirroring macOS:

- **Export Logs** — merges the main log with the `server/` and `cm/` sub-logs into a single txt and replaces the **local ID, server addresses and `password` / `pwd` / `token` / `secret` values with `***`**, ready to hand to a developer. The system "Save to Files" sheet then opens so you choose where it goes.
- **Log switch** — turning it off sets the Rust log level to `Off`, so not a single line is written; the state is remembered in the local config and applied on the next launch. Turn it back on before troubleshooting.
- **Clear history** — deletes every log except the one currently being written, plus the old files in `exports/`, and reports how much space was freed.

There is no writable system log directory inside the iOS sandbox, so logs live here:

```text
Documents/logs/     logs and rotations (daily + 16 MB per file, 90 files kept)
Documents/exports/  exported KgdDesk-logs-ios-<timestamp>.txt
```

`Info.plist` enables `UIFileSharingEnabled` and `LSSupportsOpeningDocumentsInPlace`, so both folders show up under **Files → On My iPad → KgdDesk**. Exporting raises the system "Save to Files" sheet (`UIDocumentPickerViewController` in export mode) so you pick the folder yourself; if you cancel, the file stays in `Documents/exports` and can still be shared with a long press from the Files app.

Frame rate, bitrate and gamepad events are all traced: `flutter: set custom fps -> N`, `flutter: set custom image quality -> percent N` and `gamepad state #N pad=1 buttons=0x1000 lx=... connected=true`. When something "does not apply", check these three first: if they show up, the command left the iPad and the peer is the problem; if not, the UI never sent it.

The `video perf:` line in the log carries `recv/show/drop/decode/convert/copy/frame/queue` plus `cap=` (decode throughput ceiling). If `show` stays below `recv` and `drop` keeps climbing, the bottleneck is local decoding rather than the network — this line tells you whether the decoder can keep up. `show` is now counted on the software-render path too (previously only the texture path incremented it, so it read 0 on mobile forever), which makes the two cases distinguishable: `recv>0 show=0` means decoded but never handed to the UI, while `recv=0 show=0` means the peer is not sending.

The decode backend is logged once per session — search for `decoder ready`:

| Log | Meaning |
| --- | --- |
| `decoder ready: hevc codec=H265 device=AV_HWDEVICE_TYPE_VIDEOTOOLBOX (硬件解码)` | VideoToolbox is doing the work on the media engine; the CPU is essentially idle |
| `decoder ready: hevc codec=H265 device=AV_HWDEVICE_TYPE_NONE (软件解码)` | Fell back to libavcodec; the preceding `hardware decoder ... unavailable` line carries the reason |
| `hwram frame: pixfmt AV_PIX_FMT_NV12 ...` | Format after a hardware frame is transferred to memory (software decoding yields `AV_PIX_FMT_YUV420P`) |

> The `H265` badge in the UI is the **encoding the peer chose**, not how this device decodes. Only the lines above tell you the decode backend.

When the picture freezes, look for these four lines:

| Log | Meaning |
| --- | --- |
| `video queue backlog (...), drop oldest, wait for key frame` | The queue hit the soft limit and the oldest frame was dropped. A dropped frame means lost reference frames — only a key frame can recover |
| `request key frame for display #N, waited X.Xs` | Asking the peer for a key frame; `waited` is how long we have been waiting. **Repeating lines mean the peer never produced one** — the request was lost, or its encoder is being rebuilt |
| `key frame received, drop N stale frames queued before it` | A key frame arrived; frames queued before it are discarded, otherwise the decoder reports `Could not find ref with POC` |
| `no key frame for X.Xs, stop discarding and let the decoder resync` | Waited the full 6 s without a key frame, so stop discarding and let the decoder resync itself |

## Differences from macOS

Same source tree, but iPadOS imposes hard platform limits. The items below are **not** implemented, not planned, and not bugs:

| Capability | macOS | iPadOS | Reason |
| --- | --- | --- | --- |
| Host / being controlled | Supported | **Not supported** | The iOS sandbox forbids full-screen capture and system-level input injection; upstream RustDesk has the same limitation |
| Gamepad passthrough | Supported (gilrs) | **Supported (GameController)** | Capture uses the iOS framework, event ids and wire format unchanged; whether it reaches a game depends on the peer's virtual-pad backend (see [Game mode](#game-mode)) |
| Hardware decoding | VideoToolbox | **VideoToolbox (on by default)** | Upstream builds the iOS ffmpeg port with `--disable-videotoolbox`; this fork flips `res/vcpkg/ffmpeg/portfile.cmake` to enable the `h264`/`hevc_videotoolbox` hwaccels, and `libs/scrap` reports VideoToolbox to hwcodec on iOS. If the context cannot be created it falls back to software decoding |
| System audio loopback | ScreenCaptureKit | **Not supported** | A host-side feature; the viewer does not need it |
| Save destination for log export | System file dialog | **Supported** (system "Save to Files" sheet) | Built with `UIDocumentPickerViewController` export mode; on-device / iCloud / external drive, and cancelling keeps the file in `Documents/exports` |
| Version number | 2.0.4 | **1.0 (independent)** | Different feature sets; no shared sequence |
| Virtual display | No client-side switch | **Supported** (`⋮` / Game mode toggle) | The virtual monitor comes from the peer's IDD driver, so it only applies to Windows peers; the iPad side plugs it in and switches to it, and **nothing is created on connect** |
| Distribution | Self-signed + DMG | Unsigned IPA + TrollStore | iPadOS does not sideload unsigned apps; TrollStore supplies the CoreTrust signature |

**Practical advice** — both H.264 and H.265 are decoded by VideoToolbox (the media engine) on iPad, so 1080p120 and 1440p90 are within reach and far cooler than software decoding. If the log shows `decoder ready: ... (软件解码)`, VT could not be created on that device — the fallback keeps the picture working but burns CPU.

## Build from Source

Dependencies: Xcode 15.x with the iOS SDK, Flutter 3.24.x, a Rust toolchain, vcpkg, libsodium and CocoaPods.

```bash
git clone https://github.com/KGDJudy/KgdDesk.git
cd KgdDesk/ipados-client
git submodule update --init --recursive
```

**Step 1 · Rust dependencies (libc patch)**

Upstream libc does not export the Darwin constants iOS needs, so a direct build fails. The script copies `libc 0.2.191` from the cargo cache into `vendor/libc/` and widens four `target_os = "macos"` cfgs to `any(macos, ios)` (idempotent, safe to re-run):

```bash
./tools/prepare_ios_deps.sh
```

**Step 2 · iOS dependencies (vcpkg cross-build)**

```bash
# Important: the vcpkg ffmpeg port refuses paths containing spaces.
export VCPKG_ROOT="$PWD/vcpkg"          # clone vcpkg here and run ./bootstrap-vcpkg.sh

"$VCPKG_ROOT/vcpkg" install --triplet arm64-ios \
  --x-install-root="$VCPKG_ROOT/installed"
```

**Step 3 · Rust static library**

```bash
rustup target add aarch64-apple-ios

# IPHONEOS_DEPLOYMENT_TARGET must be set explicitly: prebuilt objects such as
# aom and zstd are compiled for iOS 17.2 while the linker defaults to 10.0,
# which then fails with undefined ___chkstk_darwin.
export IPHONEOS_DEPLOYMENT_TARGET=16.0

cargo build --features flutter,hwcodec \
  --release --target aarch64-apple-ios --lib
```

Do **not** add `--locked` here: after the libc patch, `Cargo.lock` has to be re-resolved (`libc` becomes a path dependency) and cargo rewrites it on first build.

The output lands at `target/aarch64-apple-ios/release/liblibrustdesk.a` (about 210 MB); the Xcode project already links that relative path.

> **After changing the vcpkg ffmpeg port you must rebuild hwcodec as well.** rustc *bundles* the objects behind `-lstatic=avcodec/avutil/avformat` into `librustdesk.a`, and that copy lives inside hwcodec's rlib. `cargo clean -p` does nothing for a git dependency (it prints `Removed 0 files`), so the new ffmpeg can be installed while the archive still carries the old `hwcontext.o` — no VideoToolbox reference, and hardware decoding silently falls back to software. Delete `target/<triple>/release/build/hwcodec*` and `target/<triple>/release/deps/*hwcodec*`, then rebuild; verify with `ar t librustdesk.a | grep videotoolbox`, which should list `videotoolbox.o` and `hwcontext_videotoolbox.o`.
>
> Xcode also needs `-framework VideoToolbox` (plus CoreVideo / CoreMedia / CoreFoundation) or `VTDecompressionSessionCreate` from those objects cannot resolve; the `Runner.xcodeproj` in this repo already has it.

**Step 4 · CocoaPods**

```bash
cd flutter
flutter pub get
cd ios && pod install
```

`cdn.cocoapods.org` is frequently blocked in mainland China. `Podfile` honours an optional mirror:

```bash
export KGD_SPECS_REPO=~/kgd-deps/cocoapods-specs.git   # any local bare Specs repo
pod install
```

Leave the variable unset to use the default CDN — other machines and CI can build unchanged.

**Step 5 · Package the IPA (signing is mandatory)**

```bash
./tools/build_ipa.sh                        # VERSION=1.0 BUILD=1 by default
VERSION=1.1 BUILD=3 ./tools/build_ipa.sh    # next release
```

The script does three things: `flutter build ipa --release --no-codesign`, then an ad-hoc signature per framework, then the `Payload/` zip.

**Do not skip the signing step, and do not just zip the archive.** The `.app` produced by `--no-codesign` has no code signature on the main binary or on any of the 19 plugin frameworks. iOS 15+ makes dyld validate embedded frameworks against amfid before mapping them, and an unsigned one is killed with SIGKILL — the symptom is "installs fine, quits the moment you tap the icon". TrollStore's ldid only covers the main binary; it does not reliably sign nested frameworks.

Equivalent manual steps:

```bash
APP=flutter/build/ios/archive/Runner.xcarchive/Products/Applications/Runner.app
mkdir -p /tmp/ipa/Payload && cp -R "$APP" /tmp/ipa/Payload/KgdDesk.app
cd /tmp/ipa/Payload
for fw in KgdDesk.app/Frameworks/*.framework; do codesign -f -s - "$fw"; done
codesign -f -s - KgdDesk.app
codesign --verify --deep --strict KgdDesk.app      # must be all green
cd .. && zip -qryX KgdDesk-<version>-ipados16-trollstore.ipa Payload
```

Keep the `-X` on `zip`: `codesign` also drops `com.apple.provenance` extended attributes, which needlessly inflate the package.

`--build-name` / `--build-number` set `CFBundleShortVersionString` and `CFBundleVersion`; without them you get the 2.0.4+19 from `pubspec.yaml`, which belongs to the macOS build. Flutter normalises `1.0` to `1.0.0`, so the script writes the literal value back with `PlistBuddy`.

`MinimumOSVersion` in `Info.plist` comes from `IPHONEOS_DEPLOYMENT_TARGET = 16.0`. Do not edit it by hand — change the build setting and repackage.

## Changes vs. Upstream

The delta against `macos-client/` is limited to the files below; everything else is byte-identical. When `macos-client/` moves, mirror these.

| File | Change | Why |
| --- | --- | --- |
| `Cargo.toml` | `tools/prepare_ios_deps.sh` appends `[patch.crates-io] libc = { path = "vendor/libc" }` | Upstream libc exports `sockaddr_ctl` / `CTLIOCGINFO` / `SYSPROTO_*` / `RTM_IFINFO2` only for `target_os = "macos"`, while `nix` and `sysinfo` (pulled in by webrtc) reference them on iOS too |
| `patches/0001-ios-libc-constants.patch` | The `Cargo.toml` hunk above plus four cfg widenings in libc `src/unix/bsd/apple/mod.rs` | Same as above; macOS behaviour is unchanged |
| `tools/prepare_ios_deps.sh` | Copies `libc-0.2.191` from the cargo cache into `vendor/libc/` and applies the patch (idempotent) | Keeps 5.7 MB of vendored dependency out of the repository |
| `src/client.rs` | Same gate, but the mobile stub now carries the current session, the passthrough flag and `push_button` / `push_axis` / `push_reset` | `gilrs` has no iOS backend, so events come from the system framework or Flutter instead |
| `src/client/io_loop.rs` | Skips the post-first-frame `virtual-display` replay on iOS | Upstream re-plugs every previously enabled virtual display on reconnect; the iPad side should only create it on demand |
| `src/client/io_loop.rs` | A dropped frame no longer means "ask for a key frame once, cooldown 2 s": while still discarding, the request is **retried every second**, and stale frames queued ahead of the key frame are drained | If that single request landed while the peer was rebuilding its encoder it was lost, and the client kept skipping every P frame forever — the picture froze for 66 s in the field log. The cooldown only stops rebuild storms, it cannot survive a lost request |
| `src/client.rs` | The video thread gives "waiting for a key frame" a 6 s deadline: then it stops discarding and asks again so the decoder resyncs | A hardware encoder may never emit an IDR on its own; waiting forever means a permanently frozen picture |
| `src/flutter.rs` | The software-render buffer (Dart fetches it) is force-overwritten after 2 s if nobody took it, and the software path now counts `show` frames | With a single-frame buffer, one Dart stall or a lost event makes every later frame get skipped — the picture freezes |
| `res/vcpkg/ffmpeg/portfile.cmake` | The iOS branch drops `--disable-hwaccels` / `--disable-videotoolbox` in favour of `--enable-videotoolbox` plus `--enable-hwaccel=h264_videotoolbox,hevc_videotoolbox`, raises `-mios-version-min` to 16.0 and removes the now-useless `-fembed-bitcode` | Upstream switches VideoToolbox off for iOS, which forced software decoding; encoders stay disabled because an iPad is only a viewer |
| `libs/scrap/src/common/hwcodec.rs` | The iOS arm of `HwCodecConfig::get()` no longer returns an empty config: it reports `h264` / `hevc` with `AV_HWDEVICE_TYPE_VIDEOTOOLBOX`, and `HwRamDecoder::new` gained a software fallback plus a `decoder ready` log line | An empty config makes `try_get` return `CodecInfo::soft()` forever; without the fallback an unavailable VT context leaves the display black |
| `libs/scrap/src/common/codec.rs` | `enable_hwcodec_option()` is now constantly `true` on iOS instead of constantly `false` | That flag is the master switch for hardware decoding — with it off even a configured VideoToolbox entry is skipped |
| `src/ffi_gamepad_ios.rs` | New: C ABI for Swift (`kgd_gamepad_button` / `_axis` / `_reset` / `_active`) | Swift-injected events must enter Rust directly; kept in its own file so `flutter_rust_bridge` does not treat it as a Flutter API |
| `src/flutter_ffi.rs` | Added `session_gamepad_button` / `session_gamepad_axis` / `session_gamepad_reset` | The on-screen pad sends through these three |
| `src/lib.rs` | `mod log_export` relaxed from "not android/ios" to "not android" | So iPadOS can export redacted logs |
| `src/flutter_ffi.rs` | The four log FFIs (export / switch / query / clear) relaxed the same way; `main_get_data_dir_ios` now calls `init_log` and re-applies the stored switch | File logging needs `APP_DIR` resolved first, and iOS had no file logger at all |
| `src/log_export.rs` | `sw_vers` and `system_profiler` are only probed on macOS; other targets get placeholders | Neither binary exists on iOS |
| `libs/hbb_common/src/config.rs` | `Config::log_path()` gains an iOS branch → `Documents/logs`, with `create_dir_all` | The default branch resolved to the container root — unpredictable and invisible to the Files app |
| `flutter/lib/mobile/pages/settings_page.dart` | Version shows 1.0 (`kIpadOsVersion`), link points at the project, three log entries added below the privacy statement; log export hands the file to a native save panel | Independent versioning plus macOS-parity log tools |
| `flutter/ios/Podfile` | `platform :ios, '16.0'`; `IPHONEOS_DEPLOYMENT_TARGET = '16.0'`; optional `KGD_SPECS_REPO` mirror | iPadOS 16 floor plus a working mirror in mainland China |
| `flutter/ios/Runner.xcodeproj/project.pbxproj` | Three deployment targets 15.0 → 16.0; three Bundle IDs → `com.kgd.kgddesk` | Identity and OS floor |
| `flutter/ios/Runner/Info.plist` | Display name → `KgdDesk`; Local Network / Microphone / Photo usage strings plus `LSSupportsOpeningDocumentsInPlace`; removed `UIApplicationSceneManifest` | Runtime prompts, making Documents browsable in Files, and reverting to the classic lifecycle |
| `flutter/ios/Runner/AppDelegate.swift` | `GeneratedPluginRegistrant.register` moved into `didFinishLaunchingWithOptions`; `sceneWillConnect` removed | Flutter 3.24's engine is built for the non-scene lifecycle; the hand-written scene shim delivered two launch callbacks to every plugin |
| `flutter/ios/Runner/SceneDelegate.swift` | Made self-contained (builds its own window); no longer calls back into `AppDelegate` | Without a scene manifest in Info.plist it is never instantiated; kept for project completeness |
| `tools/build_ipa.sh` | Build, ad-hoc sign every framework, then zip | `--no-codesign` output is unsigned and quits on launch on iOS |
| `flutter/ios/Runner/Runner.entitlements` | `aps-environment` removed | A TrollStore self-signed build carrying it will not install |
| `flutter/lib/mobile/widgets/kgd_game_mode.dart` | New: game mode (with a virtual display switch), frame rate and bitrate panels, on-screen pad and layout editor; panel state lives outside the `show` builder | UI for the features above; state declared inside the builder is reset by every `setState`, which read as "taps do nothing" |
| `flutter/lib/mobile/pages/remote_page.dart` | `⋮` menu gains game mode / frame rate / bitrate / virtual display, the pad overlays the canvas, saved gamepad and quality settings are restored per session | Same |
| `flutter/ios/Runner/AppDelegate.swift` | New `KgdGamepadBridge`: `GCController` capture, id mapping and the `kgd/gamepad` channel; new `KgdFileBridge` with the `kgd/files` channel and a `UIDocumentPickerViewController` export sheet | Physical gamepad passthrough and a user-selectable log export destination |
| `flutter/ios/Runner/bridge_generated.h` | Added (copied from `flutter/macos/Runner/`) and both headers are deduped | `bindings.h` includes it; cbindgen emitted duplicate X11 typedefs that break the iOS PCH |
| `flutter/ios/Runner/Assets.xcassets/AppIcon.appiconset/` | 24 icons regenerated from the macOS `AppIcon.icns` (alpha flattened onto white) | Matches the macOS icon; iOS icons must not carry alpha |
| `flutter/ios/exportOptions.plist` | Bundle ID → `com.kgd.kgddesk` | Signing / export configuration |

`flutter/ios/Podfile.lock` is **not** tracked (its Specs repository path is machine-specific); the first `pod install` regenerates it. `Cargo.lock` stays identical to `macos-client/`; the libc patch rewrites it locally, so it is not tracked either.

## Project Layout

`libs/hbb_common` is a git submodule — initialise it after cloning:

```bash
git submodule update --init --recursive
```

```text
ipados-client/
├── src/               Protocol, codecs, input encoding, log export (iOS work: client.rs, log_export.rs)
├── libs/scrap/        Capture and codec wrappers (iPad uses the decode path only)
├── flutter/           Flutter UI (ios Runner, settings, remote page, toolbar)
├── patches/           iOS build patches (libc Darwin constant cfgs)
├── tools/             prepare_ios_deps.sh: materialises vendor/libc and applies the patch
├── res/               Icons, resources, packaging scripts
├── Cargo.toml         Rust core and feature flags (flutter / hwcodec)
└── README.upstream.md Original upstream RustDesk README
```

`target/`, `vcpkg/`, `dist/`, `flutter/build/`, `flutter/ios/Pods/` and the generated `vendor/` are local build artefacts and are not tracked.

## Known Limitations

- Viewer-only; it cannot act as a host. See [Differences from macOS](#differences-from-macos).
- Gamepad *capture* is implemented on iPad, but passthrough only lands in a game when the peer can replay a virtual pad (ViGEmBus on Windows, `uinput` on Linux, a virtually-signed HID device on macOS). Without it the on-screen pad is affected too.
- Bitrate is expressed as RustDesk's "base bitrate × ratio" rather than an absolute cap; the reachable ceiling depends on the protocol at that resolution (about 83 Mbps at 1080p, 200 Mbps at 4K) and the dialog reports it.
- "Use virtual display as remote screen" needs the peer's IDD driver and only works against Windows peers.
- Video prefers VideoToolbox decoding; if VT cannot be created it falls back to libavcodec software decoding, where high-bitrate H.265 runs hot and drops frames (search `decoder ready` to see which path is active).
- The IPA is unsigned and must be installed through TrollStore; it will not run on devices without it.
- Versioning starts at 1.0 and is independent of macOS — compare features by commit history, not by number.
- No on-device regression was performed at release time: verification covered package layout, `Info.plist`, icons, framework dependencies and symbols only. If the app crashes on device, check the TrollStore signing state and the usage descriptions first.

## Feedback

When opening an issue, please include:

- iPad model, iPadOS version and TrollStore version
- Host OS and version (macOS / Windows / HarmonyOS)
- Reproduction steps, plus screenshots for visual issues
- The log bundle from `Settings → About → Export logs` (already redacted)

## Credits

The iPadOS client is adapted from the `macos-client/` 2.0.4 source tree, which is mainly a recompilation and secondary development based on "[moonlight-macos-enhanced](https://github.com/skyhua0224/moonlight-macos-enhanced)" and the original [RustDesk](https://github.com/rustdesk/rustdesk): UI organisation, settings layout and streaming experience follow the former, while the protocol, capture/encode pipeline and core capabilities come from the latter. Thanks to both authors for their open-source work.

## License

Following upstream RustDesk, this project is licensed under **AGPL-3.0**. Redistributing modified versions as a network service requires releasing them under AGPL-3.0 as well.

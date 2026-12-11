<div align="center">

# KgdDesk for iPadOS

**KgdDesk iPadOS viewer client** · Flutter UI + Rust core · RustDesk-compatible protocol

![Version](https://img.shields.io/badge/version-2.0.4-blue)
![iPadOS](https://img.shields.io/badge/iPadOS-16.0%2B-black)
![Arch](https://img.shields.io/badge/arch-arm64-lightgrey)
![Install](https://img.shields.io/badge/install-TrollStore-green)
![License](https://img.shields.io/badge/license-AGPL--3.0-orange)

[简体中文](README.md) | English

</div>

`KgdDesk iPadOS` is the iPad client of the KgdDesk remote desktop suite. It is **viewer-only**: use an iPad to connect to any RustDesk-compatible ID, or to a host on the same LAN. The UI reuses KgdDesk's Flutter settings and remote pages; protocol, decoding and input encoding live in the Rust layer, shared with the macOS client.

The source baseline is KgdDesk 2.0.4 (`macos-client/`). The iPadOS port only adds the platform adaptations it truly needs — no fork of the UI or business logic.

**Contents:** [Current Release](#current-release) · [Features](#features) · [Installation](#installation) · [Differences from macOS](#differences-from-macos) · [Build from Source](#build-from-source) · [Changes vs. Upstream](#changes-vs-upstream) · [Known Limitations](#known-limitations) · [Feedback](#feedback) · [Credits](#credits)

## Current Release

**2.0.4** (build 19)

- **Baseline** — same source tree as `macos-client/` 2.0.4, so every 2.0.4 fix (audio loopback, frame pacing and IDR policy, texture reuse, log toggles) ships here too. The capture-related ones have no effect on iPad, see [Differences from macOS](#differences-from-macos).
- **Package** — `arm64` only, `MinimumOSVersion 16.0`, `UIDeviceFamily [iPhone, iPad]`, unsigned, self-signed by TrollStore.
- **Identity** — Bundle ID `com.kgd.kgddesk`, display name `KgdDesk`, full set of 24 KgdDesk iOS icon sizes.
- **Permissions** — Local Network, Microphone and Photo Library `UsageDescription` added; `aps-environment` entitlement removed, since a TrollStore self-signed build carrying it fails to install.

> Screenshots will be added after on-device verification.

## Features

- **Connection** — RustDesk-compatible remote IDs, relay and API servers, custom server and Server Key; direct connection first, automatic relay fallback.
- **Video** — H.265 preferred, falling back to H.264 / VP9 / AV1 / VP8 per peer capability; GPU texture rendering with automatic software fallback; smooth (bilinear) and sharp (nearest) scaling filters.
- **Frame rate** — optional frame cap; real output is bounded by iPad decoding capacity rather than queued into latency.
- **Audio** — remote audio output; microphone uplink for voice chat (permission required).
- **Input** — Bluetooth / Magic Keyboard in either 1:1 physical or character-map mode; touch mapped to the mouse, two-finger scrolling; pointer speed, button swap and wheel inversion.
- **Files and clipboard** — text clipboard sync and two-way file transfer; received files can be saved to the Files app.
- **Diagnostics** — one-click redacted log export; the log switch stops disk writes; historical logs can be cleared.

## Installation

Requires iPadOS **16.0** or later and a device with **TrollStore** installed (CoreTrust-based permanent signing; availability depends on the TrollStore compatibility table). **No jailbreak is needed**, but TrollStore itself must be installable on the device.

**Step 1 · Download** — grab `KgdDesk-<version>-ipados16-trollstore.ipa` from Releases.

> The 2.0.4 IPA is not published to Releases yet (pending on-device verification). Build it yourself via [Build from Source](#build-from-source); the download entry here goes live once it is published.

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

## Differences from macOS

Same source tree, but iPadOS imposes hard platform limits. The items below are **not** implemented, not planned, and not bugs:

| Capability | macOS | iPadOS | Reason |
| --- | --- | --- | --- |
| Host / being controlled | Supported | **Not supported** | The iOS sandbox forbids full-screen capture and system-level input injection; upstream RustDesk has the same limitation |
| Gamepad passthrough | Supported (gilrs) | **Stubbed** | `gilrs` has no iOS backend; the Rust layer stubs the calls so the UI stays functional but inert |
| Hardware decoding | VideoToolbox | **Software decode** | The vcpkg iOS ffmpeg port is built with `--disable-videotoolbox`; enabling it requires patching `res/vcpkg/ffmpeg/portfile.cmake` and rebuilding |
| System audio loopback | ScreenCaptureKit | **Not supported** | A host-side feature; the viewer does not need it |
| Virtual display | Not supported | Not supported | Absent on both |
| Distribution | Self-signed + DMG | Unsigned IPA + TrollStore | iPadOS does not sideload unsigned apps; TrollStore supplies the CoreTrust signature |

**Practical advice** — software-decoded H.264 is light on an iPad; high-bitrate H.265 4K is CPU-heavy and runs hot. Prefer H.264 on the host, or keep H.265 at 1440p or below.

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

cargo build --features flutter,hwcodec \
  --release --target aarch64-apple-ios --lib
```

Do **not** add `--locked` here: after the libc patch, `Cargo.lock` has to be re-resolved (`libc` becomes a path dependency) and cargo rewrites it on first build.

The output lands at `target/aarch64-apple-ios/release/liblibrustdesk.a` (about 210 MB); the Xcode project already links that relative path.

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

**Step 5 · Package the IPA**

```bash
cd .. && cd ..     # back to ipados-client/
flutter build ipa --release --no-codesign
```

The result is `flutter/build/ios/archive/Runner.xcarchive`. TrollStore only needs the standard `Payload/` layout, unsigned:

```bash
cd flutter/build/ios/archive/Runner.xcarchive/Products/Applications
mkdir -p /tmp/ipa/Payload && cp -R Runner.app /tmp/ipa/Payload/KgdDesk.app
cd /tmp/ipa && zip -qry KgdDesk-2.0.4-ipados16-trollstore.ipa Payload
```

`MinimumOSVersion` in `Info.plist` comes from `IPHONEOS_DEPLOYMENT_TARGET = 16.0`. Do not edit it by hand — change the build setting and repackage.

## Changes vs. Upstream

The delta against `macos-client/` is limited to the files below; everything else is byte-identical. When `macos-client/` moves, mirror these.

| File | Change | Why |
| --- | --- | --- |
| `Cargo.toml` | `tools/prepare_ios_deps.sh` appends `[patch.crates-io] libc = { path = "vendor/libc" }` | Upstream libc exports `sockaddr_ctl` / `CTLIOCGINFO` / `SYSPROTO_*` / `RTM_IFINFO2` only for `target_os = "macos"`, while `nix` and `sysinfo` (pulled in by webrtc) reference them on iOS too |
| `patches/0001-ios-libc-constants.patch` | The `Cargo.toml` hunk above plus four cfg widenings in libc `src/unix/bsd/apple/mod.rs` | Same as above; macOS behaviour is unchanged |
| `tools/prepare_ios_deps.sh` | Copies `libc-0.2.191` from the cargo cache into `vendor/libc/` and applies the patch (idempotent) | Keeps 5.7 MB of vendored dependency out of the repository |
| `src/client.rs` | `gamepad` module gated by `#[cfg(not(any(android, ios)))]`; iOS/Android get stub functions | `gilrs` has no iOS backend |
| `flutter/ios/Podfile` | `platform :ios, '16.0'`; `IPHONEOS_DEPLOYMENT_TARGET = '16.0'`; optional `KGD_SPECS_REPO` mirror | iPadOS 16 floor plus a working mirror in mainland China |
| `flutter/ios/Runner.xcodeproj/project.pbxproj` | Three deployment targets 15.0 → 16.0; three Bundle IDs → `com.kgd.kgddesk` | Identity and OS floor |
| `flutter/ios/Runner/Info.plist` | Display name → `KgdDesk`; Local Network / Microphone / Photo usage strings added | Required for runtime prompts |
| `flutter/ios/Runner/Runner.entitlements` | `aps-environment` removed | A TrollStore self-signed build carrying it will not install |
| `flutter/ios/Runner/bridge_generated.h` | Added (copied from `flutter/macos/Runner/`) | `bindings.h` includes it; upstream lacks the file on iOS |
| `flutter/ios/Runner/Assets.xcassets/AppIcon.appiconset/` | 24 icons replaced with the KgdDesk set | Brand consistency |
| `flutter/ios/exportOptions.plist` | Bundle ID → `com.kgd.kgddesk` | Signing / export configuration |

`flutter/ios/Podfile.lock` is **not** tracked (its Specs repository path is machine-specific); the first `pod install` regenerates it. `Cargo.lock` stays identical to `macos-client/`; the libc patch rewrites it locally, so it is not tracked either.

## Project Layout

`libs/hbb_common` is a git submodule — initialise it after cloning:

```bash
git submodule update --init --recursive
```

```text
ipados-client/
├── src/               Protocol, codecs, input encoding (iOS adaptation: gamepad stub in src/client.rs)
├── libs/scrap/        Capture and codec wrappers (iPad uses the decode path only)
├── flutter/           Flutter UI (ios Runner, settings, remote page, toolbar)
├── patches/           iOS build patches (libc Darwin constant cfgs)
├── tools/             prepare_ios_deps.sh: materialises vendor/libc and applies the patch
├── vendor/libc/       (generated, not tracked) Vendored libc with apple-target POSIX socket constants enabled
├── res/               Icons, resources, packaging scripts
├── Cargo.toml         Rust core and feature flags (flutter / hwcodec)
└── README.upstream.md Original upstream RustDesk README
```

`target/`, `vcpkg/`, `dist/`, `flutter/build/`, `flutter/ios/Pods/` and the generated `vendor/` are local build artefacts and are not tracked.

## Known Limitations

- Viewer-only; it cannot act as a host. See [Differences from macOS](#differences-from-macos).
- Gamepad passthrough is stubbed — the UI remains but has no effect.
- Video is software-decoded; high-bitrate H.265 runs hot and drops frames.
- The IPA is unsigned and must be installed through TrollStore; it will not run on devices without it.
- No on-device regression was performed at release time: verification covered package layout, `Info.plist`, framework dependencies and symbols only. If the app crashes on device, check the TrollStore signing state and the usage descriptions first.

## Feedback

When opening an issue, please include:

- iPad model, iPadOS version and TrollStore version
- Host OS and version (macOS / Windows / HarmonyOS)
- Reproduction steps, plus screenshots for visual issues
- The log bundle from `Settings → About → Export logs`

## Credits

The iPadOS client is adapted from the `macos-client/` 2.0.4 source tree, which is mainly a recompilation and secondary development based on "[moonlight-macos-enhanced](https://github.com/skyhua0224/moonlight-macos-enhanced)" and the original [RustDesk](https://github.com/rustdesk/rustdesk): UI organisation, settings layout and streaming experience follow the former, while the protocol, capture/encode pipeline and core capabilities come from the latter. Thanks to both authors for their open-source work.

## License

Following upstream RustDesk, this project is licensed under **AGPL-3.0**. Redistributing modified versions as a network service requires releasing them under AGPL-3.0 as well.

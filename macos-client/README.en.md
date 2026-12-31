<div align="center">

# KgdDesk for macOS

**KgdDesk macOS client / host** · Flutter UI + Rust core · RustDesk-compatible protocol

![Version](https://img.shields.io/badge/version-2.0.13-blue)
![macOS](https://img.shields.io/badge/macOS-12.3%2B-black)
![Arch](https://img.shields.io/badge/arch-Intel%20x86__64-lightgrey)
![Codec](https://img.shields.io/badge/H.264%20%2F%20H.265-VideoToolbox-green)
![License](https://img.shields.io/badge/license-AGPL--3.0-orange)

[简体中文](README.md) | English

</div>

`KgdDesk macOS` is the macOS part of the KgdDesk remote desktop suite. One app works both ways: it connects to any RustDesk-compatible ID, and it lets this Mac be controlled from a HarmonyOS phone or a Windows machine. The UI is Flutter; capture, hardware codecs, protocol and input injection live in Rust, with encoding and decoding through VideoToolbox.

**Contents**: [Screenshots](#screenshots) · [Latest version](#latest-version) · [Features](#features) · [Install](#install) · [Rendering](#rendering) · [Audio](#audio) · [Keyboard, mouse, gamepad](#keyboard-mouse-gamepad) · [Logs](#logs) · [Known limitations](#known-limitations) · [Build from source](#build-from-source) · [Feedback](#feedback) · [Credits](#credits)

## Screenshots

Settings → About: version, build time, fingerprint, ID, plus one-click redacted log export, a logging switch and history cleanup.

<p align="center"><img src="docs/images/settings-about.png" width="880" alt="Settings · About: export logs, logging switch, clear history"></p>

Settings → Input & devices: keyboard mode, mouse buttons and wheel direction, pointer speed, gamepad passthrough and stick deadzone.

<p align="center"><img src="docs/images/settings-input.png" width="880" alt="Settings · Input & devices: keyboard, mouse, gamepad"></p>

Settings → Display: GPU texture or software rendering, plus smooth or nearest-neighbour scaling.

<p align="center"><img src="docs/images/settings-display.png" width="880" alt="Settings · Display: render mode and scaling filter"></p>

Settings → Display: H.265 preferred, falling back to H.264 / VP9 when the peer cannot decode it.

<p align="center"><img src="docs/images/settings-codec.png" width="880" alt="Settings · Display: default codec and other defaults"></p>

## Latest version

**2.0.13** (build 28)

- **Fixes bitrate sticking around 8 Mbps no matter what you set**: the VideoToolbox encoders on the controlled side (`hevc_videotoolbox` / `h264_videotoolbox`) only read the bitrate when they are created; changing it at runtime has no effect. So whether you pick auto bitrate or drag the custom bitrate to 61 / 159 / 500 Mbps, the encoder stayed at the value derived from resolution and quality at startup (about 5 Mbps at 2560×1440, about 8 Mbps at 3008×1692), and the ABR quality adjustments were no-ops as well. Now a bitrate change rebuilds the VideoToolbox encoder session at the new bitrate, so both the custom ceiling (up to 500 Mbps) and auto bitrate really take effect. **The controlled machine must also run 2.0.13** (the Windows client still needs this fix ported).
- **Fixes H.265 occasionally degrading to AV1 when controlling a Mac**: after a frame with a missing reference (`Could not find ref with POC 0`), the ffmpeg decoder stays in a draining state and the next two frames fail with EAGAIN; after 3 failures H.265 was marked "unsupported" and reported to the peer, which then switched to CPU software AV1 (around 20 fps, blurry) until reconnecting. Now a decode error immediately rebuilds the decoder context, discards stale frames until the next keyframe and requests a refresh; repeated failures only recreate the decoder and never blacklist H.265. A codec is reported unsupported only when its decoder cannot be created at all.
- **Faster, more reliable connection**: without a WebRTC offer the client no longer fires two duplicate TCP punch requests at once (each click made the rendezvous poll the target twice and asked the peer to create two relays, which easily triggered `Please try later` / relay pairing timeouts); each direct-punch wait was cut from 3 / 6 / 9 s (up to 18 s) to 1.5 / 2 / 2.5 s (up to 6 s), so a failed direct attempt falls back to relay much sooner instead of hanging on "Connecting...". If timeouts persist, check the self-hosted hbbs / hbbr server.
- **Carried over from 2.0.12 / 2.0.11 / 2.0.10**: frozen GPU texture rendering fix, multi-line paste with spaces and line breaks, fixed-bitrate weak-network fallback, real clipboard sync, zero-copy VideoToolbox decoding, ScreenCaptureKit system audio loopback, and more.

## Features

- **Connection**: RustDesk-compatible ID, relay and API server, custom server and key; direct connection first, relay as fallback.
- **Video**: H.265 preferred with automatic fallback to H.264 / VP9 / AV1 / VP8; GPU texture rendering with software fallback; smooth or nearest-neighbour scaling; original size or fit-to-window.
- **Bitrate**: Auto (adaptive by quality preset and network) or a custom fixed bitrate from 5 to 500 Mbps (slider or exact input; 8–30 Mbps suits 1440p).
- **Frame rate**: Auto up to 60 fps (never above the main display refresh rate) with automatic adaptation to decode capacity, or a manual cap.
- **Audio**: system audio loopback on the host or microphone, Opus at 48 kHz.
- **Input**: 1:1 physical or character-mapped keyboard (use Map for CJK input methods on the host); swap mouse buttons, invert wheel, pointer speed.
- **Gamepad**: buttons, sticks and triggers forwarded as-is with a configurable deadzone (8% by default).
- **Files & clipboard**: text clipboard sync and two-way file transfer.
- **Diagnostics**: redacted log export, a global logging switch, and history cleanup.

## Install

Requires macOS 12.3 or later (system audio loopback depends on ScreenCaptureKit; older systems fall back to the microphone). The current build is Intel `x86_64`; Apple silicon runs it through Rosetta.

1. Download `KgdDesk-<version>-macos-x64.dmg` from Releases.
2. Open the DMG and drag `KgdDesk.app` into Applications.
3. The app is self-signed and not notarized. On first launch, right-click → Open, or allow it in **System Settings → Privacy & Security**. If it is still blocked:

```bash
xattr -dr com.apple.quarantine /Applications/KgdDesk.app
```

4. Grant **Screen Recording** (capture), **Accessibility** (input injection) and, only for microphone mode, **Microphone**.

## Rendering

`Settings → Display` offers three render modes:

- **Auto (recommended)**: GPU texture first, software rendering on failure
- **Texture (GPU)**: lowest latency, presented directly by the Flutter engine
- **Software (CPU)**: best compatibility, use it when the picture is grey or torn

Render mode applies on the next session; the scaling filter applies immediately. Keep the codec on Auto: H.265 saves bandwidth, with automatic fallback.

## Audio

The host captures **system audio** by default (ScreenCaptureKit loopback, 48 kHz stereo), which suits video, music and game streaming. Switch to the microphone in the session toolbar when you need to talk. Older systems or missing permissions fall back to the default input device and log the reason.

## Keyboard, mouse, gamepad

- **Keyboard mode**: `1:1` sends physical positions (games, shortcuts); `Map` sends characters and is required when the host uses a CJK input method.
- **Mouse**: swap buttons for left-handed use; invert the wheel to match macOS natural scrolling (applies to new sessions).
- **Gamepad**: passthrough turns on with the session; raise the deadzone if the view drifts, lower it for more responsiveness.

## Logs

- `Settings → About → Export logs` bundles current and historical logs, redacted, ready to send.
- The **logging switch** stops writes to disk; turn it back on before troubleshooting.
- **Clear history** removes old log files and previous exports, keeping the current session log.

The `video perf:` line on the controlling side reports `recv/show/drop/decode/convert/copy/frame/queue`, `cap=` (decode ceiling) and `net=` (measured receive rate). If `show` stays below `recv` while `drop` grows, the bottleneck is local decoding, not the network. If the image is blurry while `net=` is far below the bitrate expected for the current quality preset, look for `image quality re-asserted` — the client automatically asks the host to restore its bitrate.

## Known limitations

- Intel-only build; Apple silicon needs Rosetta 2. A universal binary is planned.
- Not notarized by Apple, so the first launch needs manual approval.
- Intel VideoToolbox encoding has a resolution ceiling (around 4096×2304); capture resolution is reduced automatically rather than falling back to software encoding.
- Decoding goes through VideoToolbox (FFmpeg interface); the resulting `CVPixelBuffer` is handed to the Flutter texture zero-copy (compositing itself uses Metal inside FlutterMacOS). Frames are not yet bound directly as Metal textures via `CVMetalTextureCache`, which would need a custom render pipeline; this is not a bottleneck today.
- The host supports the built-in display and input only; virtual displays are not implemented.
- A custom fixed bitrate is exact only when the host supports `custom_bitrate`; older hosts approximate it with an equivalent quality ratio capped at 2.5× (about 8–9 Mbps at 1440p H.265). Very high bitrates increase per-frame decode time and lower the frame rate; 8–30 Mbps is recommended for 1440p.

## Build from source

Dependencies: Xcode command line tools, Flutter 3.x, Rust toolchain, vcpkg, libsodium.

```bash
git clone https://github.com/KGDJudy/KgdDesk.git
cd KgdDesk/macos-client

# Required for system audio loopback; without it the host only captures the microphone
export VCPKG_ROOT="$PWD/vcpkg"
cargo build --release --features flutter,hwcodec,screencapturekit

./build_kgddesk.sh --no-bump
```

The DMG lands in `dist/`. `build_kgddesk.sh` derives `ROOT` from its own location, so no path edits are needed on another machine; only the signing identity `KgdDesk Self Signed` has to be replaced with your own (without it the script falls back to ad-hoc signing, and macOS permissions are lost on upgrade).

## Repository layout

`libs/hbb_common` is a git submodule — initialize it after cloning:

```bash
git submodule update --init --recursive
```

```text
macos-client/
├── src/               protocol, capture, codecs, input injection, service (macOS glue in src/platform/macos.rs)
├── libs/scrap/        capture and encode wrappers (ScreenCaptureKit / VideoToolbox / hwcodec)
├── flutter/           Flutter UI (macOS runner, settings, remote page, toolbar)
├── res/               icons, resources and packaging scripts
├── tools/             environment and signing helpers (setup_signing.sh creates the self-signed cert)
├── build_kgddesk.sh   one-shot build (version bump, compile, sign, DMG)
├── Cargo.toml         Rust core and feature flags (flutter / hwcodec / screencapturekit)
└── README.upstream.md original upstream RustDesk README
```

`target/`, `vcpkg/`, `dist/` and `flutter/build/` are local build artifacts and are not tracked; clone `vcpkg` into `macos-client/vcpkg` and run `./bootstrap-vcpkg.sh` once.`,


## Feedback

Please include the macOS version and chip, the peer OS and version, reproduction steps with screenshots for visual issues, and the bundle from `Settings → About → Export logs`.

## Credits

The macOS client is mainly a recompilation and secondary development based on [moonlight-macos-enhanced](https://github.com/skyhua0224/moonlight-macos-enhanced) and the original [RustDesk](https://github.com/rustdesk/rustdesk): UI structure and streaming experience follow the former, while the protocol, capture/encode pipeline and core come from the latter. Thanks to both authors.

## License

**AGPL-3.0**, inherited from upstream RustDesk.

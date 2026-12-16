<div align="center">

# KgdDesk for macOS

**KgdDesk macOS client / host** · Flutter UI + Rust core · RustDesk-compatible protocol

![Version](https://img.shields.io/badge/version-2.0.9-blue)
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

**2.0.9** (build 24)

- **Auto bitrate fix**: selecting "Auto bitrate" no longer turns into a fixed 5 Mbps. The Flutter `_apply` path clamped every value to `[5000, 500000]`, turning the auto sentinel `0` into `5000`, and Rust's `custom_bitrate_kbps()` applied the same clamp when reading the config. Zero is now passed through and treated as auto, restoring adaptive bitrate based on quality preset and network.
- **Frame rate no longer stuck at 30**: auto mode now sends its cap (60 fps, never above the main display refresh rate) to the host, which defaults to 30 fps when `custom_fps` is absent; the initial rate starts at min(decode capacity × 5/6, cap) and climbs in +25% steps when the queue is shallow, stepping down only when decode capacity is insufficient or the queue exceeds ~1/5 s. The log line `Set fps to ... (cap, decode_cap, queue)` shows the decision.
- **Latency / responsiveness**: switching quality presets no longer resets fps to 30; the queue-based down-step threshold moved from `decode_fps/2` (40 frames at 80 fps, effectively never) to about 1/5 s (at least 6 frames).
- **Custom bitrate guardrails**: the default value is now 10 Mbps with 8/10/15/20/30 Mbps presets and a hint that 8–30 Mbps suits 1440p (50–500 Mbps measured 20–45 ms/frame decode, only 7–8 fps). For older hosts without `custom_bitrate`, the equivalent quality ratio is capped at 2.5× (about 8–9 Mbps at 1440p H.265) so large values no longer crush the host encoder.
- **Bitrate recovery accuracy**: only runs when frames are actually flowing (≥5 fps and ≥80 kB/s), so static screens no longer log `image quality re-asserted: speed 0 kB/s` every 8 s.
- **Decoding**: VideoToolbox frames stay as `CVPixelBuffer` all the way into the Flutter texture (zero copy); 1440p copy time is about 0.5 ms per frame.
- **Audio**: the host captures system audio through ScreenCaptureKit loopback at 48 kHz stereo, falling back to the microphone (with a log line) when loopback is unavailable.
- **Capture**: when a Retina resolution exceeds the Intel VideoToolbox encoder limit, capture drops to the logical resolution (6K 6016×3384 → 3008×1692).
- **Logging**: logging switch and history cleanup in About; the `video perf:` line reports `net=` (measured receive rate).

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

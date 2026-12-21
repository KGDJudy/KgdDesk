# KgdDesk Remote Desktop Suite

English | [简体中文](README.md)

KgdDesk is a self-hosted remote desktop suite covering a HarmonyOS phone/tablet client, a Windows client/host, a macOS client/host, an iPadOS viewer client, and a KaihongOS client/host for HarmonyOS PC. It is built for game streaming, everyday remote control, and on-site troubleshooting.

## Screenshots

### HarmonyOS phone / tablet client

Vertical connection-info panel in game mode (8.93 MB/s, 71.6 fps, direct TCP, hardware decoding):

![Game mode with vertical connection-info panel](docs/screenshots/game-mode-vertical-panel.jpg)

Horizontal connection-info panel docked to the bottom edge of the screen as a single row:

![Horizontal connection-info panel](docs/screenshots/remote-desktop-horizontal-panel.jpg)

In-app release notes (newest version on top):

![Release notes](docs/screenshots/release-notes-4.21.jpg)

### Windows host

**Display** — virtual display (ZakoVDD v0.18.2) status with check-for-update / uninstall, resolution (720p / 1080p / 1440p / 2160p) and refresh rate (60 / 90 / 120 / 144 Hz), display configuration:

<img src="docs/screenshots/windows-settings-display.png" width="760" alt="Windows host · display settings (virtual display and resolution)">

**About · log tools** — allow-export switch, one-tap diagnostic log export, and history log cleanup (with file count and total size); device ID and fingerprint masked:

<img src="docs/screenshots/windows-settings-about-log-tools.png" width="620" alt="Windows host · about and log tools">

**Input & peripherals** — gamepad passthrough (ViGEmBus driver status), touchpad speed, etc.:

<img src="docs/screenshots/windows-settings-input-gamepad.png" width="680" alt="Windows host · input and peripherals (gamepad)">

### macOS client (v2.0.4)

Settings screens of KgdDesk for macOS v2.0.4:

About page (version, build time, log export; device ID and fingerprint masked):

![macOS about page](docs/screenshots/macos-settings-about.png)

Input & devices: keyboard mode, swap mouse buttons, pointer speed, gamepad passthrough and stick dead zone:

![macOS input and devices](docs/screenshots/macos-settings-input.png)

Display: render mode (GPU texture / CPU software), scaling filter, default display mode:

![macOS display settings](docs/screenshots/macos-settings-display.png)

Display: default codec (auto / VP8 / VP9 / AV1 / H264 / H265) and other default options:

![macOS codec settings](docs/screenshots/macos-settings-codec.png)

### KaihongOS client / host (v1.0)

All-in-one client and host for KaihongOS 6.0+ (x86_64 desktop):

A live remote session into a KaihongOS host, with the status overlay showing speed, fps, latency, target bitrate and codec:

<img src="docs/screenshots/kaihong-remote-control.jpg" width="880" alt="KaihongOS client / host · live remote session">

Settings → Remote experience — resolution, frame rate, decoding mode, super resolution, motion assistant, A/B and X/Y swap, local cursor display, remote audio playback and audio sample rate:

<img src="docs/screenshots/kaihong-settings-remote.png" width="700" alt="KaihongOS client · settings and remote experience">

Host mode — host service status, local ID, temporary and fixed passwords, set fixed password / refresh temporary password / restart host service (ID and passwords masked):

<img src="docs/screenshots/kaihong-host.png" width="700" alt="KaihongOS host · host mode">

Connect page — remote ID input and connection options, saved connections (groups / sorting / search / backup) and LAN devices:

<img src="docs/screenshots/kaihong-connect.png" width="700" alt="KaihongOS client · connect page">

### Android client / host (v1.0)

All-in-one client and host for Android 7.0+ (API 24) phones and tablets — host mode is off by default and requires explicit consent:

Host mode — the host service is off by default; it starts only after the user flips the master switch on the Host page and completes notification / overlay / screen-capture consent. The page shows service status, permission badges (screen capture / input control / audio capture), the local ID, one-time password and fixed-password actions (ID and passwords masked):

<img src="docs/screenshots/android-host.png" width="360" alt="Android host · host mode">

A live remote session from a Windows controller into the Android host (ID masked):

<img src="docs/screenshots/android-remote-control.png" width="820" alt="Android host · live remote session">

Settings → About — version 1.0, build date, fingerprint, local ID, privacy statement, export logs / log switch / clear history:

<img src="docs/screenshots/android-about.png" width="360" alt="Android client · settings and about">

## Sub-projects

| Directory | Description | Platform | Status |
| --- | --- | --- | --- |
| [`harmony-client/`](harmony-client/README.md) | HarmonyOS client (ArkTS/ArkUI + C++ NAPI + Rust core) | HarmonyOS phones / tablets | Open source |
| [`windows-client/`](windows-client/README.md) | Windows client / host (includes virtual display, VDD) | Windows | Open source |
| [`macos-client/`](macos-client/README.md) | macOS client / host | macOS | Open source |
| [`ipados-client/`](ipados-client/README.md) | iPadOS viewer client (TrollStore install, iPadOS 16+) | iPadOS | Open source |
| [`kaihong-client/`](kaihong-client/README.md) | KaihongOS client / host (ArkTS/ArkUI + C++ NAPI + Rust core) | KaihongOS / HarmonyOS PC (x86_64) | Open source |
| [`android-client/`](android-client/README.md) | Android client / host (Flutter + Kotlin native + Rust core) | Android 7.0+ phones / tablets | Open source |

The **HarmonyOS client**, the **Windows host**, the **macOS client**, the **iPadOS viewer client**, the **KaihongOS client / host** and the **Android client / host** are published here. All packages are available in [Releases](https://github.com/KGDJudy/KgdDesk/releases); the iPadOS one ships as an unsigned IPA for TrollStore sideloading (iPadOS 16+, viewer only), the KaihongOS one is an x86_64 HAP requiring KaihongOS 6.0+, and the Android one ships as APKs requiring Android 7.0+ (a universal build plus arm64-v8a / armeabi-v7a / x86_64 split builds). See [macos-client/README.md](macos-client/README.md), [ipados-client/README.md](ipados-client/README.md), [kaihong-client/README.md](kaihong-client/README.md) and [android-client/README.md](android-client/README.md) for capabilities and build steps.

## HarmonyOS client highlights

- Connects to RustDesk-compatible remote IDs; supports custom ID / relay / API servers and a server key
- H.264 / H.265 / VP9 hardware decoding; adaptive resolution is sent as the phone's real screen resolution (no 2x upscaling)
- Frame rate can be locked to a ceiling; in game mode it follows the user setting (60 / 90 / 120)
- Multiple remote displays with switching, plus a per-device "use virtual display as remote screen" switch
- Game mode: virtual gamepad, on-screen key layout and editing, performance-first mode, link diagnostics
- Connection-info panel: speed, fps, requested fps, latency, bitrate, codec, decoder, route, etc.; draggable and can dock to all four screen edges, switchable between horizontal and vertical layouts with layout-specific default position, and configurable visible items
- Mouse, hardware/virtual keyboard, text input, pinch zoom and pan, clipboard text sync, file transfer
- One-tap export of `KgdDesk-diagnostic-Harmony-<timestamp>.txt` diagnostic logs

## Windows host highlights

- Virtual display (ZakoVDD): created on demand, can be made the primary display, resolution and refresh rate selectable — a full desktop even on headless machines
- The controlling side can switch between physical and virtual displays; the display list is delivered with the login response
- 60 / 90 / 120 fps display modes; refresh rate only goes up within a session and is never dragged back to 60 Hz by the client's dynamic fps reduction
- Hardware H.264 / H.265 encoding (NVENC / AMF / QSV) with single-pass, one-frame-VBV rate control
- DXGI capture; on access loss the capturer is rebuilt in place instead of restarting the video service
- Mouse / keyboard / text injection, clipboard text sync, file transfer, compatible with self-hosted ID / relay servers
- Log tools: allow-export switch, one-tap export, history log cleanup

### Windows client (controlling side)

The same installer also works as a controller — the remote-view page and toolbar reuse RustDesk's UI and protocol implementation, so the machine can drive other hosts as soon as it is installed.

- Connects to any RustDesk-compatible remote ID; custom ID / relay / API servers and server key supported, direct connection first with relay fallback
- Windowed and full-screen remote view, toolbar shortcuts, multi-display sessions with switching between physical and virtual displays
- Text clipboard sync and two-way file transfer
- Keyboard and mouse input injected into the peer; both sides share the same input mapping
- Interoperates with the HarmonyOS client and macOS end, either side can control the other (HarmonyOS host-side capability not yet implemented)
## macOS client / host highlights

The macOS end is client and host in one: it can connect to other RustDesk-compatible IDs and let this Mac be controlled from a HarmonyOS phone or a Windows machine. Flutter UI with capture, codecs, protocol and input injection in Rust, using VideoToolbox.

- Connects to RustDesk-compatible remote ID / relay / API servers with a custom server key; direct connection first, relay fallback
- H.265 preferred with fallback to H.264 / VP9 / AV1 / VP8 per peer capability; GPU texture rendering with automatic fallback to software rendering; smooth or sharp scaling filter
- Optional frame-rate ceiling; actual output is bounded by local decoding capability instead of queuing latency
- Audio: system-audio loopback via ScreenCaptureKit (48 kHz stereo) on the host side, falling back to the microphone when loopback is unavailable; Opus encoded
- Input: `1:1` physical and `Map` character keyboard modes (use Map when the host uses Chinese / Japanese IMEs), swap mouse buttons, invert wheel, pointer speed — all applied immediately
- Gamepad passthrough: buttons, sticks and triggers forwarded as-is; 8% default stick dead zone, adjustable
- Text clipboard sync and two-way file transfer
- Diagnostics: log switch, one-tap masked log export, and history log cleanup on the About page


## iPadOS viewer client highlights

The iPad build is viewer-only: connect an iPad to any RustDesk-compatible ID, or to a host on the local network. It shares the KgdDesk 2.0.4 source; the package is an unsigned IPA, self-signed by TrollStore on iPadOS 16 and later. **Current version 1.0 (build 11)**, counted independently from macOS.

- Connects to RustDesk-compatible remote IDs; supports custom ID / relay / API servers and a server key, direct-first with automatic relay fallback
- Video prefers H.265 and falls back to H.264 / VP9 / AV1 / VP8; VideoToolbox hardware decoding with GPU texture rendering; smooth and sharp scaling filters
- Frame rate (5–240 FPS) and bitrate (5–200 Mbps) adjustable per session, bounded by local decoding capability instead of queuing latency
- Touch maps to the mouse with two-finger scrolling; Bluetooth / Magic Keyboard supports both the 1:1 physical and character-map modes, plus pointer speed, button swap and wheel inversion
- Game mode: on-screen virtual gamepad (sticks, D-pad, ABXY, shoulders, triggers, `STEAM`), draggable and pinch-scalable layout, physical gamepad passthrough, Steam Big Picture
- Virtual display: one tap inserts a virtual monitor on a Windows host and switches to it; never created automatically on connect
- Receives remote audio; microphone uplink for voice; text clipboard sync and two-way file transfer
- Diagnostics: one-click redacted export (local ID, server addresses and passwords masked), log switch and clear history; exports are reachable under Files → On My iPad → KgdDesk

Preview (iPad against a Windows host over H.265 at 93 Mbps, 4:2:0):

Game mode panel — on-screen gamepad switch, layout editing, Steam Big Picture, physical gamepad passthrough, virtual display:

<img src="docs/screenshots/ipados-game-mode-panel.jpg" width="760" alt="iPadOS client · game mode panel">

Steam Big Picture with the on-screen gamepad on top (14.4 MB/s, 87 fps, 20 ms latency, H.265):

<img src="docs/screenshots/ipados-steam-bigpicture.jpg" width="760" alt="iPadOS client · Steam Big Picture with on-screen gamepad">

About page — version 1.0, build date, log export / switch / cleanup (device ID masked):

<img src="docs/screenshots/ipados-settings-about.jpg" width="760" alt="iPadOS client · settings about page">

Session menu — game mode, frame rate, bitrate, virtual display, OS password, clipboard, `Ctrl+Alt+Del`, reboot / lock, block input, refresh, recording, copy fingerprint:

<img src="docs/screenshots/ipados-session-menu.jpg" width="760" alt="iPadOS client · session menu">

## KaihongOS client / host highlights

The KaihongOS end (KaihongOS 6.0+, x86_64 desktop) is client and host in one: it can connect to other RustDesk-compatible IDs, and let this machine be controlled from Windows / macOS / HarmonyOS clients. UI in ArkTS/ArkUI, with capture, codecs, protocol and input injection in Rust. **Current version 1.0** (versionCode `10000000`).

- Connects to RustDesk-compatible remote IDs; supports custom ID / relay / API servers and a server key, direct-first with automatic relay fallback
- Saved connections with grouping, sorting, search and backup, plus LAN device discovery
- Adjustable remote experience: resolution, frame-rate ceiling, decoding mode, super resolution, motion assistant, A/B and X/Y swap, local pointer display, remote audio playback and audio sample rate
- Host service starts automatically with the app, showing the local ID, temporary password and fixed password; supports setting a fixed password, refreshing the temporary password and restarting the host service
- Screen capture over AVScreenCapture raw RGBA with the system content picker disabled and a privacy-authorization exemption granted via system signing and ACL, so frames flow as soon as a session connects
- Keyboard and mouse events injected locally; controller and host share the same input mapping
- Diagnostics: one-tap export of `KgdDesk-diagnostic-Kaihong-<timestamp>.txt` covering permissions, capture, connection lifecycle and the redacted engine log tail

## Android client / host highlights

All-in-one client and host for Android 7.0+ (API 24) phones and tablets. The UI is Flutter with three bottom tabs (Connect / Host / Settings) and the KgdDesk HarmonyOS / KaihongOS look; codecs, protocol and networking live in Rust; screen capture, accessibility input injection and the foreground service are implemented in Kotlin. **Current version 1.0** (versionName `1.0`, universal versionCode `10000000`).

- Connects to RustDesk-compatible remote IDs; supports custom ID / relay / API servers and a server key; saved connections, QR-code connect, file manager and camera viewer
- **Host mode is off by default**: launching the app never starts the host service, and start-on-boot is off by default. The user must enable the master switch on the Host page, grant notification and overlay permissions, confirm the prompt, and approve the system MediaProjection screen-capture dialog; the foreground host service starts only after every step succeeds and stops when the switch is turned off
- Shows the local ID, one-time password (refreshable) and fixed-password setting, plus restart host service; permission badges report screen capture / input control / audio capture status
- Screen capture via MediaProjection + VirtualDisplay + ImageReader with frames encoded by the Rust core; remote keyboard and mouse input injected through the "KgdDesk Input" accessibility service
- Controllable from Windows / macOS / HarmonyOS / KaihongOS and other RustDesk-compatible clients
- About & logs: version, build date, device fingerprint, ID, privacy statement, export logs / log switch / clear history
- Three ABIs: arm64-v8a, armeabi-v7a, x86_64 (universal build includes all)

## Build

- HarmonyOS client: [harmony-client/README.md](harmony-client/README.md#构建)
- Windows host: [windows-client/README.md](windows-client/README.md#构建)
- macOS client: [macos-client/README.md](macos-client/README.md#从源码构建)
- iPadOS viewer client: [ipados-client/README.md](ipados-client/README.md#build-from-source)
- KaihongOS client / host: [kaihong-client/README.md](kaihong-client/README.md#安装)
- Android client / host: [android-client/README.md](android-client/README.md#从源码构建)

## Acknowledgements

The HarmonyOS client is mainly a recompilation and secondary development based on "芝麻远控" ([oliverhy/StarRustDesk](https://github.com/oliverhy/StarRustDesk)) and the original [RustDesk](https://github.com/rustdesk/rustdesk). Special thanks to **oliverhy**, the author of 芝麻远控, for the great support and assistance.

The KaihongOS client / host follows the UI style and project structure of the HarmonyOS client, with host-side screen capture, input injection and remote protocol built on the original RustDesk core.

The Android client / host is a recompilation and secondary development based on the original RustDesk Flutter client and Rust core, with the UI style and palette following the KgdDesk HarmonyOS / KaihongOS clients; host-side screen capture, accessibility input injection and the foreground service are adapted from the RustDesk Android implementation.

The Windows host is mainly a recompilation and secondary development based on [Foundation Sunshine](https://github.com/AlkaidLab/foundation-sunshine) and the original [RustDesk](https://github.com/rustdesk/rustdesk). Its codec pipeline, low-latency encoding parameters and virtual display approach (ZakoVDD, [qiin2333/zako-vdd](https://github.com/qiin2333/zako-vdd)) served as the main reference for this work.

The macOS client is mainly a recompilation and secondary development based on [moonlight-macos-enhanced](https://github.com/skyhua0224/moonlight-macos-enhanced) and the original [RustDesk](https://github.com/rustdesk/rustdesk): UI organization, settings grouping and streaming experience follow the former, while the protocol, capture/encode pipeline and core capabilities come from the latter.

## License

No license has been selected yet. Add a license before publishing this project publicly.

## Disclaimer

This project is a personal tool provided "as is", with no guarantee of usability or security. Use remote control features only on devices you own or are explicitly authorized to access.

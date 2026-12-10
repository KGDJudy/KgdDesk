# KgdDesk Remote Desktop Suite

English | [简体中文](README.md)

KgdDesk is a self-hosted remote desktop suite covering a HarmonyOS phone/tablet client, a Windows client/host, and a macOS client/host. It is built for game streaming, everyday remote control, and on-site troubleshooting.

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

## Sub-projects

| Directory | Description | Platform | Status |
| --- | --- | --- | --- |
| [`harmony-client/`](harmony-client/README.md) | HarmonyOS client (ArkTS/ArkUI + C++ NAPI + Rust core) | HarmonyOS phones / tablets | Released |
| [`windows-client/`](windows-client/README.md) | Windows client / host (includes virtual display, VDD) | Windows | Released |
| [`macos-client/`](macos-client/README.md) | macOS client / host | macOS | Released |
| `kaihong-client/` | HarmonyOS PC client / host | KaihongOS / HarmonyOS PC | Planned |

The **HarmonyOS client**, the **Windows host** and the **macOS client** are published here. The macOS build is available in [Releases](https://github.com/KGDJudy/KgdDesk/releases); see [macos-client/README.md](macos-client/README.md) for capabilities and build steps.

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

## Build

- HarmonyOS client: [harmony-client/README.md](harmony-client/README.md#构建)
- Windows host: [windows-client/README.md](windows-client/README.md#构建)
- macOS client: [macos-client/README.md](macos-client/README.md#从源码构建)

## Acknowledgements

The HarmonyOS client is mainly a recompilation and secondary development based on "芝麻远控" ([oliverhy/StarRustDesk](https://github.com/oliverhy/StarRustDesk)) and the original [RustDesk](https://github.com/rustdesk/rustdesk). Special thanks to **oliverhy**, the author of 芝麻远控, for the great support and assistance.

The Windows host is mainly a recompilation and secondary development based on [Foundation Sunshine](https://github.com/AlkaidLab/foundation-sunshine) and the original [RustDesk](https://github.com/rustdesk/rustdesk). Its codec pipeline, low-latency encoding parameters and virtual display approach (ZakoVDD, [qiin2333/zako-vdd](https://github.com/qiin2333/zako-vdd)) served as the main reference for this work.

## License

No license has been selected yet. Add a license before publishing this project publicly.

## Disclaimer

This project is a personal tool provided "as is", with no guarantee of usability or security. Use remote control features only on devices you own or are explicitly authorized to access.

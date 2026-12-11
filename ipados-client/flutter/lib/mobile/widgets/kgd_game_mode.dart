// KgdDesk 移动端「游戏模式」相关 UI。
//
// 这里放四块内容，全部只在远控会话里用：
//   1. 游戏模式面板：屏幕虚拟手柄、键位修改、Steam Big Picture、物理手柄直通
//   2. 帧率面板：自动 / 30 / 60 / 90 / 120 / 自定义
//   3. 码率面板：自动 / 自定义 5–200 Mbps
//   4. 屏幕虚拟手柄本体（叠加在远控画面上，可拖动键位、可改大小）
//
// 手柄事件走 `gamepad_event`（见 src/gamepad_ids.rs）：被控端按同一张表回放成
// 一个本地虚拟手柄。屏幕手柄固定用 id 0，实体手柄由 Swift 侧用 1 起编号。

import 'dart:async';
import 'dart:convert';
import 'dart:typed_data';
import 'dart:math' as math;

import 'package:flutter/gestures.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:get/get.dart';

import '../../common.dart';
import '../../consts.dart';
import '../../models/model.dart';
import '../../models/platform_model.dart';

// ---------------------------------------------------------------------------
// 本地选项 key（用 mainGet/SetLocalOption 持久化，跨会话保留）
// ---------------------------------------------------------------------------

const String kKgdOptionVirtualGamepad = 'kgd-virtual-gamepad';
const String kKgdOptionGamepadLayout = 'kgd-gamepad-layout';
const String kKgdOptionPhysicalGamepad = 'kgd-physical-gamepad';
const String kKgdOptionFpsMode = 'kgd-fps-mode';
const String kKgdOptionBitrateMode = 'kgd-bitrate-mode';

/// 屏幕虚拟手柄的手柄槽位。
///
/// 与鸿蒙版完全一致：**实体手柄占槽位 0，屏幕手柄占槽位 1**。被控端按槽位
/// 回放到自己的虚拟手柄上，两边抢同一路会出现「实体手柄一动，屏幕手柄状态
/// 被顶掉」的问题。
const int kKgdScreenPadId = 1;

/// 实体手柄的槽位（与鸿蒙版一致）。
const int kKgdPhysicalPadId = 0;

// ---------------------------------------------------------------------------
// 全局状态：远控页叠不叠加手柄、是否在编辑键位、实体手柄是否直通
// ---------------------------------------------------------------------------

final RxBool kgdGamepadEnabled = false.obs;
final RxBool kgdGamepadEditing = false.obs;
final RxBool kgdPhysicalGamepadOn = false.obs;
final RxList<Map<String, dynamic>> kgdPadControllers = <Map<String, dynamic>>[].obs;

// ---------------------------------------------------------------------------
// 按键 / 轴编号（与 src/gamepad_ids.rs 完全一致）
// ---------------------------------------------------------------------------

class KgdBtn {
  static const int a = 0;
  static const int b = 1;
  static const int x = 2;
  static const int y = 3;
  static const int lb = 4;
  static const int rb = 5;
  static const int back = 6;
  static const int start = 7;
  static const int guide = 8;
  static const int l3 = 9;
  static const int r3 = 10;
  static const int dpadUp = 11;
  static const int dpadDown = 12;
  static const int dpadLeft = 13;
  static const int dpadRight = 14;
  static const int lt = 17;
  static const int rt = 18;
}

class KgdAxis {
  static const int leftX = 0;
  static const int leftY = 1;
  static const int rightX = 2;
  static const int rightY = 3;
  static const int leftTrigger = 4;
  static const int rightTrigger = 5;
  static const int triggerMax = 32767;
}

// ---------------------------------------------------------------------------
// 协议封装
// ---------------------------------------------------------------------------

Future<void> kgdPadButton(SessionID sessionId, int index, bool pressed) =>
    bind.sessionGamepadButton(
        sessionId: sessionId,
        id: kKgdScreenPadId,
        index: index,
        pressed: pressed);

Future<void> kgdPadAxis(SessionID sessionId, int index, int value) =>
    bind.sessionGamepadAxis(
        sessionId: sessionId, id: kKgdScreenPadId, index: index, value: value);

Future<void> kgdPadReset(SessionID sessionId) =>
    bind.sessionGamepadReset(sessionId: sessionId, id: kKgdScreenPadId);

// ---------------------------------------------------------------------------
// 实体手柄（iOS GameController，见 Runner/AppDelegate.swift）
// ---------------------------------------------------------------------------

const MethodChannel _kGamepadChannel = MethodChannel('kgd/gamepad');

/// 监听 Swift 侧的手柄连接变化。非 iOS / 老版本没有这个通道时静默忽略。
void kgdInitGamepadChannel() {
  _kGamepadChannel.setMethodCallHandler((call) async {
    if (call.method == 'controllersChanged') {
      final list = (call.arguments as List?) ?? const [];
      kgdPadControllers.assignAll(
          list.map((e) => Map<String, dynamic>.from(e as Map)).toList());
    }
    return null;
  });
  kgdRefreshControllers();
}

Future<void> kgdRefreshControllers() async {
  try {
    final list =
        await _kGamepadChannel.invokeMethod<List<dynamic>>('getControllers');
    kgdPadControllers.assignAll(
        (list ?? const []).map((e) => Map<String, dynamic>.from(e as Map)).toList());
  } catch (_) {
    // 不是 iOS，或 Swift 侧还没建好通道：当作没有手柄。
    kgdPadControllers.clear();
  }
}

/// 打开 / 关闭物理手柄直通。开的时候把当前会话交给 Rust，关的时候先松键。
Future<void> kgdSetPhysicalGamepad(FFI ffi, SessionID sessionId, bool on) async {
  kgdPhysicalGamepadOn.value = on;
  bind.mainSetLocalOption(key: kKgdOptionPhysicalGamepad, value: on ? 'Y' : '');
  if (on) {
    await bind.sessionStartGamepadCapture(sessionId: sessionId);
  } else {
    await bind.sessionGamepadReset(sessionId: sessionId, id: kKgdPhysicalPadId);
    await bind.sessionStopGamepadCapture();
  }
}

// ---------------------------------------------------------------------------
// 会话开始 / 结束时的收尾
// ---------------------------------------------------------------------------

/// 会话建立后按本地选项恢复虚拟手柄的显示状态。
void kgdRestoreGamepadState() {
  kgdGamepadEnabled.value =
      bind.mainGetLocalOption(key: kKgdOptionVirtualGamepad) == 'Y';
  kgdPhysicalGamepadOn.value =
      bind.mainGetLocalOption(key: kKgdOptionPhysicalGamepad) == 'Y';
  kgdGamepadEditing.value = false;
}

/// 会话建立后按本地选项恢复帧率 / 码率。用户设过就沿用，没设过就不碰默认值。
Future<void> kgdApplySavedQuality(FFI ffi, SessionID sessionId) async {
  final fps = int.tryParse(
          bind.mainGetLocalOption(key: kKgdOptionFpsMode)) ??
      0;
  if (fps > 0) {
    await bind.sessionSetCustomFps(sessionId: sessionId, fps: fps);
  }
  final mode = bind.mainGetLocalOption(key: kKgdOptionBitrateMode);
  if (mode.startsWith('custom:')) {
    final mbps = double.tryParse(mode.split(':').last);
    if (mbps != null && mbps > 0) {
      final display = ffi.ffiModel.pi.tryGetDisplay();
      final percent = kgdMbpsToPercent(
          mbps, display?.width ?? 1920, display?.height ?? 1080);
      await bind.sessionSetCustomImageQuality(
          sessionId: sessionId, value: percent);
    }
  }
}

/// 会话结束：把远端按着的键松开，别让它停在「一直按着」的状态。
Future<void> kgdReleaseGamepad(SessionID sessionId) async {
  kgdGamepadEditing.value = false;
  if (kgdGamepadEnabled.value) {
    await kgdPadReset(sessionId);
  }
  if (kgdPhysicalGamepadOn.value) {
    await bind.sessionGamepadReset(sessionId: sessionId, id: kKgdPhysicalPadId);
    await bind.sessionStopGamepadCapture();
  }
}

// ---------------------------------------------------------------------------
// Steam Big Picture
// ---------------------------------------------------------------------------

/// 让被控端打开 Steam Big Picture。
///
/// 走的是「Win+R → 输入 steam://open/bigpicture → 回车」这条路，不需要被控端
/// 装任何东西，也不用开终端权限；代价是只对 Windows 被控端有效。
Future<void> kgdOpenSteamBigPicture(FFI ffi, SessionID sessionId) async {
  final pi = ffi.ffiModel.pi;
  if (pi.platform != kPeerPlatformWindows) {
    showToast('Steam 大屏模式需要 Windows 被控端');
    return;
  }
  final input = ffi.inputModel;
  if (ffi.ffiModel.viewOnly) {
    showToast('只看模式无法操作被控端');
    return;
  }
  showToast('正在被控端打开 Steam 大屏模式');
  // Win+R 打开「运行」
  final oldMeta = input.command;
  input.command = true;
  input.inputKey('VK_R');
  input.command = oldMeta;
  await Future.delayed(const Duration(milliseconds: 600));
  await bind.sessionInputString(
      sessionId: sessionId, value: 'steam://open/bigpicture');
  await Future.delayed(const Duration(milliseconds: 400));
  input.inputKey('VK_RETURN');
}

// ---------------------------------------------------------------------------
// 帧率
// ---------------------------------------------------------------------------

const List<int> kKgdFpsPresets = [30, 60, 90, 120];

String _fpsModeLabel(int fps) => fps <= 0 ? '自动' : '$fps FPS';

Future<void> kgdApplyFps(SessionID sessionId, int fps) async {
  await bind.sessionSetCustomFps(sessionId: sessionId, fps: fps);
  bind.mainSetLocalOption(
      key: kKgdOptionFpsMode, value: fps <= 0 ? '' : '$fps');
}

/// 当前会话请求的帧率上限，0 表示自动。
Future<int> kgdCurrentFps(SessionID sessionId) async {
  final v = await bind.sessionGetOption(sessionId: sessionId, arg: 'custom-fps');
  final fps = int.tryParse(v ?? '') ?? 0;
  return fps < 5 ? 0 : fps;
}

Future<void> kgdShowFpsDialog(FFI ffi, String id) async {
  final sessionId = ffi.sessionId;
  final current = await kgdCurrentFps(sessionId);
  // 注意：这个变量必须放在 show 的 builder **外面**。
  // OverlayDialogManager 用 StatefulBuilder 包 builder，每次 setState 都会重跑
  // builder；写在里面的 `var value = current` 会把刚选中的值重置回打开时的旧值，
  // 表现出来就是「点了没反应 / 选项跳回去」。
  var value = current;
  ffi.dialogManager.show((setState, close, context) {
    Future<void> apply(int fps) async {
      value = fps;
      await kgdApplyFps(sessionId, fps);
    }

    Widget row(String label, int fps) => getRadio<String>(
          Text(label),
          '$fps',
          '$value',
          (v) async {
            if (v == null) return;
            if (v == 'custom') {
              close();
              _kgdShowCustomFpsDialog(ffi, sessionId, value < 5 ? 60 : value);
              return;
            }
            setState(() => value = int.parse(v));
            await apply(int.parse(v));
          },
        );

    final isCustomMode = value > 0 && !kKgdFpsPresets.contains(value);

    return CustomAlertDialog(
      title: const Text('帧率'),
      content: SingleChildScrollView(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            getRadio<String>(
              const Text('自动（跟随网络）'),
              'auto',
              value <= 0 ? 'auto' : (isCustomMode ? 'custom' : '$value'),
              (v) async {
                if (v != 'auto') return;
                setState(() => value = 0);
                await apply(0);
              },
            ),
            ...kKgdFpsPresets.map((f) => row(_fpsModeLabel(f), f)),
            getRadio<String>(
              const Text('自定义'),
              'custom',
              isCustomMode ? 'custom' : '',
              (v) {
                if (v != 'custom') return;
                close();
                _kgdShowCustomFpsDialog(ffi, sessionId, value < 5 ? 60 : value);
              },
            ),
            const Divider(),
            Text(
              '当前：${value <= 0 ? '自动（由网络延迟自适应）' : '$value FPS'}',
              style: const TextStyle(fontSize: 12),
            ),
            const SizedBox(height: 4),
            const Text(
              '帧率越高越跟手，但吃带宽和设备解码能力；公共中继服务器会被限制在 30 FPS。',
              style: TextStyle(fontSize: 11),
            ),
          ],
        ),
      ),
      actions: [
        dialogButton('关闭', onPressed: close, isOutline: true),
      ],
    );
  }, clickMaskDismiss: true, backDismiss: true);
}

void _kgdShowCustomFpsDialog(FFI ffi, SessionID sessionId, int current) {
  final controller =
      TextEditingController(text: current > 0 ? current.toString() : '60');
  ffi.dialogManager.show((setState, close, context) {
    Future<void> apply() async {
      final v = int.tryParse(controller.text.trim());
      if (v == null || v < 5 || v > 240) {
        setState(() {});
        return;
      }
      await kgdApplyFps(sessionId, v);
      close();
    }

    return CustomAlertDialog(
      title: const Text('自定义帧率'),
      content: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          TextField(
            controller: controller,
            keyboardType: TextInputType.number,
            inputFormatters: [FilteringTextInputFormatter.digitsOnly],
            decoration: const InputDecoration(
              labelText: '帧率（5 – 240 FPS）',
              border: OutlineInputBorder(),
            ),
          ),
        ],
      ),
      actions: [
        dialogButton('取消', onPressed: close, isOutline: true),
        dialogButton('确定', onPressed: apply),
      ],
      onSubmit: apply,
      onCancel: close,
    );
  }, clickMaskDismiss: true, backDismiss: true);
}

// ---------------------------------------------------------------------------
// 码率
// ---------------------------------------------------------------------------

/// 被控端的分辨率 → RustDesk 的基准码率（kbps）。
///
/// 与 `libs/scrap/src/common/codec.rs` 的 `base_bitrate()` 同一张表；实际码率是
/// 基准 × 比例，协议里传的比例就是这里换算出来的百分比。
int kgdBaseBitrateKbps(int width, int height) {
  const presets = <List<int>>[
    [640, 480, 400],
    [800, 600, 500],
    [1024, 768, 800],
    [1280, 720, 1000],
    [1366, 768, 1100],
    [1440, 900, 1300],
    [1600, 900, 1500],
    [1920, 1080, 2073],
    [2048, 1080, 2200],
    [2560, 1440, 3000],
    [3440, 1440, 4000],
    [3840, 2160, 5000],
    [7680, 4320, 12000],
  ];
  if (width <= 0 || height <= 0) return 2073;
  final pixels = width * height;
  var best = presets[7];
  var bestDelta = (best[0] * best[1] - pixels).abs();
  for (final p in presets) {
    final delta = (p[0] * p[1] - pixels).abs();
    if (delta < bestDelta) {
      best = p;
      bestDelta = delta;
    }
  }
  final base = best[2] * (pixels / (best[0] * best[1]));
  return base.round();
}

/// 协议里 `custom_image_quality` 是「百分比的 256 倍」，被控端换算成
/// `比例 = 百分比 / 50`，实际码率 = 基准 × 比例。
const int kKgdMaxQualityPercent = 2000; // 2019 之后的协议上限（比例 40）
const int kKgdDefaultQualityPercent = 50; // 比例 1.0，即基准码率

int kgdMbpsToPercent(double mbps, int width, int height) {
  final base = kgdBaseBitrateKbps(width, height);
  final percent = (mbps * 1000 * 50 / base).round();
  return percent.clamp(10, kKgdMaxQualityPercent);
}

double kgdPercentToMbps(int percent, int width, int height) {
  final base = kgdBaseBitrateKbps(width, height);
  return base * (percent / 50.0) / 1000.0;
}

/// 当前分辨率下协议能到的最大码率（Mbps）。
double kgdMaxMbps(int width, int height) =>
    kgdPercentToMbps(kKgdMaxQualityPercent, width, height);

Future<void> kgdShowBitrateDialog(FFI ffi, String id) async {
  final sessionId = ffi.sessionId;
  final display = ffi.ffiModel.pi.tryGetDisplay();
  final width = display?.width ?? 1920;
  final height = display?.height ?? 1080;
  final base = kgdBaseBitrateKbps(width, height);
  final maxMbps = kgdMaxMbps(width, height);

  final savedQuality = await bind.sessionGetCustomImageQuality(sessionId: sessionId);
  final currentPercent =
      (savedQuality != null && savedQuality.isNotEmpty) ? savedQuality[0] : 0;
  final savedMode = bind.mainGetLocalOption(key: kKgdOptionBitrateMode);
  var customMbps = double.tryParse(savedMode.split(':').last) ?? 20.0;
  if (currentPercent > 0) {
    customMbps = kgdPercentToMbps(currentPercent, width, height);
  }

  // 同帧率面板：状态放在 builder 外面，否则每次 setState 都会把用户刚点的
  // 「自定义码率」重置回「自动」，滑杆随之变灰，看起来就是点不动。
  var isCustom = savedMode.startsWith('custom');
  var mbps = customMbps.clamp(5.0, 200.0).toDouble();
  // 已下发给被控端的比例（0 = 自动）。点选/拖动后立刻回显，
  // 用来确认「这次改动真的发出去了」，而不是只改了界面。
  var appliedPercent = currentPercent;
  ffi.dialogManager.show((setState, close, context) {
    Future<void> applyAuto() async {
      // 自动 = 回到画质预设（Balanced 67% 基准），再按当前帧率补一次，
      // 因为 `save_image_quality` 非 custom 时会把帧率压回 30。
      await bind.sessionSetImageQuality(sessionId: sessionId, value: 'balanced');
      final fps = await kgdCurrentFps(sessionId);
      final wanted = int.tryParse(
              bind.mainGetLocalOption(key: kKgdOptionFpsMode)) ??
          0;
      if (wanted > 0 && wanted != fps) {
        await kgdApplyFps(sessionId, wanted);
      } else if (wanted == 0 && fps != 30) {
        await bind.sessionSetCustomFps(sessionId: sessionId, fps: 0);
      }
      bind.mainSetLocalOption(key: kKgdOptionBitrateMode, value: '');
      appliedPercent = 0;
      setState(() {});
    }

    Future<void> applyCustom(double value) async {
      mbps = value;
      final percent = kgdMbpsToPercent(value, width, height);
      await bind.sessionSetCustomImageQuality(
          sessionId: sessionId, value: percent);
      bind.mainSetLocalOption(
          key: kKgdOptionBitrateMode, value: 'custom:${value.round()}');
      appliedPercent = percent;
      setState(() {});
    }

    return CustomAlertDialog(
      title: const Text('码率'),
      content: SingleChildScrollView(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            getRadio<String>(
              const Text('自动（跟随画质预设，网络自适应）'),
              'auto',
              isCustom ? 'custom' : 'auto',
              (v) async {
                if (v != 'auto') return;
                setState(() => isCustom = false);
                await applyAuto();
              },
            ),
            getRadio<String>(
              const Text('自定义码率'),
              'custom',
              isCustom ? 'custom' : 'auto',
              (v) async {
                if (v != 'custom') return;
                setState(() => isCustom = true);
                await applyCustom(mbps);
              },
            ),
            const SizedBox(height: 8),
            Opacity(
              opacity: isCustom ? 1 : 0.45,
              child: Column(
                children: [
                  Slider(
                    min: 5,
                    max: 200,
                    divisions: 39,
                    value: mbps.toDouble(),
                    label: '${mbps.round()} Mbps',
                    onChanged: isCustom
                        ? (v) => setState(() => mbps = v)
                        : null,
                    onChangeEnd: isCustom ? (v) => applyCustom(v) : null,
                  ),
                  Text(
                    '${mbps.round()} Mbps',
                    style: const TextStyle(
                        fontSize: 16, fontWeight: FontWeight.bold),
                  ),
                ],
              ),
            ),
            const Divider(),
            Text(
              '被控端 ${width}x$height，基准 ${(base / 1000).toStringAsFixed(1)} Mbps，'
              '当前分辨率下协议上限约 ${maxMbps.toStringAsFixed(0)} Mbps',
              style: const TextStyle(fontSize: 11),
              textAlign: TextAlign.center,
            ),
            const SizedBox(height: 4),
            Text(
              appliedPercent <= 0
                  ? '已生效：自动（由画质预设与被控端 ABR 决定）'
                  : '已生效：约 ${kgdPercentToMbps(appliedPercent, width, height).toStringAsFixed(1)} Mbps'
                      '（比例 ${(appliedPercent / 50).toStringAsFixed(2)}，协议值 $appliedPercent）',
              style: const TextStyle(fontSize: 11),
              textAlign: TextAlign.center,
            ),
          ],
        ),
      ),
      actions: [
        dialogButton('关闭', onPressed: close, isOutline: true),
      ],
    );
  }, clickMaskDismiss: true, backDismiss: true);
}

// ---------------------------------------------------------------------------
// 游戏模式面板
// ---------------------------------------------------------------------------

Future<void> kgdShowGameModeDialog(FFI ffi, String id) async {
  final sessionId = ffi.sessionId;
  await kgdRefreshControllers();
  ffi.dialogManager.show((setState, close, context) {
    Future<void> togglePad(bool on) async {
      kgdGamepadEnabled.value = on;
      bind.mainSetLocalOption(
          key: kKgdOptionVirtualGamepad, value: on ? 'Y' : '');
      if (!on) {
        kgdGamepadEditing.value = false;
        await kgdPadReset(sessionId);
      } else {
        // 被控端没有手柄回放能力时，按键不会「没反应地」消失——至少先说明白。
        showToast('虚拟手柄已显示；被控端需支持手柄回放，按键才会在游戏里生效');
      }
      setState(() {});
    }

    Future<void> togglePhysical(bool on) async {
      await kgdSetPhysicalGamepad(ffi, sessionId, on);
      setState(() {});
    }

    return CustomAlertDialog(
      title: const Text('游戏模式'),
      content: SingleChildScrollView(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            SwitchListTile(
              contentPadding: EdgeInsets.zero,
              value: kgdGamepadEnabled.value,
              onChanged: (v) => togglePad(v),
              title: const Text('屏幕虚拟手柄'),
              subtitle: Text(kgdGamepadEnabled.value
                  ? '已显示在远控画面上，可拖动键位'
                  : '在画面上叠加摇杆、十字键和 ABXY'),
            ),
            ListTile(
              contentPadding: EdgeInsets.zero,
              enabled: kgdGamepadEnabled.value,
              title: const Text('虚拟手柄键位修改'),
              subtitle: const Text('拖动摆位置，双指缩放改大小'),
              trailing: const Icon(Icons.tune),
              onTap: kgdGamepadEnabled.value
                  ? () {
                      close();
                      kgdGamepadEditing.value = true;
                    }
                  : null,
            ),
            const Divider(),
            ListTile(
              contentPadding: EdgeInsets.zero,
              title: const Text('打开 Steam 大屏模式'),
              subtitle: const Text('在被控端执行 steam://open/bigpicture'),
              trailing: const Icon(Icons.sports_esports),
              onTap: () async {
                close();
                await kgdOpenSteamBigPicture(ffi, sessionId);
              },
            ),
            const Divider(),
            SwitchListTile(
              contentPadding: EdgeInsets.zero,
              value: kgdPhysicalGamepadOn.value,
              onChanged: (v) => togglePhysical(v),
              title: const Text('物理手柄直通'),
              subtitle: Text(_controllersText()),
            ),
            // 虚拟显示器：连上 Windows 时不会自动创建，只在这里（或 ⋮ 菜单）
            // 由用户主动打开。
            if (ffi.ffiModel.pi.platform == kPeerPlatformWindows &&
                (ffi.ffiModel.pi.isRustDeskIdd ||
                    ffi.ffiModel.pi.isAmyuniIdd)) ...[
              const Divider(),
              SwitchListTile(
                contentPadding: EdgeInsets.zero,
                value: kgdVirtualDisplayInUse(ffi, id),
                onChanged: (v) async {
                  await kgdToggleVirtualDisplayAsRemote(ffi, id, v);
                  setState(() {});
                },
                title: Text(
                    '以虚拟显示器当远端屏（${kgdVirtualDisplayInUse(ffi, id) ? '已开启' : '已关闭'}）'),
                subtitle: const Text('临时在被控端插一块虚拟屏并切过去，连接时不会自动创建'),
              ),
            ],
            const SizedBox(height: 6),
            const Text(
              '实机手柄（Xbox / DualShock / DualSense）通过系统蓝牙配对后即可直通。'
              '手柄事件要能被游戏看到，被控端必须运行带手柄回放的版本：'
              'Windows 需要 KgdDesk/RustDesk 的手柄后端 + ViGEmBus 驱动 + ViGEmClient.dll，'
              'Linux 用内核 uinput，macOS 需带虚拟 HID 权限的签名。'
              '原版 RustDesk 没有这套后端，屏幕手柄和实体手柄都不会有反应。',
              style: TextStyle(fontSize: 11),
            ),
          ],
        ),
      ),
      actions: [
        dialogButton('关闭', onPressed: close, isOutline: true),
      ],
    );
  }, clickMaskDismiss: true, backDismiss: true);
}

String _controllersText() {
  final list = kgdPadControllers;
  if (list.isEmpty) return '未检测到手柄（先在系统设置里配对）';
  final names = list.map((e) => '${e['name'] ?? 'Controller'}').join('、');
  return kgdPhysicalGamepadOn.value ? '已直通：$names' : '已连接：$names';
}

// ---------------------------------------------------------------------------
// 虚拟显示器当远端屏
// ---------------------------------------------------------------------------

/// 虚拟显示器是否正在当远端屏。
///
/// 被控端把「虚拟显示器」的原始分辨率填成 0×0（`kVirtualDisplayResolutionValue`），
/// 所以只要当前显示器的原始分辨率是 0×0，就说明画面来自虚拟屏。
bool kgdVirtualDisplayInUse(FFI ffi, String id) {
  final pi = ffi.ffiModel.pi;
  if (pi.platform != kPeerPlatformWindows) return false;
  return pi.RustDeskVirtualDisplays.isNotEmpty &&
      ffi.ffiModel.isVirtualDisplayResolution;
}

/// 开：插一块虚拟显示器并切过去；关：先切回主屏再拔掉。
Future<void> kgdToggleVirtualDisplayAsRemote(
    FFI ffi, String id, bool on) async {
  final sessionId = ffi.sessionId;
  final pi = ffi.ffiModel.pi;
  if (pi.platform != kPeerPlatformWindows) {
    showToast('虚拟显示器需要 Windows 被控端');
    return;
  }
  if (!pi.isRustDeskIdd && !pi.isAmyuniIdd) {
    showToast('被控端没有安装虚拟显示器驱动');
    return;
  }
  final before = pi.displays.length;
  if (on) {
    await bind.sessionToggleVirtualDisplay(
        sessionId: sessionId, index: pi.isAmyuniIdd ? 0 : 1, on: true);
    // 等被控端把新显示器报到我们这边，再切过去。最多等 6 秒。
    for (var i = 0; i < 30; i++) {
      await Future.delayed(const Duration(milliseconds: 200));
      if (pi.displays.length > before) break;
    }
    if (pi.displays.length <= before) {
      showToast('被控端没有上报新的虚拟显示器');
      return;
    }
    var target = pi.displays.length - 1;
    for (var i = 0; i < pi.displays.length; i++) {
      if (pi.displays[i].isVirtualDisplayResolution) {
        target = i;
        break;
      }
    }
    await bind.sessionSwitchDisplay(
        isDesktop: isDesktop, sessionId: sessionId, value: Int32List.fromList([target]));
  } else {
    // 切回第一块物理屏（index 0 一定存在），再拔掉所有虚拟显示器。
    if (pi.displays.length > 1) {
      await bind.sessionSwitchDisplay(
          isDesktop: isDesktop, sessionId: sessionId, value: Int32List.fromList([0]));
      await Future.delayed(const Duration(milliseconds: 300));
    }
    await bind.sessionToggleVirtualDisplay(
        sessionId: sessionId, index: kAllVirtualDisplay, on: false);
  }
}

// ---------------------------------------------------------------------------
// 虚拟手柄布局
// ---------------------------------------------------------------------------

class KgdPadItem {
  KgdPadItem(
      {required this.key,
      required this.x,
      required this.y,
      required this.size,
      this.label});

  /// 唯一键，用于区分控件类型与持久化合并。
  final String key;
  /// 中心点，0..1（相对画面宽/高）。
  double x;
  double y;
  /// 直径，相对画面短边的比例。
  double size;
  final String? label;

  Map<String, dynamic> toJson() =>
      {'k': key, 'x': x, 'y': y, 's': size};
}

/// 默认布局：左手摇杆 + 十字键，右手摇杆 + ABXY，肩键/扳机贴顶边。
List<KgdPadItem> kgdDefaultLayout() => [
      KgdPadItem(key: 'leftStick', x: 0.15, y: 0.68, size: 0.30),
      KgdPadItem(key: 'dpad', x: 0.15, y: 0.26, size: 0.24),
      KgdPadItem(key: 'rightStick', x: 0.85, y: 0.68, size: 0.30),
      KgdPadItem(key: 'y', x: 0.855, y: 0.24, size: 0.072),
      KgdPadItem(key: 'x', x: 0.775, y: 0.31, size: 0.072),
      KgdPadItem(key: 'b', x: 0.935, y: 0.31, size: 0.072),
      KgdPadItem(key: 'a', x: 0.855, y: 0.38, size: 0.072),
      KgdPadItem(key: 'lt', x: 0.055, y: 0.10, size: 0.082),
      KgdPadItem(key: 'lb', x: 0.14, y: 0.075, size: 0.072),
      KgdPadItem(key: 'rt', x: 0.945, y: 0.10, size: 0.082),
      KgdPadItem(key: 'rb', x: 0.86, y: 0.075, size: 0.072),
      KgdPadItem(key: 'back', x: 0.455, y: 0.075, size: 0.062),
      KgdPadItem(key: 'start', x: 0.545, y: 0.075, size: 0.062),
      KgdPadItem(key: 'steam', x: 0.50, y: 0.17, size: 0.10),
    ];

List<KgdPadItem> kgdLoadLayout() {
  final items = kgdDefaultLayout();
  final raw = bind.mainGetLocalOption(key: kKgdOptionGamepadLayout);
  if (raw.isEmpty) return items;
  try {
    final decoded = jsonDecode(raw) as List;
    final saved = <String, Map<String, dynamic>>{};
    for (final e in decoded) {
      final m = Map<String, dynamic>.from(e as Map);
      saved['${m['k']}'] = m;
    }
    for (final item in items) {
      final m = saved[item.key];
      if (m == null) continue;
      item.x = (m['x'] as num).toDouble().clamp(0.0, 1.0);
      item.y = (m['y'] as num).toDouble().clamp(0.0, 1.0);
      item.size = (m['s'] as num).toDouble().clamp(0.05, 0.6);
    }
  } catch (_) {}
  return items;
}

void kgdSaveLayout(List<KgdPadItem> items) {
  bind.mainSetLocalOption(
      key: kKgdOptionGamepadLayout,
      value: jsonEncode(items.map((e) => e.toJson()).toList()));
}

// ---------------------------------------------------------------------------
// 虚拟手柄本体
// ---------------------------------------------------------------------------

/// 一按下就抢走手势竞技场，让远控画布上的 tap / pan 识别器收不到这次触摸。
///
/// 不这么做的话，点虚拟手柄的 A 键会同时把远控桌面点一下，拖摇杆会同时拖动
/// 远端鼠标——因为画布那层 `RawTouchGestureDetectorRegion` 是祖先，命中测试
/// 里永远在路径上。
class _KgdGreedyRecognizer extends OneSequenceGestureRecognizer {
  @override
  void addAllowedPointer(PointerDownEvent event) {
    startTrackingPointer(event.pointer);
    resolve(GestureDisposition.accepted);
  }

  @override
  void handleEvent(PointerEvent event) {
    if (event is PointerUpEvent || event is PointerCancelEvent) {
      stopTrackingPointer(event.pointer);
    }
  }

  @override
  void didStopTrackingLastPointer(int pointer) {}

  @override
  String get debugDescription => 'kgd greedy';
}

/// 把一块区域从远控手势里隔离出来（内部仍然靠 `Listener` 收原始指针事件）。
Widget _kgdBlockRemoteGestures(Widget child) {
  return RawGestureDetector(
    behavior: HitTestBehavior.opaque,
    gestures: <Type, GestureRecognizerFactory>{
      _KgdGreedyRecognizer:
          GestureRecognizerFactoryWithHandlers<_KgdGreedyRecognizer>(
        () => _KgdGreedyRecognizer(),
        (_) {},
      ),
    },
    child: child,
  );
}

class KgdVirtualGamepad extends StatefulWidget {  const KgdVirtualGamepad({Key? key, required this.sessionId}) : super(key: key);

  final SessionID sessionId;

  @override
  State<KgdVirtualGamepad> createState() => _KgdVirtualGamepadState();
}

class _KgdVirtualGamepadState extends State<KgdVirtualGamepad> {
  List<KgdPadItem> _items = [];
  final Set<String> _pressed = <String>{};

  // 摇杆：每个摇杆单独跟踪一根手指，避免和另一个摇杆/按键互相抢。
  final Map<String, int> _stickPointer = <String, int>{};
  final Map<String, Offset> _stickVec = <String, Offset>{};

  double _editStartX = 0;
  double _editStartY = 0;
  double _editStartSize = 0;

  @override
  void initState() {
    super.initState();
    _items = kgdLoadLayout();
  }

  int _sentLeftX = 0, _sentLeftY = 0, _sentRightX = 0, _sentRightY = 0;

  Future<void> _sendStick(bool left, Offset vec) async {
    final x = (vec.dx * KgdAxis.triggerMax).round().clamp(-32767, 32767);
    final y = (-vec.dy * KgdAxis.triggerMax).round().clamp(-32767, 32767);
    if (left) {
      if ((x - _sentLeftX).abs() > 240) {
        _sentLeftX = x;
        await kgdPadAxis(widget.sessionId, KgdAxis.leftX, x);
      }
      if ((y - _sentLeftY).abs() > 240) {
        _sentLeftY = y;
        await kgdPadAxis(widget.sessionId, KgdAxis.leftY, y);
      }
    } else {
      if ((x - _sentRightX).abs() > 240) {
        _sentRightX = x;
        await kgdPadAxis(widget.sessionId, KgdAxis.rightX, x);
      }
      if ((y - _sentRightY).abs() > 240) {
        _sentRightY = y;
        await kgdPadAxis(widget.sessionId, KgdAxis.rightY, y);
      }
    }
  }

  Future<void> _releaseStick(bool left) async {
    if (left) {
      _sentLeftX = 0;
      _sentLeftY = 0;
      await kgdPadAxis(widget.sessionId, KgdAxis.leftX, 0);
      await kgdPadAxis(widget.sessionId, KgdAxis.leftY, 0);
    } else {
      _sentRightX = 0;
      _sentRightY = 0;
      await kgdPadAxis(widget.sessionId, KgdAxis.rightX, 0);
      await kgdPadAxis(widget.sessionId, KgdAxis.rightY, 0);
    }
  }

  Future<void> _pressKey(String key, int button, bool down) async {
    setState(() {
      if (down) {
        _pressed.add(key);
      } else {
        _pressed.remove(key);
      }
    });
    await kgdPadButton(widget.sessionId, button, down);
  }

  Future<void> _pressTrigger(String key, int button, int axis, bool down) async {
    setState(() {
      if (down) {
        _pressed.add(key);
      } else {
        _pressed.remove(key);
      }
    });
    await kgdPadAxis(
        widget.sessionId, axis, down ? KgdAxis.triggerMax : 0);
    await kgdPadButton(widget.sessionId, button, down);
  }

  @override
  Widget build(BuildContext context) {
    return Obx(() {
      final editing = kgdGamepadEditing.value;
      return LayoutBuilder(builder: (context, constraints) {
        final w = constraints.maxWidth;
        final h = constraints.maxHeight;
        final side = math.min(w, h);
        return Stack(
          children: [
            for (final item in _items)
              Positioned(
                left: item.x * w - item.size * side / 2,
                top: item.y * h - item.size * side / 2,
                width: item.size * side,
                height: item.size * side,
                child: editing ? _buildEditor(item, w, h) : _buildItem(item, side),
              ),
            if (editing) _buildEditBar(),
          ],
        );
      });
    });
  }

  // ---- 编辑态 ----

  Widget _buildEditor(KgdPadItem item, double w, double h) {
    return GestureDetector(
      behavior: HitTestBehavior.opaque,
      onScaleStart: (_) {
        setState(() {
          _editStartX = item.x;
          _editStartY = item.y;
          _editStartSize = item.size;
        });
      },
      onScaleUpdate: (details) {
        setState(() {
          if (details.pointerCount > 1) {
            item.size = (_editStartSize * details.scale).clamp(0.05, 0.6);
          } else {
            item.x = (_editStartX + details.focalPointDelta.dx / w * 1).clamp(
                0.0, 1.0);
            item.y = (_editStartY + details.focalPointDelta.dy / h * 1).clamp(
                0.0, 1.0);
            // 每帧累加，避免用绝对坐标造成跳动。
            _editStartX = item.x;
            _editStartY = item.y;
          }
        });
      },
      onScaleEnd: (_) {
        kgdSaveLayout(_items);
      },
      child: Container(
        decoration: BoxDecoration(
          color: Colors.black.withOpacity(0.35),
          shape: BoxShape.circle,
          border: Border.all(color: Colors.white70, width: 1.5),
        ),
        alignment: Alignment.center,
        child: Text(
          _labelOf(item),
          style: const TextStyle(color: Colors.white, fontSize: 11),
          textAlign: TextAlign.center,
        ),
      ),
    );
  }

  Widget _buildEditBar() {
    return Positioned(
      left: 0,
      right: 0,
      bottom: 8,
      child: Center(
        child: Container(
          padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 6),
          decoration: BoxDecoration(
            color: Colors.black.withOpacity(0.7),
            borderRadius: BorderRadius.circular(20),
          ),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              const Text('拖动摆位置，双指缩放改大小',
                  style: TextStyle(color: Colors.white, fontSize: 12)),
              const SizedBox(width: 12),
              TextButton(
                onPressed: () => setState(() {
                  _items = kgdDefaultLayout();
                  kgdSaveLayout(_items);
                }),
                child: const Text('恢复默认'),
              ),
              TextButton(
                onPressed: () {
                  kgdSaveLayout(_items);
                  kgdGamepadEditing.value = false;
                },
                child: const Text('完成'),
              ),
            ],
          ),
        ),
      ),
    );
  }

  String _labelOf(KgdPadItem item) {
    switch (item.key) {
      case 'leftStick':
        return '左摇杆';
      case 'rightStick':
        return '右摇杆';
      case 'dpad':
        return '十字键';
      case 'lt':
        return 'LT';
      case 'rt':
        return 'RT';
      case 'lb':
        return 'LB';
      case 'rb':
        return 'RB';
      case 'back':
        return '返回';
      case 'start':
        return '菜单';
      case 'steam':
        return 'STEAM';
      default:
        return item.key.toUpperCase();
    }
  }

  // ---- 使用态 ----

  Widget _buildItem(KgdPadItem item, double side) {
    switch (item.key) {
      case 'leftStick':
        return _buildStick(item.key, true, side);
      case 'rightStick':
        return _buildStick(item.key, false, side);
      case 'dpad':
        return _buildDpad(item, side);
      case 'lt':
        return _buildRoundButton(item.key, 'LT', KgdBtn.lt,
            triggerAxis: KgdAxis.leftTrigger);
      case 'rt':
        return _buildRoundButton(item.key, 'RT', KgdBtn.rt,
            triggerAxis: KgdAxis.rightTrigger);
      case 'lb':
        return _buildRoundButton(item.key, 'LB', KgdBtn.lb);
      case 'rb':
        return _buildRoundButton(item.key, 'RB', KgdBtn.rb);
      case 'back':
        return _buildRoundButton(item.key, '⏮', KgdBtn.back);
      case 'start':
        return _buildRoundButton(item.key, '≡', KgdBtn.start);
      case 'steam':
        return _buildSteamButton();
      default:
        final button = {
              'a': KgdBtn.a,
              'b': KgdBtn.b,
              'x': KgdBtn.x,
              'y': KgdBtn.y,
            }[item.key] ??
            KgdBtn.a;
        return _buildRoundButton(item.key, item.key.toUpperCase(), button);
    }
  }

  Widget _buildRoundButton(String key, String label, int button,
      {int? triggerAxis}) {
    final down = _pressed.contains(key);
    return _kgdBlockRemoteGestures(Listener(
      behavior: HitTestBehavior.opaque,
      onPointerDown: (_) {
        if (triggerAxis != null) {
          _pressTrigger(key, button, triggerAxis, true);
        } else {
          _pressKey(key, button, true);
        }
      },
      onPointerUp: (_) {
        if (triggerAxis != null) {
          _pressTrigger(key, button, triggerAxis, false);
        } else {
          _pressKey(key, button, false);
        }
      },
      onPointerCancel: (_) {
        if (triggerAxis != null) {
          _pressTrigger(key, button, triggerAxis, false);
        } else {
          _pressKey(key, button, false);
        }
      },
      child: Container(
        decoration: BoxDecoration(
          color: (down ? MyTheme.accent : Colors.white).withOpacity(
              down ? 0.55 : 0.22),
          shape: BoxShape.circle,
          border: Border.all(
              color: Colors.white.withOpacity(0.65),
              width: down ? 2.5 : 1.2),
        ),
        alignment: Alignment.center,
        child: Text(
          label,
          style: TextStyle(
            color: Colors.white,
            fontWeight: FontWeight.bold,
            fontSize: 13,
          ),
        ),
      ),
    ));
  }

  Widget _buildSteamButton() {
    return _kgdBlockRemoteGestures(Listener(
      behavior: HitTestBehavior.opaque,
      onPointerDown: (_) {
        setState(() => _pressed.add('steam'));
      },
      onPointerUp: (_) {
        setState(() => _pressed.remove('steam'));
        kgdOpenSteamBigPicture(gFFI, widget.sessionId);
      },
      onPointerCancel: (_) => setState(() => _pressed.remove('steam')),
      child: Container(
        decoration: BoxDecoration(
          color: Colors.black.withOpacity(
              _pressed.contains('steam') ? 0.6 : 0.42),
          shape: BoxShape.circle,
          border: Border.all(color: Colors.white54, width: 1.2),
        ),
        alignment: Alignment.center,
        child: const Text('STEAM',
            style: TextStyle(
                color: Colors.white,
                fontSize: 10,
                fontWeight: FontWeight.bold)),
      ),
    ));
  }

  Widget _buildStick(String key, bool left, double side) {
    final radius = side * _itemSize(key) / 2;
    final knobRadius = radius * 0.42;
    final travel = radius - knobRadius;
    final vec = _stickVec[key] ?? Offset.zero;
    return _kgdBlockRemoteGestures(Listener(
      behavior: HitTestBehavior.opaque,
      onPointerDown: (e) {
        _stickPointer[key] = e.pointer;
        _updateStick(key, left, e.localPosition, radius, travel);
      },
      onPointerMove: (e) {
        if (_stickPointer[key] != e.pointer) return;
        _updateStick(key, left, e.localPosition, radius, travel);
      },
      onPointerUp: (e) {
        if (_stickPointer[key] != e.pointer) return;
        _stickPointer.remove(key);
        setState(() => _stickVec[key] = Offset.zero);
        _releaseStick(left);
      },
      onPointerCancel: (e) {
        if (_stickPointer[key] != e.pointer) return;
        _stickPointer.remove(key);
        setState(() => _stickVec[key] = Offset.zero);
        _releaseStick(left);
      },
      child: Stack(
        alignment: Alignment.center,
        children: [
          Container(
            decoration: BoxDecoration(
              shape: BoxShape.circle,
              color: Colors.white.withOpacity(0.12),
              border: Border.all(color: Colors.white24, width: 1.2),
            ),
          ),
          if (_pressedStick(key))
            Positioned(
              left: radius + vec.dx * travel - knobRadius,
              top: radius + vec.dy * travel - knobRadius,
              width: knobRadius * 2,
              height: knobRadius * 2,
              child: Container(
                decoration: BoxDecoration(
                  shape: BoxShape.circle,
                  color: MyTheme.accent.withOpacity(0.75),
                  border: Border.all(color: Colors.white, width: 1.5),
                ),
              ),
            )
          else
            Positioned(
              left: radius - knobRadius,
              top: radius - knobRadius,
              width: knobRadius * 2,
              height: knobRadius * 2,
              child: Container(
                decoration: BoxDecoration(
                  shape: BoxShape.circle,
                  color: Colors.white.withOpacity(0.32),
                  border: Border.all(color: Colors.white54, width: 1.2),
                ),
              ),
            ),
        ],
      ),
    ));
  }

  bool _pressedStick(String key) {
    final v = _stickVec[key];
    return v != null && v != Offset.zero;
  }

  double _itemSize(String key) {
    for (final item in _items) {
      if (item.key == key) return item.size;
    }
    return 0.3;
  }

  void _updateStick(
      String key, bool left, Offset local, double radius, double travel) {
    final center = Offset(radius, radius);
    var delta = local - center;
    final dist = delta.distance;
    if (dist > travel) {
      delta = delta / dist * travel;
    }
    final vec = travel <= 0 ? Offset.zero : delta / travel;
    setState(() => _stickVec[key] = vec);
    _sendStick(left, vec);
  }

  Widget _buildDpad(KgdPadItem item, double side) {
    // 十字键用 4 个扇形近似：上/下/左/右各占一块。
    Widget arrow(String key, int button, IconData icon, Alignment align) {
      final down = _pressed.contains(key);
      return Align(
        alignment: align,
        child: _kgdBlockRemoteGestures(Listener(
          behavior: HitTestBehavior.opaque,
          onPointerDown: (_) => _pressKey(key, button, true),
          onPointerUp: (_) => _pressKey(key, button, false),
          onPointerCancel: (_) => _pressKey(key, button, false),
          child: Container(
            width: side * item.size * 0.44,
            height: side * item.size * 0.44,
            decoration: BoxDecoration(
              color: (down ? MyTheme.accent : Colors.white)
                  .withOpacity(down ? 0.5 : 0.18),
              borderRadius: BorderRadius.circular(side * item.size * 0.1),
              border: Border.all(color: Colors.white54, width: 1),
            ),
            child: Icon(icon, color: Colors.white, size: side * item.size * 0.18),
          ),
        )),
      );
    }

    return Stack(
      children: [
        arrow('up', KgdBtn.dpadUp, Icons.keyboard_arrow_up, Alignment.topCenter),
        arrow('down', KgdBtn.dpadDown, Icons.keyboard_arrow_down,
            Alignment.bottomCenter),
        arrow('left', KgdBtn.dpadLeft, Icons.keyboard_arrow_left,
            Alignment.centerLeft),
        arrow('right', KgdBtn.dpadRight, Icons.keyboard_arrow_right,
            Alignment.centerRight),
      ],
    );
  }
}

import 'package:debounce_throttle/debounce_throttle.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_hbb/common.dart';
import 'package:flutter_hbb/consts.dart';
import 'package:flutter_hbb/models/platform_model.dart';
import 'package:get/get.dart';

// 帧率预设档位：30 / 60 / 90 / 114 / 120
const List<double> kFpsPresetValues = [30, 60, 90, 114, 120];

customImageQualityWidget(
    {required double initQuality,
    required double initFps,
    required Function(double)? setQuality,
    required Function(double)? setFps,
    required bool showFps,
    required bool showMoreQuality}) {
  if (initQuality < kMinQuality ||
      initQuality > (showMoreQuality ? kMaxMoreQuality : kMaxQuality)) {
    initQuality = kDefaultQuality;
  }
  if (initFps < kMinFps || initFps > kMaxFps) {
    initFps = kDefaultFps;
  }
  return _ImageQualityPanel(
    initQuality: initQuality,
    initFps: initFps,
    setQuality: setQuality,
    setFps: setFps,
    showFps: showFps,
    showMoreQuality: showMoreQuality,
  );
}

class _ImageQualityPanel extends StatefulWidget {
  final double initQuality;
  final double initFps;
  final Function(double)? setQuality;
  final Function(double)? setFps;
  final bool showFps;
  final bool showMoreQuality;

  const _ImageQualityPanel({
    Key? key,
    required this.initQuality,
    required this.initFps,
    required this.setQuality,
    required this.setFps,
    required this.showFps,
    required this.showMoreQuality,
  }) : super(key: key);

  @override
  State<_ImageQualityPanel> createState() => _ImageQualityPanelState();
}

class _ImageQualityPanelState extends State<_ImageQualityPanel> {
  late final RxDouble qualityValue = widget.initQuality.obs;
  late final RxDouble fpsValue = widget.initFps.obs;
  late final RxBool moreQualityChecked =
      (widget.initQuality > kMaxQuality).obs;
  late final RxBool isCustomFps =
      (!kFpsPresetValues.contains(widget.initFps)).obs;
  late final TextEditingController _fpsController =
      TextEditingController(text: widget.initFps.round().toString());

  late final Debouncer<double> debouncerQuality = Debouncer<double>(
    Duration(milliseconds: 1000),
    onChanged: widget.setQuality,
    initialValue: widget.initQuality,
  );
  late final Debouncer<double> debouncerFps = Debouncer<double>(
    Duration(milliseconds: 1000),
    onChanged: widget.setFps,
    initialValue: widget.initFps,
  );

  @override
  void dispose() {
    _fpsController.dispose();
    super.dispose();
  }

  void onMoreChanged(bool? value) {
    if (value == null) return;
    moreQualityChecked.value = value;
    if (!value && qualityValue.value > 100) {
      qualityValue.value = 100;
    }
    debouncerQuality.value = qualityValue.value;
  }

  void _applyFps(double value) {
    final v = value.clamp(kMinFps, kMaxFps).toDouble();
    fpsValue.value = v;
    if (_fpsController.text != v.round().toString()) {
      _fpsController.text = v.round().toString();
    }
    debouncerFps.value = v;
  }

  void _onPresetSelected(double preset) {
    isCustomFps.value = false;
    _applyFps(preset);
  }

  void _onCustomSelected() {
    isCustomFps.value = true;
    final current = double.tryParse(_fpsController.text);
    if (current != null) {
      _applyFps(current);
    }
  }

  void _onCustomChanged(String text) {
    final v = double.tryParse(text);
    if (v == null) return;
    final clamped = v.clamp(kMinFps, kMaxFps).toDouble();
    fpsValue.value = clamped;
    debouncerFps.value = clamped;
  }

  Widget _qualityRow() {
    return Obx(() => Row(
          children: [
            Expanded(
              flex: 3,
              child: Slider(
                value: qualityValue.value,
                min: kMinQuality,
                max: moreQualityChecked.value ? kMaxMoreQuality : kMaxQuality,
                divisions: moreQualityChecked.value
                    ? ((kMaxMoreQuality - kMinQuality) / 10).round()
                    : ((kMaxQuality - kMinQuality) / 5).round(),
                onChanged: widget.setQuality == null
                    ? null
                    : (double value) async {
                        qualityValue.value = value;
                        debouncerQuality.value = value;
                      },
              ),
            ),
            Expanded(
                flex: 1,
                child: Text(
                  '${qualityValue.value.round()}%',
                  style: const TextStyle(fontSize: 15),
                )),
            Expanded(
                flex: isMobile ? 2 : 1,
                child: Text(
                  translate('Bitrate'),
                  style: const TextStyle(fontSize: 15),
                )),
            // mobile doesn't have enough space
            if (widget.showMoreQuality && !isMobile)
              Expanded(
                  flex: 1,
                  child: Row(
                    children: [
                      Checkbox(
                        value: moreQualityChecked.value,
                        onChanged: onMoreChanged,
                      ),
                      Expanded(
                        child: Text(translate('More')),
                      )
                    ],
                  ))
          ],
        ));
  }

  Widget _moreQualityMobileRow() {
    return Obx(() => Row(
          children: [
            Expanded(
              child: Align(
                alignment: Alignment.centerRight,
                child: Checkbox(
                  value: moreQualityChecked.value,
                  onChanged: onMoreChanged,
                ),
              ),
            ),
            Expanded(
              child: Text(translate('More')),
            )
          ],
        ));
  }

  Widget _fpsSelector() {
    final enabled = widget.setFps != null;
    return Obx(() => Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              children: [
                Text(
                  '${translate('FPS')}',
                  style: const TextStyle(fontSize: 15),
                ),
                const SizedBox(width: 8),
                Text(
                  '${fpsValue.value.round()}',
                  style: TextStyle(
                      fontSize: 15,
                      fontWeight: FontWeight.w600,
                      color: Theme.of(context).colorScheme.primary),
                ),
              ],
            ),
            const SizedBox(height: 8),
            Wrap(
              spacing: 6,
              runSpacing: 6,
              children: [
                for (final preset in kFpsPresetValues)
                  ChoiceChip(
                    label: Text('${preset.toInt()}'),
                    selected: !isCustomFps.value &&
                        fpsValue.value.round() == preset.toInt(),
                    onSelected:
                        enabled ? (_) => _onPresetSelected(preset) : null,
                  ),
                ChoiceChip(
                  label: Text(translate('Custom')),
                  selected: isCustomFps.value,
                  onSelected: enabled ? (_) => _onCustomSelected() : null,
                ),
              ],
            ),
            if (isCustomFps.value)
              Padding(
                padding: const EdgeInsets.only(top: 8),
                child: Row(
                  children: [
                    SizedBox(
                      width: 90,
                      child: TextField(
                        controller: _fpsController,
                        enabled: enabled,
                        keyboardType: TextInputType.number,
                        inputFormatters: <TextInputFormatter>[
                          FilteringTextInputFormatter.digitsOnly,
                          LengthLimitingTextInputFormatter(3),
                        ],
                        decoration: InputDecoration(
                          isDense: true,
                          labelText: translate('Custom'),
                          border: const OutlineInputBorder(),
                        ),
                        onChanged: _onCustomChanged,
                      ),
                    ),
                    const SizedBox(width: 8),
                    Text(translate('FPS'),
                        style: const TextStyle(fontSize: 13)),
                    const SizedBox(width: 8),
                    Text(
                      '${kMinFps.toInt()} - ${kMaxFps.toInt()}',
                      style: TextStyle(
                          fontSize: 12,
                          color: Theme.of(context).hintColor),
                    ),
                  ],
                ),
              ),
          ],
        ));
  }

  @override
  Widget build(BuildContext context) {
    return Column(
      children: [
        _qualityRow(),
        if (widget.showMoreQuality && isMobile) _moreQualityMobileRow(),
        if (widget.showFps) ...[
          const SizedBox(height: 8),
          _fpsSelector(),
        ],
      ],
    );
  }
}

customImageQualitySetting() {
  final qualityKey = 'custom_image_quality';
  final fpsKey = 'custom-fps';

  final initQuality =
      (double.tryParse(bind.mainGetUserDefaultOption(key: qualityKey)) ??
          kDefaultQuality);
  final isQuanlityFixed = isOptionFixed(qualityKey);
  final initFps =
      (double.tryParse(bind.mainGetUserDefaultOption(key: fpsKey)) ??
          kDefaultFps);
  final isFpsFixed = isOptionFixed(fpsKey);

  return customImageQualityWidget(
      initQuality: initQuality,
      initFps: initFps,
      setQuality: isQuanlityFixed
          ? null
          : (v) {
              bind.mainSetUserDefaultOption(
                  key: qualityKey, value: v.toString());
            },
      setFps: isFpsFixed
          ? null
          : (v) {
              bind.mainSetUserDefaultOption(key: fpsKey, value: v.toString());
            },
      showFps: true,
      showMoreQuality: true);
}

List<Widget> ServerConfigImportExportWidgets(
  List<TextEditingController> controllers,
  List<RxString> errMsgs,
) {
  import() {
    Clipboard.getData(Clipboard.kTextPlain).then((value) {
      importConfig(controllers, errMsgs, value?.text);
    });
  }

  export() {
    final text = ServerConfig(
            idServer: controllers[0].text.trim(),
            relayServer: controllers[1].text.trim(),
            apiServer: controllers[2].text.trim(),
            key: controllers[3].text.trim())
        .encode();
    debugPrint("ServerConfig export: $text");
    Clipboard.setData(ClipboardData(text: text));
    showToast(translate('Export server configuration successfully'));
  }

  return [
    Tooltip(
      message: translate('Import server config'),
      child: IconButton(
          icon: Icon(Icons.paste, color: Colors.grey), onPressed: import),
    ),
    Tooltip(
        message: translate('Export Server Config'),
        child: IconButton(
            icon: Icon(Icons.copy, color: Colors.grey), onPressed: export))
  ];
}

List<(String, String)> otherDefaultSettings() {
  List<(String, String)> v = [
    ('View Mode', kOptionViewOnly),
    if ((isDesktop || isWebDesktop))
      ('show_monitors_tip', kKeyShowMonitorsToolbar),
    if ((isDesktop || isWebDesktop))
      ('Collapse toolbar', kOptionCollapseToolbar),
    ('Show remote cursor', kOptionShowRemoteCursor),
    ('Follow remote cursor', kOptionFollowRemoteCursor),
    ('Follow remote window focus', kOptionFollowRemoteWindow),
    if ((isDesktop || isWebDesktop)) ('Zoom cursor', kOptionZoomCursor),
    ('Show quality monitor', kOptionShowQualityMonitor),
    ('Mute', kOptionDisableAudio),
    if (isDesktop) ('Enable file copy and paste', kOptionEnableFileCopyPaste),
    ('Disable clipboard', kOptionDisableClipboard),
    ('Lock after session end', kOptionLockAfterSessionEnd),
    ('Privacy mode', kOptionPrivacyMode),
    ('True color (4:4:4)', kOptionI444),
    ('Reverse mouse wheel', kKeyReverseMouseWheel),
    ('swap-left-right-mouse', kOptionSwapLeftRightMouse),
    if (isDesktop)
      (
        'Show displays as individual windows',
        kKeyShowDisplaysAsIndividualWindows
      ),
    if (isDesktop)
      (
        'Use all my displays for the remote session',
        kKeyUseAllMyDisplaysForTheRemoteSession
      ),
    ('Keep terminal sessions on disconnect', kOptionTerminalPersistent),
    (
      'Allow terminal apps to copy to clipboard',
      kOptionAllowTerminalClipboardWrite
    ),
  ];

  return v;
}

String getOtherDefaultSettingOption(String key) {
  if (key == kOptionAllowTerminalClipboardWrite) {
    return bind.mainGetLocalOption(key: key);
  }
  return bind.mainGetUserDefaultOption(key: key);
}

Future<void> setOtherDefaultSettingOption(String key, String value) {
  if (key == kOptionAllowTerminalClipboardWrite) {
    return bind.mainSetLocalOption(
      key: key,
      value: value == kTerminalClipboardWriteAllowed
          ? kTerminalClipboardWriteAllowed
          : kTerminalClipboardWriteDenied,
    );
  }
  return bind.mainSetUserDefaultOption(key: key, value: value);
}

bool isOtherDefaultSettingReadOnly(String key) =>
    isOptionFixed(key) ||
    (key == kOptionAllowTerminalClipboardWrite && bind.isDisableSettings());

class TrackpadSpeedWidget extends StatefulWidget {
  final SimpleWrapper<int> value;
  // If null, no debouncer will be applied.
  final Function(int)? onDebouncer;
  final ValueChanged<String>? onTextChanged;
  // IME actions call TextField.onSubmitted without reaching the dialog's
  // raw Enter handler, so the dialog needs a separate submission callback.
  final ValueChanged<String>? onTextSubmitted;

  TrackpadSpeedWidget({
    Key? key,
    required this.value,
    this.onDebouncer,
    this.onTextChanged,
    this.onTextSubmitted,
  });

  @override
  TrackpadSpeedWidgetState createState() => TrackpadSpeedWidgetState();
}

class TrackpadSpeedWidgetState extends State<TrackpadSpeedWidget> {
  final TextEditingController _controller = TextEditingController();
  late final Debouncer<int> debouncerSpeed;

  set value(int v) => widget.value.value = v;
  int get value => widget.value.value;

  void updateValue(int newValue) {
    setState(() {
      value = newValue.clamp(kMinTrackpadSpeed, kMaxTrackpadSpeed);
      // Scale the trackpad speed value to a percentage for display purposes.
      _controller.text = value.toString();
      if (widget.onDebouncer != null) {
        debouncerSpeed.setValue(value);
      }
    });
    widget.onTextChanged?.call(_controller.text);
  }

  void updateTextValue(String text) {
    widget.onTextChanged?.call(text);
    final newValue = int.tryParse(text);
    if (newValue == null ||
        newValue < kMinTrackpadSpeed ||
        newValue > kMaxTrackpadSpeed) {
      return;
    }
    setState(() => value = newValue);
  }

  void submitTextValue(String text) {
    final onTextSubmitted = widget.onTextSubmitted;
    if (onTextSubmitted != null) {
      onTextSubmitted(text);
      return;
    }
    if (widget.onTextChanged != null) {
      return;
    }
    final newValue = int.tryParse(text);
    if (newValue == null) {
      return;
    }
    updateValue(newValue);
  }

  @override
  void initState() {
    super.initState();
    debouncerSpeed = Debouncer<int>(
      Duration(milliseconds: 1000),
      onChanged: widget.onDebouncer,
      initialValue: widget.value.value,
    );
  }

  @override
  Widget build(BuildContext context) {
    if (_controller.text.isEmpty) {
      _controller.text = value.toString();
    }
    return Row(
      children: [
        Expanded(
          flex: 3,
          child: Slider(
            value: value.toDouble(),
            min: kMinTrackpadSpeed.toDouble(),
            max: kMaxTrackpadSpeed.toDouble(),
            divisions: ((kMaxTrackpadSpeed - kMinTrackpadSpeed) / 10).round(),
            onChanged: (double v) => updateValue(v.round()),
          ),
        ),
        Expanded(
            flex: 1,
            child: Row(
              children: [
                SizedBox(
                  width: 56,
                  child: TextField(
                    controller: _controller,
                    keyboardType: TextInputType.number,
                    textAlign: TextAlign.center,
                    onChanged: updateTextValue,
                    onSubmitted: submitTextValue,
                    style: const TextStyle(fontSize: 13),
                    decoration: InputDecoration(
                      contentPadding:
                          EdgeInsets.symmetric(vertical: 8.0, horizontal: 12.0),
                    ),
                  ),
                ).marginOnly(right: 8.0),
                Text(
                  '%',
                  style: const TextStyle(fontSize: 15),
                )
              ],
            )),
      ],
    );
  }
}

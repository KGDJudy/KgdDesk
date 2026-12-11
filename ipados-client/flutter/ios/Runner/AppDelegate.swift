import UIKit
import Flutter
import AVFoundation
import GameController

// MARK: - Rust 手柄通道
//
// 实体手柄的按键/轴通过 C ABI 直接推给 Rust（`src/ffi_gamepad_ios.rs`），
// 由 Rust 包成远控协议的 `GamepadEvent` 发给被控端。Rust 侧只有在
// 「物理手柄直通」开关打开（`session_start_gamepad_capture`）时才转发，
// 关掉时这些调用是空操作，所以这里不需要再判断一次。
//
// 编号与 `src/gamepad_ids.rs` 保持一致：按键 0..=18，轴 0..=5，
// 摇杆 -32767..=32767（负值向左/上），扳机 0..=32767。
@_silgen_name("kgd_gamepad_button")
private func kgdGamepadButton(_ id: UInt32, _ index: UInt32, _ pressed: UInt32) -> UInt32

@_silgen_name("kgd_gamepad_axis")
private func kgdGamepadAxis(_ id: UInt32, _ index: UInt32, _ value: Int32) -> UInt32

@_silgen_name("kgd_gamepad_reset")
private func kgdGamepadReset(_ id: UInt32)

@_silgen_name("kgd_gamepad_active")
private func kgdGamepadActive() -> UInt32

private enum KgdButton {
  static let a: UInt32 = 0
  static let b: UInt32 = 1
  static let x: UInt32 = 2
  static let y: UInt32 = 3
  static let lb: UInt32 = 4
  static let rb: UInt32 = 5
  static let back: UInt32 = 6
  static let start: UInt32 = 7
  static let guide: UInt32 = 8
  static let l3: UInt32 = 9
  static let r3: UInt32 = 10
  static let dpadUp: UInt32 = 11
  static let dpadDown: UInt32 = 12
  static let dpadLeft: UInt32 = 13
  static let dpadRight: UInt32 = 14
  static let lt: UInt32 = 17
  static let rt: UInt32 = 18
}

private enum KgdAxis {
  static let leftX: UInt32 = 0
  static let leftY: UInt32 = 1
  static let rightX: UInt32 = 2
  static let rightY: UInt32 = 3
  static let leftTrigger: UInt32 = 4
  static let rightTrigger: UInt32 = 5
}

/// 采集系统 GameController，按 `gamepad_ids` 的编号转发给 Rust。
///
/// 只处理 `extendedGamepad`（Xbox / DualShock / DualSense / MFi 全尺寸手柄）以及
/// `microGamepad`（Apple TV 遥控器样式，这里只取十字键与 A 键）。手柄的配对由系统
/// 负责（设置 → 蓝牙），这里不做无线搜索。
final class KgdGamepadBridge {
  static let shared = KgdGamepadBridge()

  private var channel: FlutterMethodChannel?
  private var ids: [ObjectIdentifier: UInt32] = [:]
  private var started = false

  private init() {}

  /// 手柄编号：屏幕虚拟手柄固定 0，实体手柄从 1 开始，保证两端各自独立的虚拟手柄。
  private func id(for controller: GCController) -> UInt32 {
    let key = ObjectIdentifier(controller)
    if let id = ids[key] { return id }
    let used = Set(ids.values)
    var candidate: UInt32 = 1
    while used.contains(candidate) { candidate += 1 }
    ids[key] = candidate
    return candidate
  }

  func start(with controller: FlutterViewController) {
    guard !started else { return }
    started = true
    let channel = FlutterMethodChannel(
      name: "kgd/gamepad", binaryMessenger: controller.binaryMessenger)
    self.channel = channel

    channel.setMethodCallHandler { [weak self] call, result in
      guard let self = self else {
        result(FlutterMethodNotImplemented)
        return
      }
      switch call.method {
      case "getControllers":
        result(self.snapshot())
      default:
        result(FlutterMethodNotImplemented)
      }
    }

    NotificationCenter.default.addObserver(
      self, selector: #selector(controllerConnected(_:)),
      name: .GCControllerDidConnect, object: nil)
    NotificationCenter.default.addObserver(
      self, selector: #selector(controllerDisconnected(_:)),
      name: .GCControllerDidDisconnect, object: nil)

    for controller in GCController.controllers() {
      attach(controller)
    }
    // 一开始就插着的手柄，把现有列表同步给 Dart。
    notifyControllers()
  }

  private func snapshot() -> [[String: Any]] {
    GCController.controllers().map { controller in
      [
        "index": Int(id(for: controller)),
        "name": controller.vendorName ?? "Controller",
        "category": controller.productCategory,
        "extended": controller.extendedGamepad != nil,
      ]
    }
  }

  private func notifyControllers() {
    guard let channel = channel else { return }
    channel.invokeMethod("controllersChanged", arguments: snapshot())
  }

  @objc private func controllerConnected(_ note: Notification) {
    guard let controller = note.object as? GCController else { return }
    attach(controller)
    notifyControllers()
  }

  @objc private func controllerDisconnected(_ note: Notification) {
    guard let controller = note.object as? GCController else { return }
    // 手柄拔掉的瞬间可能还按着键，先把该手柄的所有键松开，否则远端会一直按着。
    if let id = ids[ObjectIdentifier(controller)] {
      kgdGamepadReset(id)
    }
    ids.removeValue(forKey: ObjectIdentifier(controller))
    controller.extendedGamepad?.valueChangedHandler = nil
    controller.microGamepad?.valueChangedHandler = nil
    notifyControllers()
  }

  private func attach(_ controller: GCController) {
    let id = id(for: controller)
    if let pad = controller.extendedGamepad {
      pad.valueChangedHandler = { pad, element in
        // 直通开关没开时 Rust 也会丢弃，这里提前返回只是省掉跨语言调用。
        guard kgdGamepadActive() != 0 else { return }
        KgdGamepadBridge.dispatch(pad: pad, element: element, id: id)
      }
    }
    if let pad = controller.microGamepad {
      pad.valueChangedHandler = { pad, element in
        guard kgdGamepadActive() != 0 else { return }
        KgdGamepadBridge.dispatchMicro(pad: pad, element: element, id: id)
      }
    }
  }

  /// 把一次 `GCExtendedGamepad` 变更翻译成远控协议事件。
  private static func dispatch(pad: GCExtendedGamepad, element: GCControllerElement, id: UInt32) {
    func press(_ button: GCControllerButtonInput?, _ index: UInt32) -> Bool {
      guard let button = button, element === button else { return false }
      _ = kgdGamepadButton(id, index, button.isPressed ? 1 : 0)
      return true
    }
    func axis(_ input: GCControllerAxisInput?, _ index: UInt32) -> Bool {
      guard let input = input, element === input else { return false }
      let clamped = max(-1.0, min(1.0, input.value))
      _ = kgdGamepadAxis(id, index, Int32(clamped * 32767))
      return true
    }
    /// 扳机同时上报轴（模拟量）和按键（数字量），有些游戏只认其中一种。
    func trigger(_ input: GCControllerButtonInput?, _ buttonIndex: UInt32, _ axisIndex: UInt32)
      -> Bool
    {
      guard let input = input, element === input else { return false }
      let clamped = max(0.0, min(1.0, input.value))
      _ = kgdGamepadAxis(id, axisIndex, Int32(clamped * 32767))
      _ = kgdGamepadButton(id, buttonIndex, input.isPressed ? 1 : 0)
      return true
    }

    if press(pad.buttonA, KgdButton.a) { return }
    if press(pad.buttonB, KgdButton.b) { return }
    if press(pad.buttonX, KgdButton.x) { return }
    if press(pad.buttonY, KgdButton.y) { return }
    if press(pad.leftShoulder, KgdButton.lb) { return }
    if press(pad.rightShoulder, KgdButton.rb) { return }
    if trigger(pad.leftTrigger, KgdButton.lt, KgdAxis.leftTrigger) { return }
    if trigger(pad.rightTrigger, KgdButton.rt, KgdAxis.rightTrigger) { return }
    if press(pad.buttonMenu, KgdButton.back) { return }
    if press(pad.buttonOptions, KgdButton.start) { return }
    if press(pad.dpad.up, KgdButton.dpadUp) { return }
    if press(pad.dpad.down, KgdButton.dpadDown) { return }
    if press(pad.dpad.left, KgdButton.dpadLeft) { return }
    if press(pad.dpad.right, KgdButton.dpadRight) { return }
    if axis(pad.leftThumbstick.xAxis, KgdAxis.leftX) { return }
    if axis(pad.leftThumbstick.yAxis, KgdAxis.leftY) { return }
    if axis(pad.rightThumbstick.xAxis, KgdAxis.rightX) { return }
    if axis(pad.rightThumbstick.yAxis, KgdAxis.rightY) { return }
  }

  /// Apple TV 风格遥控器：只有十字键 + 播放/暂停，映射成同样的编号即可。
  private static func dispatchMicro(pad: GCMicroGamepad, element: GCControllerElement, id: UInt32) {
    func press(_ button: GCControllerButtonInput?, _ index: UInt32) -> Bool {
      guard let button = button, element === button else { return false }
      _ = kgdGamepadButton(id, index, button.isPressed ? 1 : 0)
      return true
    }
    if press(pad.buttonA, KgdButton.a) { return }
    if press(pad.buttonX, KgdButton.b) { return }
    if press(pad.dpad.up, KgdButton.dpadUp) { return }
    if press(pad.dpad.down, KgdButton.dpadDown) { return }
    if press(pad.dpad.left, KgdButton.dpadLeft) { return }
    if press(pad.dpad.right, KgdButton.dpadRight) { return }
    if element === pad.dpad.xAxis {
      _ = kgdGamepadAxis(id, KgdAxis.leftX, Int32(max(-1.0, min(1.0, pad.dpad.xAxis.value)) * 32767))
      return
    }
    if element === pad.dpad.yAxis {
      _ = kgdGamepadAxis(id, KgdAxis.leftY, Int32(max(-1.0, min(1.0, pad.dpad.yAxis.value)) * 32767))
      return
    }
  }
}

/// 日志导出：把沙盒里的文件交给系统「存储到文件」面板，由用户自己选保存位置。
///
/// iOS 没有桌面端那种「另存为」对话框，能做的是 `UIDocumentPickerViewController`
/// 的导出模式（iOS 14+）：用户选目录、点「存储」，系统负责拷贝并授予访问权限，
/// App 不需要额外权限，也不会碰到用户别的文件。
final class KgdFileBridge: NSObject, UIDocumentPickerDelegate {
  static let shared = KgdFileBridge()

  private var channel: FlutterMethodChannel?
  /// 面板是模态的，同一时间只允许一个导出请求在等结果。
  private var pending: FlutterResult?

  private override init() {
    super.init()
  }

  func start(with controller: FlutterViewController) {
    guard channel == nil else { return }
    let ch = FlutterMethodChannel(
      name: "kgd/files", binaryMessenger: controller.binaryMessenger)
    channel = ch
    ch.setMethodCallHandler { [weak self] call, result in
      guard let self = self else {
        result(FlutterMethodNotImplemented)
        return
      }
      switch call.method {
      case "exportFile":
        guard let args = call.arguments as? [String: Any],
          let path = args["path"] as? String
        else {
          result(FlutterError(code: "bad-args", message: "缺少 path", details: nil))
          return
        }
        self.export(path: path, result: result)
      default:
        result(FlutterMethodNotImplemented)
      }
    }
  }

  private func export(path: String, result: @escaping FlutterResult) {
    let url = URL(fileURLWithPath: path)
    guard FileManager.default.fileExists(atPath: url.path) else {
      result(FlutterError(code: "missing", message: "导出文件不存在", details: path))
      return
    }
    guard pending == nil else {
      result(FlutterError(code: "busy", message: "上一个导出面板还没关闭", details: nil))
      return
    }
    guard let window = UIApplication.shared.windows.first(where: { $0.isKeyWindow }),
      let presenter = Self.topViewController(from: window.rootViewController)
    else {
      result(FlutterError(code: "no-window", message: "窗口未就绪", details: nil))
      return
    }
    let picker = UIDocumentPickerViewController(forExporting: [url], asCopy: true)
    picker.delegate = self
    picker.modalPresentationStyle = .formSheet
    pending = result
    presenter.present(picker, animated: true)
  }

  private static func topViewController(from base: UIViewController?) -> UIViewController? {
    guard let base = base else { return nil }
    if let nav = base as? UINavigationController {
      return topViewController(from: nav.visibleViewController)
    }
    if let tab = base as? UITabBarController {
      return topViewController(from: tab.selectedViewController)
    }
    if let presented = base.presentedViewController {
      return topViewController(from: presented)
    }
    return base
  }

  func documentPicker(
    _ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]
  ) {
    pending?(true)
    pending = nil
  }

  func documentPickerWasCancelled(_ controller: UIDocumentPickerViewController) {
    pending?(false)
    pending = nil
  }
}

@main
@objc class AppDelegate: FlutterAppDelegate {
  private var gamepadChannelReady = false

  /// 启动诊断：把阶段追加到沙盒 Documents/boot.log。
  ///
  /// 秒退时系统的崩溃上报经常拿不到（SIGKILL 类退出甚至不生成 .ips），
  /// 写文件是唯一能跨过进程死亡留下来的证据。配合 Dart 侧 bootLog()，
  /// 同一个文件里能看出「Swift 走到哪、Dart 走到哪」。
  private func bootLog(_ stage: String) {
    let fm = FileManager.default
    guard let docs = fm.urls(for: .documentDirectory, in: .userDomainMask).first else { return }
    let url = docs.appendingPathComponent("boot.log")
    let line = "\(ISO8601DateFormatter().string(from: Date())) swift/\(stage)\n"
    guard let data = line.data(using: .utf8) else { return }
    if let handle = try? FileHandle(forWritingTo: url) {
      handle.seekToEndOfFile()
      try? handle.write(contentsOf: data)
      try? handle.close()
    } else {
      try? data.write(to: url, options: .atomic)
    }
  }

  override func application(
    _ application: UIApplication,
    didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]?
  ) -> Bool {
    bootLog("A didFinishLaunching-enter")
    do {
      // Mix remote audio with other apps while still respecting silent mode.
      try AVAudioSession.sharedInstance().setCategory(.ambient)
      bootLog("B audio-session-ok")
    } catch {
      bootLog("B audio-session-fail: \(error.localizedDescription)")
      NSLog("Failed to configure audio mixing: %@", error.localizedDescription)
    }
    // This call is the only reference to liblibrustdesk symbols at launch: without it the
    // linker dead-strips the Rust static library and none of the FFI entry points exist.
    dummyMethodToEnforceBundling();
    bootLog("C rust-anchor-ok")
    GeneratedPluginRegistrant.register(with: self)
    bootLog("D plugins-registered")
    let launched = super.application(application, didFinishLaunchingWithOptions: launchOptions)
    bootLog("E super-returned \(launched)")
    // storyboard 的 window 可能还没挂上，推迟到下一轮再建手柄通道。
    DispatchQueue.main.async { [weak self] in
      self?.setupGamepadChannelIfNeeded()
    }
    return launched
  }

  override func applicationDidBecomeActive(_ application: UIApplication) {
    super.applicationDidBecomeActive(application)
    setupGamepadChannelIfNeeded()
  }

  private func setupGamepadChannelIfNeeded() {
    guard let controller = window?.rootViewController as? FlutterViewController else { return }
    // 日志导出的「存储到文件」面板通道，与手柄通道互不影响。
    KgdFileBridge.shared.start(with: controller)
    if gamepadChannelReady { return }
    KgdGamepadBridge.shared.start(with: controller)
    gamepadChannelReady = true
    bootLog("F gamepad-channel-ready")
  }

  public func dummyMethodToEnforceBundling() {
      dummy_method_to_enforce_bundling();
    session_get_rgba(nil, 0);
  }
}

import UIKit
import Flutter
import AVFoundation

@main
@objc class AppDelegate: FlutterAppDelegate {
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
    return launched
  }

  public func dummyMethodToEnforceBundling() {
      dummy_method_to_enforce_bundling();
    session_get_rgba(nil, 0);
  }
}

import UIKit
import Flutter

// KgdDesk 走经典的 UIApplicationDelegate 生命周期：Info.plist 中没有
// UIApplicationSceneManifest，Main.storyboard 的初始控制器直接是 FlutterViewController，
// Flutter 3.24 的引擎也是按这条路径设计的。
//
// 这个类因此不会被 UIKit 实例化。保留它只是为了工程结构完整——将来若要启用 UIScene，
// 需要同时把 Scene 配置写回 Info.plist、并在此处自行创建窗口和 FlutterViewController。
class SceneDelegate: UIResponder, UIWindowSceneDelegate {
  var window: UIWindow?

  func scene(
    _ scene: UIScene,
    willConnectTo session: UISceneSession,
    options connectionOptions: UIScene.ConnectionOptions
  ) {
    guard let windowScene = scene as? UIWindowScene else { return }
    let window = UIWindow(windowScene: windowScene)
    window.rootViewController = FlutterViewController(
      project: nil, nibName: nil, bundle: nil)
    self.window = window
    window.makeKeyAndVisible()
  }
}

import screenshot from '@ohos.screenshot';
import { display } from '@kit.ArkUI';
import { image } from '@kit.ImageKit';
import { abilityAccessCtrl, bundleManager, common, Permissions, PermissionRequestResult } from '@kit.AbilityKit';
import { BusinessError } from '@kit.BasicServicesKit';
import { RustDeskNapi } from './RustDeskNapi';

/**
 * KgdDesk 被控端屏幕画面源（KaihongOS PC）。
 *
 * 不走 AVScreenCapture：该系统每次开会话都会弹不可见的录屏隐私确认层（且会变成
 * 挡住整个桌面的透明层，只认物理点击）。
 *
 * 首选公开接口 @ohos.screenshot.capture（API 14+，返回 PixelMap）；实测 KaihongOS 6.0
 * 上该接口返回 801（Capability not supported），此时自动切到系统接口 screenshot.save
 * （ohos.permission.CAPTURE_SCREEN，系统应用签名持有）。save 的声明不在公开 SDK 里，
 * 由 C++ 侧 napi 加载模块调用，ArkTS 侧只负责按帧泵 screenshotKick(w, h)。
 * 两条路都无弹窗整屏截图，把 RGBA 像素直接喂给 librustdesk 的采集/编码管线。
 *
 * 仅在有远端正在取画面（getCaptureActive()>0）时循环截图，平时零开销。
 */
export class ScreenshotFeeder {
  private static running: boolean = false;
  private static busy: boolean = false;
  private static okCount: number = 0;
  private static failCount: number = 0;
  private static buf: ArrayBuffer | undefined = undefined;
  private static permissionRequested: boolean = false;
  // capture() 不可用（801 等）后切到系统 screenshot.save 泵帧模式。
  private static useSystemSave: boolean = false;
  private static saveW: number = 0;
  private static saveH: number = 0;
  private static saveSizeQueried: boolean = false;
  private static pumpLogged: boolean = false;

  static start(): void {
    if (ScreenshotFeeder.running) {
      return;
    }
    ScreenshotFeeder.running = true;
    ScreenshotFeeder.schedule(300);
  }

  /** 首次进入前台时申请一次截屏权限（user_grant）。 */
  static requestPermission(context: common.UIAbilityContext): void {
    if (ScreenshotFeeder.permissionRequested) {
      return;
    }
    ScreenshotFeeder.permissionRequested = true;
    try {
      const info = bundleManager.getBundleInfoForSelfSync(bundleManager.BundleFlag.GET_BUNDLE_INFO_WITH_APPLICATION);
      const at = abilityAccessCtrl.createAtManager();
      const perm: Permissions = 'ohos.permission.CUSTOM_SCREEN_CAPTURE';
      const status = at.checkAccessTokenSync(info.appInfo.accessTokenId, perm);
      if (status === abilityAccessCtrl.GrantStatus.PERMISSION_GRANTED) {
        ScreenshotFeeder.log('permission already granted');
        return;
      }
      const permissions: Array<Permissions> = [perm];
      at.requestPermissionsFromUser(context, permissions).then((result: PermissionRequestResult) => {
        const granted: boolean = result.authResults.length > 0 && result.authResults[0] === 0;
        ScreenshotFeeder.log(`permission request granted=${granted}`);
      }).catch((err: BusinessError) => {
        ScreenshotFeeder.log(`permission request failed code=${err.code} msg=${err.message}`);
      });
    } catch (err) {
      const e = err as BusinessError;
      ScreenshotFeeder.log(`permission check failed code=${e.code} msg=${e.message}`);
    }
  }

  private static log(msg: string): void {
    try {
      RustDeskNapi.appendDiagnosticLog('host-screen', msg);
    } catch (_e) {
    }
  }

  private static schedule(ms: number): void {
    setTimeout(() => {
      ScreenshotFeeder.tick();
    }, ms);
  }

  private static async tick(): Promise<void> {
    if (!ScreenshotFeeder.running) {
      return;
    }
    if (ScreenshotFeeder.busy) {
      ScreenshotFeeder.schedule(60);
      return;
    }
    let active: number = 0;
    try {
      active = RustDeskNapi.getCaptureActive();
    } catch (_e) {
      active = 0;
    }
    if (active <= 0) {
      ScreenshotFeeder.pollShotDiag();
      ScreenshotFeeder.schedule(200);
      return;
    }
    if (ScreenshotFeeder.useSystemSave) {
      ScreenshotFeeder.pumpSystemSave();
      ScreenshotFeeder.schedule(60);
      return;
    }
    ScreenshotFeeder.busy = true;
    let nextMs: number = 40;
    try {
      const pm: image.PixelMap = await screenshot.capture();
      ScreenshotFeeder.feed(pm);
      nextMs = 40;
    } catch (err) {
      const e = err as BusinessError;
      ScreenshotFeeder.onFail('capture', e.code, e.message);
      if (e.code === 801 || e.code === 201 || e.code === 1400003) {
        // 801: 本机不支持 capture()；201/1400003: 无权限或显示服务异常，均改走系统 save 接口。
        ScreenshotFeeder.switchToSystemSave(e.code, e.message);
        nextMs = 60;
      } else {
        nextMs = 500;
      }
    }
    ScreenshotFeeder.busy = false;
    ScreenshotFeeder.schedule(nextMs);
  }

  private static switchToSystemSave(code: number, msg: string): void {
    if (ScreenshotFeeder.useSystemSave) {
      return;
    }
    ScreenshotFeeder.useSystemSave = true;
    ScreenshotFeeder.log(`capture unavailable code=${code} msg=${msg ?? ''}; switch to system screenshot.save`);
  }

  private static resolveSaveSize(): void {
    if (ScreenshotFeeder.saveSizeQueried) {
      return;
    }
    ScreenshotFeeder.saveSizeQueried = true;
    try {
      const d: display.Display = display.getDefaultDisplaySync();
      const w: number = Math.round(d.width);
      const h: number = Math.round(d.height);
      if (w > 1 && h > 1 && w <= 20000 && h <= 20000) {
        ScreenshotFeeder.saveW = w;
        ScreenshotFeeder.saveH = h;
      }
      ScreenshotFeeder.log(`system save display ${w}x${h} rotation=${d.rotation}`);
    } catch (err) {
      const e = err as BusinessError;
      ScreenshotFeeder.log(`system save display query failed code=${e.code} msg=${e.message}`);
    }
  }

  /** 系统 screenshot.save 路径：C++ 侧负责发请求/取像素/回灌，这里按 60ms 泵一次并拉诊断。 */
  private static pumpSystemSave(): void {
    ScreenshotFeeder.resolveSaveSize();
    let kicked: number = 0;
    try {
      kicked = RustDeskNapi.screenshotKick(ScreenshotFeeder.saveW, ScreenshotFeeder.saveH);
    } catch (_e) {
      kicked = 0;
    }
    if (!ScreenshotFeeder.pumpLogged && kicked === 1) {
      ScreenshotFeeder.pumpLogged = true;
      ScreenshotFeeder.log(`system save pump started ${ScreenshotFeeder.saveW}x${ScreenshotFeeder.saveH}`);
    }
    ScreenshotFeeder.pollShotDiag();
  }

  private static pollShotDiag(): void {
    try {
      const d: string = RustDeskNapi.takeShotDiag();
      if (d.length > 0) {
        ScreenshotFeeder.log(d);
      }
    } catch (_e) {
    }
  }

  private static feed(pm: image.PixelMap): void {
    try {
      const info: image.ImageInfo = pm.getImageInfoSync();
      const iw: number = info.size.width;
      const ih: number = info.size.height;
      const need: number = iw * ih * 4;
      if (iw <= 1 || ih <= 1 || need <= 0) {
        ScreenshotFeeder.onFail('info', -3, `bad size ${iw}x${ih}`);
        return;
      }
      let buf: ArrayBuffer;
      if (ScreenshotFeeder.buf !== undefined && ScreenshotFeeder.buf.byteLength === need) {
        buf = ScreenshotFeeder.buf;
      } else {
        buf = new ArrayBuffer(need);
        ScreenshotFeeder.buf = buf;
      }
      pm.readPixelsToBufferSync(buf);
      const r: number = RustDeskNapi.hostPushScreenshot(buf, iw, ih);
      if (r !== 1) {
        ScreenshotFeeder.onFail('push', r, `iw=${iw} ih=${ih}`);
      }
      ScreenshotFeeder.okCount++;
      if (ScreenshotFeeder.okCount === 1) {
        ScreenshotFeeder.log(`capture ok ${iw}x${ih} fmt=${info.pixelFormat} push=${r}`);
      } else if (ScreenshotFeeder.okCount === 120) {
        ScreenshotFeeder.log(`capture ok count=${ScreenshotFeeder.okCount} fmt=${info.pixelFormat} push=${r}`);
      }
    } catch (err) {
      const e = err as BusinessError;
      ScreenshotFeeder.onFail('feed', e.code, e.message);
    } finally {
      try {
        pm.release();
      } catch (_e) {
      }
    }
  }

  private static onFail(stage: string, code: number, msg: string): void {
    ScreenshotFeeder.failCount++;
    if (ScreenshotFeeder.failCount <= 3 || ScreenshotFeeder.failCount % 300 === 0) {
      ScreenshotFeeder.log(`capture fail #${ScreenshotFeeder.failCount} stage=${stage} code=${code} msg=${msg ?? ''}`);
    }
  }
}

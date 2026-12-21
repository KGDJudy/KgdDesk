import { RustDeskNapi } from '../service/RustDeskNapi'
import { RustDeskTheme } from '../theme/RustDeskTheme'
import { window } from '@kit.ArkUI'
import { BusinessError } from '@kit.BasicServicesKit'

interface HostStatusInfo {
  loaded: boolean
  running: boolean
  id: string
  tempPassword: string
  permanentPasswordSet: boolean
  diag: string
}

@Component
export struct HostPage {
  @StorageLink('isDarkMode') isDarkMode: boolean = false
  @State loaded: boolean = false
  @State running: boolean = false
  @State deviceId: string = ''
  @State tempPassword: string = ''
  @State permanentPasswordSet: boolean = false
  @State permInput: string = ''
  @State message: string = ''
  @State diag: string = ''
  @State capturePending: boolean = false
  private timer: number = -1
  private inputTimer: number = -1
  private winTimer: number = -1
  private tickCount: number = 0

  aboutToAppear(): void {
    this.refresh()
    this.inputTimer = setInterval(() => {
      try { RustDeskNapi.hostDrainInputEvents() } catch (_ie) { }
    }, 12)
    this.timer = setInterval(() => {
      this.refresh()
    }, 1500)
    this.winTimer = setInterval(() => {
      this.logVisibleWindows()
    }, 8000)
  }

  aboutToDisappear(): void {
    if (this.timer >= 0) {
      clearInterval(this.timer)
      this.timer = -1
    }
    if (this.inputTimer >= 0) {
      clearInterval(this.inputTimer)
      this.inputTimer = -1
    }
    if (this.winTimer >= 0) {
      clearInterval(this.winTimer)
      this.winTimer = -1
    }
  }

  logVisibleWindows(): void {
    try {
      window.getWindowsByCoordinate(0, 10, 1200, 1200).then((wins: Array<window.Window>) => {
        const lines: string[] = []
        for (let i = 0; i < wins.length; i++) {
          try {
            const p = wins[i].getWindowProperties()
            const r = p.windowRect
            lines.push(`id=${p.id}|type=${p.type}|transp=${p.isTransparent ? 1 : 0}|priv=${p.isPrivacyMode ? 1 : 0}|touch=${p.touchable ? 1 : 0}|focus=${p.focusable ? 1 : 0}|${r.left},${r.top},${r.width}x${r.height}`)
          } catch (_e) {
            lines.push(`idx${i}:prop_err`)
          }
        }
        RustDeskNapi.appendDiagnosticLog('win-diag', `count=${wins.length} ` + lines.join(' ; '))
      }).catch((e: BusinessError) => {
        RustDeskNapi.appendDiagnosticLog('win-diag', 'gbc_failed code=' + (e.code ?? '?') + ' msg=' + (e.message ?? ''))
      })
    } catch (e) {
      RustDeskNapi.appendDiagnosticLog('win-diag', 'gbc_throw ' + (e instanceof Error ? e.message : String(e)))
    }
  }

  refresh(): void {
    try {
      this.tickCount++
      if (this.tickCount % 8 === 0) {
        try { RustDeskNapi.appendDiagnosticLog('ui', 'heartbeat tick=' + this.tickCount) } catch (_h) { }
      }
      const raw: string = RustDeskNapi.hostStatus()
      const info: HostStatusInfo = JSON.parse(raw) as HostStatusInfo
      this.loaded = info.loaded
      this.running = info.running
      this.deviceId = info.id ?? ''
      this.tempPassword = info.tempPassword ?? ''
      this.permanentPasswordSet = info.permanentPasswordSet === true
      this.diag = info.diag ?? ''
      this.capturePending = RustDeskNapi.getCapturePending() === 1
    } catch (_e) {
      this.message = '被控引擎状态读取失败'
    }
  }

  cardColor(): string {
    return this.isDarkMode ? '#1E2A3D' : '#FFFFFF'
  }

  textColor(): ResourceColor {
    return this.isDarkMode ? RustDeskTheme.TEXT_PRIMARY_DARK : RustDeskTheme.TEXT_PRIMARY
  }

  build() {
    Scroll() {
      Column({ space: 14 }) {
        Text('本机被控')
          .fontSize(24)
          .fontWeight(FontWeight.Bold)
          .fontColor(this.textColor())
          .width('100%')
          .margin({ top: 24 })

        Text(this.loaded ? (this.running ? '状态：被控服务运行中' : '状态：被控服务未运行') : '状态：被控引擎加载失败')
          .fontSize(14)
          .fontColor(this.running ? '#16A34A' : '#D97706')
          .width('100%')

        if (this.capturePending) {
          Text('系统录屏授权窗不可见：请在本机桌面任意位置单击一次鼠标左键完成授权；授权前远端无画面，且不要重启机器。')
            .fontSize(14)
            .fontColor('#FFFFFF')
            .backgroundColor('#D97706')
            .borderRadius(8)
            .padding(10)
            .width('100%')
        }

        Column({ space: 10 }) {
          Text('本机 ID')
            .fontSize(13)
            .fontColor('#64748B')
            .width('100%')
          Text(this.deviceId.length > 0 ? this.deviceId : '（启动后生成）')
            .fontSize(26)
            .fontWeight(FontWeight.Bold)
            .fontColor(this.textColor())
            .copyOption(CopyOptions.LocalDevice)
            .width('100%')
          Text('临时密码')
            .fontSize(13)
            .fontColor('#64748B')
            .width('100%')
          Text(this.tempPassword.length > 0 ? this.tempPassword : '（暂无）')
            .fontSize(22)
            .fontWeight(FontWeight.Bold)
            .fontColor(this.textColor())
            .copyOption(CopyOptions.LocalDevice)
            .width('100%')
          Text('固定密码')
            .fontSize(13)
            .fontColor('#64748B')
            .width('100%')
          Text(this.permanentPasswordSet ? '（已设置，不显示明文）' : '（未设置）')
            .fontSize(18)
            .fontColor(this.textColor())
            .width('100%')
        }
        .width('100%')
        .padding(18)
        .backgroundColor(this.cardColor())
        .borderRadius(16)

        Column({ space: 10 }) {
          TextInput({ text: this.permInput, placeholder: '输入固定密码（留空则取消固定密码）' })
            .type(InputType.Password)
            .onChange((value: string) => { this.permInput = value })
          Row({ space: 10 }) {
            Button('设置固定密码')
              .layoutWeight(1)
              .onClick(() => {
                const rc: number = RustDeskNapi.hostSetPermanentPassword(this.permInput)
                this.message = rc === 0 ? '固定密码已更新' : '固定密码设置失败'
                this.permInput = ''
                this.refresh()
              })
            Button('刷新临时密码')
              .layoutWeight(1)
              .onClick(() => {
                RustDeskNapi.hostRefreshTempPassword()
                this.message = '临时密码已刷新'
                setTimeout(() => { this.refresh() }, 300)
              })
          }.width('100%')
          Button(this.running ? '重新启动被控服务' : '启动被控服务')
            .width('100%')
            .onClick(() => {
              const rc: number = RustDeskNapi.hostStart()
              this.message = rc >= 0 ? '已请求启动被控服务' : '被控引擎未加载'
              this.refresh()
            })
        }
        .width('100%')
        .padding(18)
        .backgroundColor(this.cardColor())
        .borderRadius(16)

        if (this.message.length > 0) {
          Text(this.message).fontSize(13).fontColor('#64748B').width('100%')
        }
                Text('提示：被控端需要系统授予“屏幕采集”和“输入注入”权限，首次启动被控后系统会弹窗，请点允许。主控端在“连接”页输入对方 ID 即可。')
          .fontSize(12)
          .fontColor('#64748B')
          .width('100%')
        Blank().height(120)
      }
      .padding({ left: 20, right: 20 })
      .width('100%')
    }
    .width('100%')
    .height('100%')
    .backgroundColor(this.isDarkMode ? RustDeskTheme.BG_DARK : RustDeskTheme.BG_LIGHT)
  }
}

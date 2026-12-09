import { ReadableButtonModifier } from '../theme/ReadableButtonModifier'
import { translate } from '../utils/I18n'
import { RustDeskTheme } from '../theme/RustDeskTheme'
import { settingsPalette } from '../theme/SettingsSkin'
import { SettingsAction } from './SettingsControls'

export const RELEASE_NOTES_VERSION: string = '4.21'
export const RELEASE_NOTES_BUILD: string = '4210000'
export const RELEASE_NOTES_SHOWN_ID: string = `${RELEASE_NOTES_VERSION}-${RELEASE_NOTES_BUILD}`
export const RELEASE_NOTES_SHOWN_OPTION: string = 'release-notes-shown-version'

@CustomDialog
export struct ReleaseNotesDialog {
  @StorageLink('uiLanguage') uiLanguage: string = 'zh-Hans'
  @StorageLink('roundedRectButtons') roundedRectButtons: boolean = true
  @StorageLink('isDarkMode') isDarkMode: boolean = false
  @Prop settingsStyle: boolean = false
  controller?: CustomDialogController
  onClose: () => void = () => {}

  build() {
    Column({ space: 14 }) {
      Row({ space: 10 }) {
        Column({ space: 3 }) {
          Text(translate('本次更新内容', this.uiLanguage))
            .fontSize(22)
            .fontWeight(RustDeskTheme.FONT_WEIGHT_BOLD)
            .fontColor(this.isDarkMode ? RustDeskTheme.TEXT_PRIMARY_DARK : RustDeskTheme.TEXT_PRIMARY)
            .width('100%')
          Text(translate('KgdDesk 已更新', this.uiLanguage))
            .fontSize(13)
            .fontColor(this.isDarkMode ? RustDeskTheme.TEXT_SECONDARY_DARK : RustDeskTheme.TEXT_SECONDARY)
            .width('100%')
        }
        .layoutWeight(1)
        .alignItems(HorizontalAlign.Start)

        Text(translate(`v${RELEASE_NOTES_VERSION}`, this.uiLanguage))
          .fontSize(13)
          .fontWeight(RustDeskTheme.FONT_WEIGHT_SEMI_BOLD)
          .fontColor(this.isDarkMode ? '#AFCBFF' : RustDeskTheme.ACCENT)
          .padding({ left: 10, right: 10, top: 5, bottom: 5 })
          .backgroundColor(this.isDarkMode ? RustDeskTheme.ACCENT_SOFT_DARK : RustDeskTheme.ACCENT_SOFT)
          .borderRadius(12)
      }
      .width('100%')

      Divider()
        .height(1)
        .color(this.isDarkMode ? RustDeskTheme.DIVIDER_DARK : RustDeskTheme.DIVIDER)

      Scroll() {
        Column({ space: 16 }) {
          this.buildSection('4.21（4210000）· 横排加长，内容更完整', [
            '横排宽度 470→640（仍受屏幕宽度与 12vp 边距限制），单项可用宽度明显变大，数值不再被压缩。',
            '小版本号升到 4.21（versionCode 4210000）。'
          ])
          this.buildSection('4.20（4200000）· 浮窗默认位置分排列', [
            '竖排默认停靠右上角（贴顶贴右）；横排默认停靠屏幕最下边并水平居中。',
            '拖动过的位置仍会被记住；切换排列或点「重置」时回到该排列的默认位。',
            '小版本号升到 4.20（versionCode 4200000）。'
          ])
          this.buildSection('4.19（4190000）· 竖排再收窄、横排适度缩小', [
            '竖排宽度 130→116，左右内边距仍为 3，两侧空白进一步收紧，标签与数值列宽维持 40/60 不裁切。',
            '横排宽度 560→470，仍保持单行等分布局，字号 11 不变，整体占用更小。',
            '小版本号升到 4.19（versionCode 4190000）。'
          ])
          this.buildSection('4.18（4180000）· 竖排收窄不裁内容、横排放大可读', [
            '竖排：面板宽度 150→130，左右内边距 5→3，标签/数值列宽 44/56 调整为 40/60，去掉两侧多余空白且内容不被裁切。',
            '横排：宽度 320→560、最大高度 60→78，信息胶囊字号 10→11（下限 6→8），标题与图标恢复 18vp，一行内清晰可读。',
            '小版本号升到 4.18（versionCode 4180000）。'
          ])
          this.buildSection('4.17（4170000）· 标题与内容合并、浮窗再瘦身', [
            '横排时标题栏不再单独占一行，改为排在信息项前面，整体始终是一行；标题在横排简化为「连接」，图标缩到 15vp。',
            '竖排标题栏与图标间距收到 1~3vp 并对齐基线，行高 17→14、字号 11→10，面板内边距 8→4/5。',
            '尺寸再收：横排宽 340→320、最大高 124→60；竖排宽 168→150、最大高 180→172。',
            '小版本号升到 4.17（versionCode 4170000）。'
          ])
          this.buildSection('4.16（4160000）· 横排强制单行、竖排标题紧凑', [
            '横排不再换行：所有信息项等分宽度放在同一行，字号在 6~10 之间自动缩小，后续新增项也始终保持一行。',
            '竖排标题栏去掉撑满的空白：标题与右侧图标间距收紧到一个字符左右，整体更紧凑、少挡画面。',
            '小版本号升到 4.16（versionCode 4160000）。'
          ])
          this.buildSection('4.15（4150000）· 浮窗尺寸自适应排列、更透更小', [
            '切换横排/竖排时尺寸不更新的问题：宽度改回按排列实时计算，切换时清空缓存的实测宽高，立即按新排列重排。',
            '整体尺寸收紧：横排 420→340、竖排 194→168，最大高度 150/212→124/180，收起态宽高同步减小。',
            '透明度下调：面板底色 0x96→0x5C，收起条 0x80→0x4D，信息胶囊 0x33→0x24，叠在画面上更不挡视线。',
            '小版本号升到 4.15（versionCode 4150000）。'
          ])
          this.buildSection('4.14（4140000）· 浮窗上下贴边（高度自适应）', [
            '真正剩下的一截来自面板自身：外框高度写死 150/212，实际内容只有约 100~170，多出来的是透明空白，看起来就是上下贴不到边。',
            '面板改为按内容自适应高度（只保留最大高度上限），位置钳制改用实测面板高度，拖到底部时底边就是屏幕底边。',
            '小版本号升到 4.14（versionCode 4140000）。'
          ])
          this.buildSection('4.13（4130000）· 纵向拖动与误触修复', [
            '日志证实：拖动时 offsetY 恒为 0.0、只有 offsetX 变化，是 Scroll 把手势的纵向分量抢走了（轴向分离）。本版关闭 Scroll 的滚动交互，PanGesture 能拿到完整二维位移。',
            '拖动浮窗时鼠标跟着动的原因：浮窗层用了 HitTestMode.Transparent，触摸会同时下发到下层画布。改为 None，浮窗区域不再穿透给远端画面。',
            '小版本号升到 4.13（versionCode 4130000）。'
          ])
          this.buildSection('4.12（4120000）· 浮窗移出画布层，真正贴屏', [
            '根因：浮窗原来挂在画布 Stack 里，该层受安全区限制（实测 672x432，整屏是 672x460），高度少了约 28vp，因此上下永远差一截。',
            '本版把浮窗移到页面最外层，并 expandSafeArea 到系统栏区域，坐标钳制改用该层实测尺寸，四边都能贴到屏幕物理边缘。',
            '小版本号升到 4.12（versionCode 4120000）。'
          ])
          this.buildSection('4.11（4110000）· 浮窗真正可上下贴边', [
            '上一版只在横排时关掉了滚动，但 Scroll 自身仍会抢纵向手势。本版把拖动手势移到浮窗最外层，用优先级手势压过内部滚动。',
            '横排、竖排都能把浮窗拖到屏幕任意角落并完全贴边；竖排内容超长时手势仍用于移动，滚动改由内容区自行处理。',
            '连接信息文案精简：「画面接收速率」改为「速率」，「实际帧率」改为「帧率」。',
            '拖动链路新增 quality_drag_start / quality_drag_end 诊断日志，便于排查定位异常。',
            '小版本号升到 4.11（versionCode 4110000）。'
          ])
          this.buildSection('4.10（4100000）· 浮窗上下贴边修复', [
            '上下贴不到边的原因：浮窗内容是 Scroll，竖向拖动手势被 Scroll 的滚动吃掉了，所以只有左右能拖动。',
            '横排（默认）时关闭 Scroll 滚动，整块可自由上下拖动；竖排需要滚动时，可用标题栏当拖动手柄（标题栏手势优先于滚动）。',
            '小版本号升到 4.10（versionCode 4100000）。'
          ])
          this.buildSection('4.9（4090000）· 连接信息浮窗可完全贴边', [
            '去掉浮窗定位时预留的 8vp 边距：现在可以拖到手机屏幕任意一个角并完全贴边，默认停在右上角贴边。',
            '小版本号升到 4.9（versionCode 4090000）。'
          ])
          this.buildSection('4.8（4080000）· 延迟显示修复（客户端自测 RTT）', [
            '连接信息里的“延迟”一直显示 -：原因是这个值只取被控端 TestDelay 里的 last_delay，而 WIN 端下发的是 0，客户端自己又不测，所以永远是 0→“-”。',
            '改为客户端每 3 秒发一个自己的 TestDelay{from_client=true} 探测包，收到回显后用本机时间戳算 RTT，写入连接信息（并同步进 video-health 的 delay_ms）。',
            '与服务端 QoS 完全解耦：服务端自己的探测包仍然原样回显（不再改 from_client），QoS 的 last_test_delay 逻辑不受影响，不会重现 5fps 问题。',
            '小版本号升到 4.8（versionCode 4080000）。'
          ])
          this.buildSection('4.7（4070000）· 帧率改成硬目标（对齐 moonlight 思路）', [
            '参考 moonlight-harmony：帧率是硬目标，链路由码率去迁就，而不是让编码器/QoS 动态降帧。客户端在帧率 ≥60 时不再下发 auto_adjust_fps，只锁定 custom_fps；<60 保留原来的自适应省流行为。',
            '日志新增 frame rate cap queued ... lock=1/0 与 auto adjust fps skipped lock=1，可直接确认锁定是否生效。',
            '本次日志判定：鸿蒙端 decoded_total == presented_total == input_total、app_queued_frames≈0，无丢帧无排队，不是手机解码瓶颈；被控端实际只产出约 44~56fps。原因在对端与链路：①屏幕源 60Hz（Zako VDD 按 60Hz 建屏）；②该会话 route=2 走中继、目标码率 40Mbps、分辨率 2584×1828，中继带宽和编码负载一起把帧率压住。',
            '要真正上 90/120 帧，WIN 端还需：VDD 按 90/120Hz 建屏、编码器用 NVENC 低延迟 preset、QoS 上限按实际链路带宽收敛；这三项客户端改不了。',
            '小版本号升到 4.7（versionCode 4070000）。'
          ])
          this.buildSection('4.6（4060000）· 虚拟屏可主动创建、连接信息可自定义', [
            '新增协议支持的虚拟屏请求：打开“选择屏幕”时可点“＋虚拟屏”，客户端会向被控端发送 Misc.toggle_virtual_display 请求建屏，建好后自动刷新列表并按手机实际分辨率切过去。',
            '连接时若已打开设备开关“以虚拟显示器当远端屏幕”，列表里找不到虚拟屏会自动发起建屏请求，不再只是记一条 not_found。',
            '“选择屏幕”里每块屏显示分辨率，虚拟屏带“虚拟屏”标记，切换后日志会记录 display/result，便于确认是否真的切过去。',
            '“已保存连接”⋯ 菜单里的“以虚拟显示器当远端屏幕”现在会显示“（已开启）/（已关闭）”，切换后立即刷新，不再一直显示已开启。',
            '连接信息浮窗默认在画面右上角，可拖到屏幕任意位置；标题栏 ⚙ 可勾选要显示的项（速率/帧率/请求/码率/延迟/编码/解码/HDR/安全/连接/游戏等），☰/⇄ 切换横排竖排，全部记住。',
            '帧率说明：客户端侧 fps_cap 已到 90/120 且无丢帧，实测被控端只产出约 56fps（input_delta≈280/5s），瓶颈是 Zako VDD 以 60Hz 建屏，60Hz 源不可能超过 60 帧；需要 WIN 端支持 90/120Hz 建屏。',
            '小版本号升到 4.6（versionCode 4060000）。'
          ])
          this.buildSection('4.5（4050000）· 屏幕列表实时刷新、连接信息浮窗可换向', [
            '“选择屏幕”每次打开都向被控端重新拉取显示器列表（以前只在连接成功时取一次，之后创建的 Zako 虚拟屏永远看不到），每块屏显示分辨率，虚拟屏带“虚拟屏”标记，可直接点选切过去并设为主屏控制。',
            '连接信息浮窗默认改为画面底部居中横排，点标题右侧 ☰ / ⇄ 可在横排与竖排之间切换，选择会记住；位置仍可拖动。',
            '帧率上限相关：客户端已按“设置-帧率”下发 custom_fps 和自适应帧率（日志 fps_cap=90/120 可见），实测 input_delta≈280/5s≈56fps，瓶颈在被控端采集源——Zako VDD 目前按 60Hz 建屏，60Hz 源最多出 60 帧。要真正突破 60 需要 WIN 端把 VDD 建成 90/120Hz。',
            '小版本号升到 4.5（versionCode 4050000）。'
          ])
          this.buildSection('4.4（4040000）· 解除 60 帧硬顶、虚拟屏改由设备开关控制', [
            '帧率过不了 60 的三处硬编码全部拆掉：游戏策略不再把目标锁死 60、恢复也从 60 起阶梯上升，而是以“设置-帧率”里选的上限（如 90/120）为天花板；进入游戏模式时也不再被重置回 60。',
            '游戏菜单单独调帧率只作为会话内自适应，不再回写“设置-帧率”的统一上限；以前一次卡顿把上限压到 20 之后就再也上不去。',
            '游戏模式不再强制启用基地虚拟显示屏：改为在“已保存连接”每行右侧 ⋯ 菜单里新增“以虚拟显示器当远端屏幕”开关（按设备保存），开启后连接时才切到 Zako/虚拟屏并按手机实际分辨率建屏。',
            '更新说明按版本倒序排列，最新版本固定在最上面（修掉 4.0 排在 4.3 之前的问题）。',
            '小版本号升到 4.4（versionCode 4040000）。'
          ])
          this.buildSection('4.3（4030000）· 帧率卡 5fps 的真实原因', [
            '延迟探测改回官方语义：服务端每秒下发 TestDelay{from_client=false}，客户端必须原样回显、不得改写 from_client。上一版改成 from_client=true，服务端把它当成客户端自己的探测包再回显一次，last_test_delay 永不清零，累积时延涨到几十秒，QoS 把帧率压到最低档 5fps。',
            '移除客户端自发探测包和跨设备时间戳换算，时延完全由被控端用自己的时钟测量。',
            '自适应分辨率固定按手机实际屏幕像素下发（1848×1264），不乘 2；只有显式打开超分才请求更大尺寸。',
            '单块显示器时不再把它当 Zako 虚拟屏，避免把物理屏尺寸当成分辨率目标。',
            '小版本号升到 4.3（versionCode 4030000）。'
          ])
          this.buildSection('4.2（4020000）· 延迟探测回归协议、自适应不再翻倍', [
            '修正延迟探测：客户端只原样回显 TestDelay 并把 from_client 置 true，RTT 由服务端用它自己的时钟计算；不再自行填 last_delay，也不会因为跨设备时钟差把时延报成近 1 秒，QoS 不再被压到最低档，同时去掉了每秒一条的额外探测包。',
            '自适应分辨率回到手机真实像素（1848×1264 这一档），不再乘 2：上一版请求 3696×2528 会让对端吐出 6K 级码流，手机解不动，表现就是帧率掉到个位数、延迟接近 1 秒。',
            '超分仍是显式开关，开启时才请求 2 倍/4K。',
            '控制 Windows/macOS 桌面端时默认优先 HEVC（对端通告 H.265 才下发），同画质码率更低、编码队列更短，降低端到端延迟；游戏模式与否都生效。',
            '只有单块显示器时也当作虚拟屏处理，避免对端把 Zako 设成主屏后识别不到。',
            '小版本号升到 4.2（versionCode 4020000）。'
          ])
          this.buildSection('4.1（4010000）· Zako 虚拟屏直连、帧率回正', [
            '连接被控端时自动识别并切换到基地虚拟显示屏（Zako VDD，\\.\\DISPLAY5 / zako），按该屏建屏尺寸下发分辨率，并在 CaptureDisplays 里只保留这一块屏，不再混入真实显示器。',
            '修正上一版帧率掉到 5fps 的问题：不再用对端时间戳算时延（两端时钟不同步会把 RTT 算成几十秒，QoS 直接压到最低档），改为客户端每秒自测 RTT，并把本机实测值回给服务端。',
            '游戏模式优先走 Zako 屏；没有 Zako 屏时退回“虚拟屏 + 2 倍屏幕分辨率”的旧策略。',
            '小版本号升到 4.1（versionCode 4010000）。'
          ])
          this.buildSection('4.0（4000000）· 游戏模式虚拟显示屏、帧率与超分', [
            '游戏模式默认切到被控端虚拟显示屏：连接或开启游戏模式时读取对端显示器列表，优先选择名称含 virtual/idd/base/kgd 的显示器，并同时下发手机屏幕 2 倍分辨率，日志记录 game_virtual_display。',
            '新增 SwitchDisplay + 分辨率合一请求，切换显示器的同时请求尺寸，避免先切屏再改分辨率导致的黑屏和分辨率不生效。',
            '帧率：修正 TestDelay 回包（from_client=true + 实测 RTT），被控端 QoS 才能按链路质量把帧率从初始档位抬到设定上限；不再因为探测无应答被持续降帧。',
            '超分辨率：开启后按至少 2 倍屏幕像素（不足 4K 抬到 4K）取流，端侧再做高质量缩放，保证缩放前有足够细节。',
            '体感辅助继续使用手机陀螺仪映射（sensor.GYROSCOPE），游戏模式下可用；手柄振动需要被控端回传振动通道，当前 RustDesk 协议没有该通道，暂无法透传。',
            '大版本号升到 4.0（versionCode 4000000）。'
          ])
          this.buildSection('3.7（3070000）· 高分屏 2 倍取流、帧率解禁、设置不丢', [
            '自适应分辨率改为按本机屏幕像素的 2 倍请求远端，解决高 DPI 手机上远端分辨率偏低、画面发虚的问题；日志新增 auto_native_screen base=… scale=2 request=…。',
            '修正延迟探测回包：收到被控端 TestDelay 后改为 from_client=true 并回报客户端实测 RTT，被控端 QoS 拿到时延反馈后才能把帧率从初始 30fps 抬上去，解决长期卡在 30fps 左右。',
            '导出日志文件名同时标注导出端与被控端，形如 KgdDesk-diagnostic-Harmony-WIN-20261207-095529.txt。',
            '升级方式改为覆盖安装，保留中继服务器、帧率、分辨率等全部设置，不再因升级重置。',
            '小版本号升到 3.7（versionCode 3070000）。'
          ])
          this.buildSection('3.6（3060000）· 自适应分辨率落到真实屏幕、帧率上限真正生效', [
            '修正游戏菜单里选“自适应”仍下发 0×0 的问题：0×0 被被控端理解为“保持原生分辨率”，所以对端一直停在 2K/4K；现在改为读取本机真实屏幕像素后下发，并在日志记录 auto_native_screen 与 request 尺寸。',
            '修正帧率上限在游戏模式下被跳过：设置里的帧率现在无论是否游戏模式都会下发 custom_fps + 自动调整帧率，游戏菜单改帧率也会同步这个上限，超出上限时按上限出帧。',
            '诊断日志文件名带上被控端平台标识，如 KgdDesk-diagnostic-WIN-20261207-095529.txt，日志首行也写入 peer_platform。',
            '小版本号升到 3.6（versionCode 3060000）。'
          ])
          this.buildSection('3.5（3050000）· 自适应分辨率与帧率上限', [
            '修正选“自适应”时被控端不跟随：分辨率切换到自适应会读取本机真实屏幕像素并下发给被控端，被控端按该尺寸重新采集编码，不再固定 1920×1080。',
            '修正显示帧率无法与游戏帧率同步：帧率设置改为统一上限下发（custom_fps + 自动调整帧率），被控端在不超过上限的范围内按画面变化实时出帧，超出上限时按上限出帧。',
            '连接建立、退出游戏模式、修改帧率时都会重新下发当前上限，不需要重连生效。',
            '小版本号升到 3.5（versionCode 3050000）。'
          ])
          this.buildSection('3.4（3040000）· 悬浮标收起形态', [
            '游戏悬浮标、键盘悬浮标收起时改为缩成贴边细长条（14×56，带一道 4 宽竖线），与设置页悬浮工具条形态一致，不再把图标藏一半。',
            '贴边细条点一下或拖动即恢复完整圆形按钮，位置不跳。',
            '小版本号升到 3.4（versionCode 3040000）。'
          ])
          this.buildSection('3.3（3030000）· 悬浮键盘吸附修正', [
            '修正悬浮键盘拖边不吸附：拖动结束一律吸附到最近的左/右边线，不再受虚拟手柄避让位置影响。',
            '修正悬浮键盘自动隐藏只藏半身：静置 6 秒后整体推出屏幕外一半，只留一条可点击边，透明度降到 42%，与游戏/设置悬浮标手感一致。',
            '触碰或拖动键盘浮标立即恢复完整显示并重新计时。',
            '小版本号升到 3.3（versionCode 3030000）。'
          ])
          this.buildSection('3.2（3020000）· 手柄方向与悬浮键盘', [
            '修复实体手柄左摇杆上下颠倒：系统上报的 Y 轴向下为正，转发到远端前统一翻转，虚拟手柄通道不重复翻转。',
            '悬浮键盘按钮支持贴边吸附：拖到左/右边缘附近自动停靠在边线上。',
            '悬浮键盘按钮静置 6 秒自动半隐藏，只留一角浮标，减少对画面的遮挡；触碰或拖动立即恢复。',
            '退到后台时挂常驻状态通知（正在远控 + 后台保持连接），回前台自动清除，配合长时任务保活连接。',
            '小版本号升到 3.2（versionCode 3020000）。'
          ])
          this.buildSection('3.1（3010000）· 实体手柄输入修复', [
            '修复实体手柄输入被静默丢弃：设备 ID 为空时退化为默认槽位，不再把整台手柄的按键与摇杆事件扔掉。',
            '修复原生监听反复卸载重建导致回调失效：控制栏、菜单等暂时不能转发时只暂停转发，不再 stop 掉 GameControllerKit 监听。',
            '新增手柄原生统计日志：每 5 秒输出 input_stats btn/axis/drop/dev，便于判断是系统没上报还是转发被拦。',
            '小版本号升到 3.1（versionCode 3010000）。'
          ])
          this.buildSection('3.0（3000000）· 虚拟摇杆方向修正', [
            '修正屏幕虚拟摇杆上下颠倒：屏幕坐标向下为正，XInput 向上为正，上报前统一翻转 Y 轴（左右摇杆同一套坐标，一起修正）。',
            '大版本号升到 3.0（versionCode 3000000）。'
          ])
          this.buildSection('2.7（2070000）· 对端编码能力可见、HEVC 协商定位', [
            '连接时记录并展示被控端上报的编码能力（h264/h265/vp8/vp9/av1），诊断日志新增 peer_codec 行。',
            '选择 HEVC 后若被控端没有上报 h265，4 秒内直接提示并自动改为自动协商，日志写 codec_hevc_unsupported_by_peer，不再白等黑屏。',
            '小版本号升到 2.7（versionCode 2070000）。'
          ])
          this.buildSection('2.6（2060000）· 解码方式按编码格式选择、HEVC 回退', [
            '设置 → 远控体验 → 解码方式改为 自动 / VP8 / VP9 / AV1 / HEVC 五项，选择后只接收该编码格式，和游戏菜单里的编码器共用同一项设置。',
            '解码侧逐项核对：VP8／VP9 走 libvpx 软解，AV1 走系统解码器并有软解回退，HEVC 走系统硬解（日志 decoder_capabilities 会打印各格式可用性）。',
            '新增 HEVC 黑屏回退：只通告 HEVC 时若 10 秒收不到首帧，自动退回自动协商并写 codec_hevc_fallback 日志，不再一直黑屏。',
            '小版本号升到 2.6（versionCode 2060000）。'
          ])
          this.buildSection('2.5（2050000）· 键位缩放删除、编码器选择、自动旋转', [
            '虚拟手柄键位编辑修好缩放：单指拖动与双指捏合改为并行手势组，捏合不再被拖动吞掉；面板还提供“缩小/放大”按钮按 10% 调档。',
            '键位可以隐藏：选中键位后点“隐藏键位”，游戏态不再显示也不接收触摸，编辑态以半透明保留，随时“恢复显示”。',
            '游戏菜单新增编码器选择：自动 / VP8 / VP9 / AV1 / HEVC，选择后只向被控端通告这一种解码能力。',
            '连上并出画面后按远端画面方向自动旋转屏幕，退出远控恢复系统方向。',
            '小版本号升到 2.5（versionCode 2050000）。'
          ])
          this.buildSection('2.4（2040000）· 强制 H.265、延迟积压修正', [
            '悬浮设置 → 输入里去掉“手柄映射设置”，实体手柄继续纯直通。',
            '游戏模式下强制 H.265：只向被控端通告 H.265 解码能力，不再让对端选 VP9；配合硬解优先，避免 6K VP9 软解只有 8 帧、画面越积越慢。',
            '游戏模式 + 分辨率“自适应”时自动按 2K 取流：被控端原生 6016×3384 直接取流会让解码队列堆到 60 帧以上，表现为延迟忽高忽低。',
            '开启超分辨率后重连也会继续按 4K 取流，不再只在切换那一刻生效。',
            '小版本号升到 2.4（versionCode 2040000）。'
          ])
          this.buildSection('2.3（2030000）· 虚拟手柄键位编辑、超分与手柄设置', [
            '游戏菜单里的“手柄映射设置”换成“虚拟手柄键位修改”：点击后直接在画面上拖动虚拟手柄的每个键位调整位置，双指捏合调整大小，改完点“完成”保存，可一键恢复默认。',
            '设置 → 远控体验移除“虚拟手柄布局/编辑”入口，键位编辑统一收到游戏菜单里。',
            '连接信息“请求码率”改为按本地状态显示：自动显示“自动”，自定义时显示实际选定的 Mbps。',
            '远控体验新增“超分辨率”（关闭 / XEngine 硬件超分）：开启后请求远端 4K 输出，由系统 GPU 合成阶段做空间缩放；本机没有华为空间超分的开放接口，效果依赖设备 GPU 与系统版本，日志会记录 super_resolution 行。',
            '远控体验新增手柄设置：体感助手用手机陀螺仪模拟右摇杆微调；翻转 A/B、X/Y 交换确认与取消键、X 与 Y 键。',
            '小版本号升到 2.3（versionCode 2030000）。'
          ])
          this.buildSection('2.2（2020000）· 码率按 Mbps、音频 96 kHz、手柄菜单精简', [
            '移除“实体手柄映射”开关：实体手柄一律纯直通，不再提供键鼠映射入口。',
            '码率自定义改为 1–200 Mbps，滑杆直接显示 Mbps 数值，不再显示百分比。',
            '连接信息里的“请求码率比例”改为“请求码率”：自动时显示“自动”，自定义时显示对应 Mbps。',
            '新增音频采样率选项（自动 / 48 kHz / 96 kHz）：向被控端请求 96 kHz，播放端支持 96 kHz 输出（高于 48 kHz 的流按 48 kHz 解码后上采样）。',
            '小版本号升到 2.2（versionCode 2020000）。'
          ])
          this.buildSection('2.1（2010000）· 悬浮标收起态与自定义码率', [
            '收起游戏菜单后不再残留图标下方的长条：面板只在点手柄图标时弹出，关闭即完全隐藏。',
            '自定义码率修正：点“自定义”立即切到滑杆模式并给出提示，滑杆值即时下发；码率模式与百分比写入选项，重连后保持。',
            '小版本号升到 2.1（versionCode 2010000）。'
          ])
          this.buildSection('2.0（2000000）· 游戏悬浮标与画质控制', [
            '游戏悬浮标改为纯手柄图标的靠边悬浮按钮，尺寸与悬浮键盘按钮一致，不再显示“游戏”两字；支持拖动、贴边吸附，静置 6 秒自动半收进屏幕边缘，点一下唤出。',
            '悬浮标新增四项画质/指令：分辨率（自适应、1080P、2K、4K）、帧率（30、60、90、120、自定义 5–200）、码率（自动或自定义，左右滑动调节并实时显示预估码率）、指令（一键在远端启动 Steam 大屏模式）。',
            '开启游戏性能模式时自动切到 H.265 硬解（H.265 优先 + 硬解优先），退出游戏模式恢复原有解码设置。',
            '手机连接手柄时提示“手柄已连接”，断开时提示“手柄已断开”。',
            '大版本号升到 2.0（versionCode 2000000）。'
          ])
          this.buildSection('1.2（1020000）· 键盘输入与虚拟手柄修正', [
            '修复手机键盘选词、纠错时可能丢字：输入法只更新文本不回调时，失焦或收起键盘前自动补发未提交的尾部内容。',
            '虚拟手柄不再映射键盘按键，屏幕控件与物理手柄一致，直接按 XInput 原始状态转发到被控端。',
            '虚拟手柄布局继续支持自定义键位、位置与大小。',
            '版本号升到 1.2（versionCode 1020000）。'
          ])
          this.buildSection('1.1（1010000）· 手柄直通、虚拟手柄与解码', [
            '物理手柄不再做键鼠映射，改为原始状态直通；屏幕虚拟手柄同步改为直通，支持自定义键位、位置与大小（设置 → 远控体验 → 虚拟手柄布局）。',
            '新增解码方式设置：自动（优先硬解）、硬解优先、软解；H.264 / H.265 优先使用系统硬解，失败时自动回落软解。',
            '更新日志仅保留 KgdDesk 自有版本记录，不再显示上游历史条目。',
            '版本号按规则升到 1.1（versionCode 1010000）。'
          ])
          this.buildSection('1.0（1000000）· KgdDesk 首个版本', [
            '品牌与身份独立：应用名改为 KgdDesk，包名改为 com.kgd.kgddesk，替换全部图标与启动图，避免与原版识别混淆。',
            '新增实体手柄直通：蓝牙手柄按 XInput 原始状态实时转发到被控端。',
            '帧率档位调整为 30 / 60 / 90 / 120 FPS 与自定义 5–200 FPS；分辨率档位调整为自适应、1080p、2K、4K。',
            '连接稳定性：远端只发音频、长时间无画面时不再自动断开重连，改为持续刷新请求并提示检查被控端屏幕录制权限。'
          ])
        }
        .width('100%')
        .padding({ right: 4, bottom: 4 })
      }
      .width('100%')
      .layoutWeight(1)
      .scrollBar(BarState.Auto)
      .edgeEffect(EdgeEffect.Spring)

      if (this.settingsStyle) {
        SettingsAction({ label: translate('知道了', this.uiLanguage), tone: 'primary',
          onAction: () => { this.closeNotes() } }).alignSelf(ItemAlign.End)
      } else {
        Button(translate('知道了', this.uiLanguage))
        .constraintSize({ minHeight: 44 })
        .width('100%')
        .fontSize(15)
        .fontWeight(RustDeskTheme.FONT_WEIGHT_SEMI_BOLD)
        .fontColor(Color.White)
        .backgroundColor(RustDeskTheme.ACCENT)
        .borderRadius(7)
          .onClick(() => { this.closeNotes() })
          .attributeModifier(new ReadableButtonModifier(this.roundedRectButtons, 7, ButtonType.Capsule))
      }
    }
    .width('90%')
    .height('78%')
    .constraintSize({ maxWidth: 620 })
    .padding({ left: 22, right: 22, top: 22, bottom: 18 })
    .backgroundColor(this.settingsStyle ? settingsPalette(this.isDarkMode).surface :
      (this.isDarkMode ? RustDeskTheme.CARD_DARK : Color.White))
    .border({ width: 1, color: this.settingsStyle ? settingsPalette(this.isDarkMode).line :
      (this.isDarkMode ? RustDeskTheme.BORDER_DARK : '#E4EAF3') })
    .borderRadius(this.settingsStyle ? 16 : 10)
    .shadow({ radius: 24, color: '#26345A84', offsetX: 0, offsetY: 8 })
  }

  private closeNotes(): void {
    this.onClose()
    this.controller?.close()
  }

  @Builder
  buildSection(title: string, items: string[]) {
    Column({ space: 8 }) {
      Text(translate(title, this.uiLanguage))
        .fontSize(16)
        .fontWeight(RustDeskTheme.FONT_WEIGHT_SEMI_BOLD)
        .fontColor(this.isDarkMode ? RustDeskTheme.TEXT_PRIMARY_DARK : RustDeskTheme.TEXT_PRIMARY)
        .width('100%')

      ForEach(items, (item: string) => {
        Row({ space: 8 }) {
          Circle()
            .width(6)
            .height(6)
            .fill(RustDeskTheme.ACCENT)
            .margin({ top: 7 })
          Text(translate(item, this.uiLanguage))
            .layoutWeight(1)
            .fontSize(13)
            .lineHeight('21fp')
            .fontColor(this.isDarkMode ? RustDeskTheme.TEXT_SECONDARY_DARK : RustDeskTheme.TEXT_SECONDARY)
        }
        .width('100%')
        .alignItems(VerticalAlign.Top)
      }, (item: string) => item)
    }
    .width('100%')
    .alignItems(HorizontalAlign.Start)
    .padding(12)
    .backgroundColor(this.isDarkMode ? RustDeskTheme.SURFACE_MUTED_DARK : RustDeskTheme.SURFACE_MUTED)
    .borderRadius(8)
  }
}

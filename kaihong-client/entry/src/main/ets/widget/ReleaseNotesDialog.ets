import { RustDeskTheme } from '../theme/RustDeskTheme'
import { settingsPalette } from '../theme/SettingsSkin'

export const RELEASE_NOTES_VERSION: string = '1.0'
export const RELEASE_NOTES_BUILD: string = '10000000'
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
      Text('版本 1.0')
        .fontSize(22)
        .fontWeight(RustDeskTheme.FONT_WEIGHT_BOLD)
        .fontColor(this.isDarkMode ? RustDeskTheme.TEXT_PRIMARY_DARK : RustDeskTheme.TEXT_PRIMARY)
        .width('100%')
      Text('暂无更新日志')
        .fontSize(14)
        .fontColor(this.isDarkMode ? RustDeskTheme.TEXT_SECONDARY_DARK : RustDeskTheme.TEXT_SECONDARY)
        .width('100%')
      Button('关闭')
        .width('100%')
        .onClick(() => {
          this.controller?.close()
          this.onClose()
        })
    }
    .padding(20)
    .width('82%')
    .constraintSize({ maxWidth: 420 })
    .backgroundColor(this.isDarkMode ? settingsPalette(true).surface : settingsPalette(false).surface)
    .borderRadius(16)
  }
}

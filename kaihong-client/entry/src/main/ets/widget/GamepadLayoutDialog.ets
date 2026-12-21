@CustomDialog
export struct GamepadLayoutDialog {
  controller?: CustomDialogController
  build() {
    Column({ space: 12 }) {
      Text('虚拟手柄布局').fontSize(18).fontWeight(FontWeight.Bold)
      Button('关闭').onClick(() => { this.controller?.close() })
    }.padding(20).width('80%').backgroundColor('#FFFFFF').borderRadius(16)
  }
}

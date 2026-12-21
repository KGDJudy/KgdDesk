@CustomDialog
export struct FrameRateDialog {
  controller?: CustomDialogController
  initial: number = 60
  onSubmit: (fps: number) => void = () => {}
  @State value: string = ''

  aboutToAppear(): void {
    this.value = `${this.initial}`
  }

  build() {
    Column({ space: 12 }) {
      Text('自定义帧率').fontSize(18).fontWeight(FontWeight.Bold)
      TextInput({ text: this.value, placeholder: '输入 5-120 之间的帧率' })
        .type(InputType.Number)
        .onChange((v: string) => { this.value = v })
      Row({ space: 10 }) {
        Button('取消').layoutWeight(1).onClick(() => { this.controller?.close() })
        Button('确定').layoutWeight(1).onClick(() => {
          const fps: number = Number(this.value)
          if (fps >= 5 && fps <= 120) {
            this.onSubmit(fps)
            this.controller?.close()
          }
        })
      }.width('100%')
    }.padding(20).width('80%').backgroundColor('#FFFFFF').borderRadius(16)
  }
}

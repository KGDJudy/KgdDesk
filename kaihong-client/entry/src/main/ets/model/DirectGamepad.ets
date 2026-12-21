export class DirectGamepad {
  button(_device: number, _control: number, _down: boolean): void {}
  axis(_device: number, _axis: number, _x: number, _y: number): void {}
  releaseDevice(_device: number): void {}
  releaseAll(): void {}
  setFaceSwap(_swap: boolean): void {}
  setBitOverrides(_overrides: Map<number, number>): void {}
}

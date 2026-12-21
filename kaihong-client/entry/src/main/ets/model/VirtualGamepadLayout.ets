export interface GamepadControlLayout {
  id: string
  bit: number
  dx: number
  dy: number
  scale: number
  visible?: boolean
}

export class VirtualGamepadLayout {
  static load(): GamepadControlLayout[] { return [] }
  static save(_layout: GamepadControlLayout[]): void {}
  static reset(): void {}
  static bitOverrides(_layout: GamepadControlLayout[]): Map<number, number> { return new Map<number, number>() }
}

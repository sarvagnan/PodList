export interface Demo {
  readonly base: string
  readonly fixtures: string
  readonly stop: () => void
  readonly stopped: Promise<void>
}

export function startDemo(options?: {
  empty?: boolean
  large?: boolean
  largeSidebar?: boolean
  host?: string
  port?: number
}): Promise<Demo>

import { audioModule } from "./Effects.ts"

type Policy = {
  memory: WebAssembly.Memory
  resume_input(): number
  pl_resume(
    elapsed: number,
    paused: number,
    position: number,
    floor: number,
    ptr: number,
    count: number
  ): number
}

// Separate from the worklet so a paused or suspended audio context doesn't
// block a user-initiated Play. Prepare on pause, never delay play for a fetch.
export class ContextReplay {
  private policy?: Policy
  private pause: { time: number; position: number } | null = null
  private replayUntil = 0
  private boundaries: number[] = []

  async prepare() {
    if (this.policy) return
    const instance = new WebAssembly.Instance(await audioModule())
    this.policy = instance.exports as unknown as Policy
  }

  clear() {
    this.pause = null
    this.replayUntil = 0
    this.boundaries = []
  }

  onset(seconds: number) {
    if (!Number.isFinite(seconds) || seconds < 0) return
    if (this.boundaries.length === 64) this.boundaries.shift()
    this.boundaries.push(seconds)
  }

  remember(position: number, time = performance.now()) {
    if (!this.pause && position > this.replayUntil) {
      this.pause = { position, time }
      void this.prepare().catch(() => {})
    }
  }

  consume(position: number, floor: number, time = performance.now()) {
    const pause = this.pause
    this.pause = null
    const policy = this.policy
    if (!pause || !policy) return null
    const ptr = policy.resume_input()
    new Float64Array(policy.memory.buffer, ptr, 64).set(this.boundaries)
    const target = policy.pl_resume(
      (time - pause.time) / 1000,
      pause.position,
      position,
      floor,
      ptr,
      this.boundaries.length
    )
    if (target < 0) return null
    this.replayUntil = position
    return target
  }
}

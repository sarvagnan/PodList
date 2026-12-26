import type { Playing } from "@podlist/domain"
import type { CoreWasmClient } from "./CoreWasm.ts"

// One Device plays at a time. The rules are those of `packages/core/src/domain/playing/device.rs`,
// in core.wasm; the names here are those of its JSON. This brings them a clock and a network, as
// `packages/core/src/sync/playing.rs` does for the native apps. "What an app has to do" in
// docs/design/playing-across-devices.md says how the player uses it.

export type PlayingEvent =
  | { readonly _tag: "OnScreen"; readonly visible: boolean }
  /** The player here: at every change, and every 10 seconds or so while playing. */
  | { readonly _tag: "Player"; readonly item: Playing.Item | null; readonly playing: boolean }
  /** `canAsk` is false when no question can be shown, like for a media key. */
  | {
      readonly _tag: "Press"
      readonly button: Playing.Button
      readonly canAsk: boolean
      readonly exact: boolean
    }
  | { readonly _tag: "Choose"; readonly choice: PlayingChoice }
  | { readonly _tag: "Prepared" | "PrepareFailed"; readonly id: number }
  /** The sound of `Start` didn't come. */
  | { readonly _tag: "StartFailed"; readonly needsClick: boolean }
  | { readonly _tag: "Yielded"; readonly item: Playing.Item }
  | { readonly _tag: "WantsToResume"; readonly reason: "interruption" | "wake" }
  /** The output that played is gone, like headphones that were pulled out. A browser pauses by
   * itself then, and doesn't say it of a silent page. */
  | { readonly _tag: "OutputLost" }
  /** One `Rewind` or `RewindDropped` of that Playlist follows, whatever happens. */
  | { readonly _tag: "WantsToRewind"; readonly playlistId: string }
  | { readonly _tag: "Tick" }

export type PlayingChoice =
  | "moveHere"
  | "playHere"
  | "playThere"
  | "control"
  | "releaseControl"
  | "continueHere"
  | "jump"
  | "dismissJump"
  | "cancel"

export type PlayingNews =
  | { readonly _tag: "Connected" | "Disconnected" }
  | { readonly _tag: "Received"; readonly status: Playing.Status }
  | { readonly _tag: "Answered"; readonly id: number; readonly answer: Playing.Answer }
  | { readonly _tag: "Failed"; readonly id: number; readonly unavailable: boolean }
  /** What must still be said comes at once, also while another request is on its way. */
  | { readonly _tag: "Leaving" }

export type PlayingEffect =
  /** Load and buffer without sound, then answer `Prepared` or `PrepareFailed` with this id. */
  | { readonly _tag: "Prepare"; readonly id: number; readonly item: Playing.Item }
  /** Start sound now. Nothing else may. */
  | { readonly _tag: "Start"; readonly item: Playing.Item; readonly picked: boolean }
  | { readonly _tag: "Abandon"; readonly id: number }
  /** Pause, save the Position and listening time, switch the sleep timer off, answer `Yielded`. */
  | { readonly _tag: "PauseAndReport" }
  | { readonly _tag: "Do"; readonly button: Playing.Button }
  /** Go on with the oldest Rewind of that Playlist that waits, or forget it. */
  | { readonly _tag: "Rewind" | "RewindDropped"; readonly playlistId: string }
  | { readonly _tag: "Tell"; readonly message: PlayingMessage }

export type PlayingMessage =
  | { readonly _tag: "CannotPlayHere" }
  | {
      readonly _tag: "Moved" | "CannotPlayThere" | "NeedsClick" | "Changed" | "NoAnswer"
      readonly name: string
    }

export interface PlayingOther {
  readonly id: string
  readonly name: string
  readonly kind: "pwa" | "desktop" | "android" | "web"
  readonly item: Playing.Item
  /** When `item` had its Position. While playing, it has gone on since. */
  readonly asOf: number
  readonly heardAt: number
}

export type PlayingBar =
  | { readonly _tag: "Nothing" }
  | {
      readonly _tag: "PlayingOn"
      readonly device: PlayingOther
      readonly playing: boolean
      readonly controlling: boolean
      readonly canControl: boolean
      readonly waiting: boolean
    }
  | { readonly _tag: "Lost"; readonly device: PlayingOther }
  | {
      readonly _tag: "RecentlyPlayed"
      readonly name: string
      readonly episodeId: string
      readonly position: number
      readonly at: number
    }

/** Times are milliseconds since the epoch. */
export interface PlayingView {
  /** False on an older server, without one, and offline: hide everything about it. */
  readonly available: boolean
  readonly bar: PlayingBar
  readonly question: {
    readonly name: string
    /** The same Episode in the same Playlist. */
    readonly sameEpisode: boolean
    readonly here: Playing.Item
    readonly there: Playing.Item
  } | null
  readonly moving: boolean
  readonly offer: Playing.Status["offer"]
}

/** What there is without other Devices. */
export const nothingPlaying: PlayingView = {
  available: false,
  bar: { _tag: "Nothing" },
  question: null,
  moving: false,
  offer: null
}

export interface PlayingRequest {
  readonly id: number
  readonly action: { readonly _tag: Playing.Request["_tag"] }
}

export interface PlayingStep {
  readonly effects: ReadonlyArray<PlayingEffect>
  readonly requests: ReadonlyArray<PlayingRequest>
  readonly view: PlayingView
  readonly wantsConnection: boolean
  readonly wakeAt: number | null
}

export interface PlayingRules {
  step(
    at: number,
    input: { readonly event: PlayingEvent } | { readonly news: PlayingNews }
  ): PlayingStep
  dispose(): void
}

export function createPlayingRules(
  core: Pick<CoreWasmClient, "call">,
  deviceId: string,
  instance: string
): PlayingRules {
  const { handle } = core.call<{ handle: number }>("playing_create", { deviceId, instance })
  return {
    step: (at, input) => core.call("playing_step", { handle, at, input }),
    dispose: () => {
      core.call("playing_dispose", { handle })
    }
  }
}

export interface PlayingHost {
  /** Do this, in this order. A `Start` after a click is still inside that click. */
  perform(effect: PlayingEffect): void
  show(view: PlayingView): void
}

/** What the live connection has to do for it. `LiveConnection` takes one. */
export interface PlayingLink {
  /** Added to the query of `/api/live`. */
  readonly query: Readonly<Record<string, string>>
  connected(): void
  disconnected(): void
  /** A `Playing` message. */
  received(status: Playing.Status): void
  /** Called when a person needs the connection now. */
  onWanted(wanted: () => void): void
}

type Ask = (body: string) => Promise<Response>

const askServer: Ask = (body) =>
  fetch("/api/playing", {
    method: "POST",
    headers: { "content-type": "application/json" },
    body,
    // The last word may be said while the page closes.
    keepalive: true,
    // A takeover waits up to 3 seconds for the other Device.
    signal: AbortSignal.timeout(8_000)
  })

/**
 * One for each tab, kept as long as it. Without its rules, which are in core.wasm, it keeps what
 * it is told until `begin`.
 */
export class PlayingClient implements PlayingLink {
  readonly query: Readonly<Record<string, string>>
  private rules: PlayingRules | null = null
  private readonly host: PlayingHost
  private readonly ask: Ask
  private readonly who: { readonly deviceId: string; readonly instance: string }
  private readonly inputs: Array<Parameters<PlayingRules["step"]>[1]> = []
  private busy = false
  private stopped = false
  private asked: Promise<void> = Promise.resolve()
  private timer: ReturnType<typeof setTimeout> | undefined
  private wanted: () => void = () => {}
  private shown = ""
  private last = nothingPlaying
  private readonly clock = { now: 0, steady: performance.now(), wall: Date.now() }

  constructor(options: {
    readonly core?: Pick<CoreWasmClient, "call">
    readonly deviceId: string
    readonly host: PlayingHost
    readonly ask?: Ask
  }) {
    this.who = { deviceId: options.deviceId, instance: crypto.randomUUID() }
    this.query = { protocol: "13", ...this.who }
    this.host = options.host
    this.ask = options.ask ?? askServer
    if (options.core) this.begin(options.core)
  }

  begin(core: Pick<CoreWasmClient, "call">) {
    if (this.stopped || this.rules !== null) return
    this.rules = createPlayingRules(core, this.who.deviceId, this.who.instance)
    this.carryOutAll()
  }

  /** Something happened in the player. What follows from it is done before this returns. */
  send(event: PlayingEvent) {
    if (
      event._tag === "Press" ||
      event._tag === "WantsToResume" ||
      (event._tag === "OnScreen" && event.visible)
    )
      this.wanted()
    this.input({ event })
  }

  /** The last view that was shown. */
  view(): PlayingView {
    return this.last
  }

  /**
   * The host hears nothing more. If playback was here, the server is told that it paused, also when
   * the page is closing.
   */
  stop() {
    if (this.stopped) return
    this.stopped = true
    clearTimeout(this.timer)
    if (this.rules !== null) {
      // From within a call to the host the rules are at rest too, so this is never halfway a step.
      const { requests } = this.rules.step(this.now(), { news: { _tag: "Leaving" } })
      for (const request of requests) void this.request(request)
      this.rules.dispose()
      this.rules = null
    }
    this.inputs.length = 0
  }

  connected() {
    this.input({ news: { _tag: "Connected" } })
  }

  disconnected() {
    this.input({ news: { _tag: "Disconnected" } })
  }

  received(status: Playing.Status) {
    this.input({ news: { _tag: "Received", status } })
  }

  onWanted(wanted: () => void) {
    this.wanted = wanted
  }

  /** Never goes back, and goes on while the computer sleeps. */
  private now() {
    const clock = this.clock
    const [steady, wall] = [performance.now(), Date.now()]
    clock.now += Math.max(steady - clock.steady, wall - clock.wall, 0)
    clock.steady = steady
    clock.wall = wall
    return Math.round(clock.now)
  }

  private input(input: Parameters<PlayingRules["step"]>[1]) {
    if (this.stopped) return
    this.inputs.push(input)
    this.carryOutAll()
  }

  private carryOutAll() {
    // An effect may be answered at once. Finish the others first.
    if (this.busy || this.rules === null) return
    this.busy = true
    try {
      for (let next = this.inputs.shift(); next; next = this.inputs.shift()) {
        if (this.stopped) return
        this.carryOut(this.rules, next)
      }
    } finally {
      this.busy = false
    }
  }

  private carryOut(rules: PlayingRules, input: Parameters<PlayingRules["step"]>[1]) {
    const at = this.now()
    const { effects, requests, view, wakeAt } = rules.step(at, input)
    for (const effect of effects) {
      // The one before may have stopped it.
      if (this.stopped) return
      this.host.perform(effect)
    }
    if (this.stopped) return
    for (const request of requests)
      this.asked = this.asked.then(() => (this.stopped ? undefined : this.request(request)))
    clearTimeout(this.timer)
    if (wakeAt !== null)
      this.timer = setTimeout(
        () => {
          this.input({ event: { _tag: "Tick" } })
        },
        // Timers may stop while the computer sleeps, so look at the clock now and then.
        Math.min(Math.max(wakeAt - at, 1), 5_000)
      )
    const shown = JSON.stringify(view)
    if (shown === this.shown) return
    this.shown = shown
    this.last = { ...view, bar: sinceEpoch(view.bar, Date.now() - at) }
    this.host.show(this.last)
  }

  private async request({ id, action }: PlayingRequest) {
    let news: PlayingNews
    try {
      const response = await this.ask(JSON.stringify({ ...this.who, ...action }))
      news = response.ok
        ? { _tag: "Answered", id, answer: (await response.json()) as Playing.Answer }
        : { _tag: "Failed", id, unavailable: response.status === 404 || response.status === 501 }
    } catch {
      news = { _tag: "Failed", id, unavailable: false }
    }
    if (!this.stopped) this.input({ news })
  }
}

function sinceEpoch(bar: PlayingBar, offset: number): PlayingBar {
  switch (bar._tag) {
    case "Nothing":
      return bar
    case "RecentlyPlayed":
      return { ...bar, at: bar.at + offset }
    case "PlayingOn":
    case "Lost": {
      const { asOf, heardAt } = bar.device
      return {
        ...bar,
        device: { ...bar.device, asOf: asOf + offset, heardAt: heardAt + offset }
      }
    }
  }
}

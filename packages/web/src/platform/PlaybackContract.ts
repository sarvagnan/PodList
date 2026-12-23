import type { CoreWasmClient } from "./CoreWasm.ts"

// The shared playback decisions of `packages/core/src/domain/playback_contract.rs`, which
// says what a transport and its adapter owe. The names here are those of its JSON.
// `Playback.ts` is the adapter and `Player.ts` the transport.

/** `Output` counts seconds of sound; `anchor` says where in the Episode that is. */
export type TransportTime =
  | { readonly _tag: "Source"; readonly seconds: number }
  | {
      readonly _tag: "Output"
      readonly seconds: number
      readonly anchor: { readonly output: number; readonly source: number; readonly rate: number }
    }

export type FailureReason = "network" | "media" | "output"

export type TransportEvent =
  | { readonly _tag: "Buffering" }
  | {
      readonly _tag: "State"
      readonly position: TransportTime
      readonly duration: number | null
      readonly playing: boolean
    }
  | {
      readonly _tag: "Interrupted"
      readonly failure: "connection" | "truncated" | { readonly status: number }
      readonly retryAfterMillis: number | null
    }
  | { readonly _tag: "Recovered" }
  | {
      readonly _tag: "Failed"
      readonly reason: FailureReason
      readonly position: TransportTime | null
    }
  | { readonly _tag: "Ended" }

export type SleepRequest =
  | { readonly _tag: "After"; readonly seconds: number }
  | { readonly _tag: "ChapterEnd"; readonly starts: ReadonlyArray<number> }
  | { readonly _tag: "EpisodeEnd" }

export type PlaybackInput =
  | {
      readonly _tag: "Load"
      readonly episodeId: string
      readonly playlistId: string
      readonly position: number
      readonly speed: number
      readonly duration: number | null
      readonly playedThreshold: number | null
      readonly play: boolean
    }
  | { readonly _tag: "Play" | "Pause" | "Tick" | "Stop" }
  /** `Flush` only reports what hasn't been. `MarkedUnplayed` listens for the finish again. */
  | { readonly _tag: "Flush" | "MarkedUnplayed" }
  /** The feed's duration and the Played threshold, when they arrive late or change. */
  | {
      readonly _tag: "SetDetails"
      readonly duration: number | null
      readonly playedThreshold: number | null
    }
  /** Goes where another Device listened to, without reporting it. Ignored while playing. */
  | { readonly _tag: "AdoptPosition"; readonly position: number }
  | { readonly _tag: "Seek"; readonly position: number }
  | { readonly _tag: "SetSpeed"; readonly speed: number }
  | { readonly _tag: "SetSleep"; readonly sleep: SleepRequest | null }
  | { readonly _tag: "Transport"; readonly command: number; readonly event: TransportEvent }

export interface EntryRef {
  readonly episodeId: string
  readonly playlistId: string
}

/** Those with a `command` are for the transport, the others for the adapter. */
export type PlaybackEffect =
  | ({
      readonly _tag: "Load"
      readonly command: number
      readonly position: number
      readonly speed: number
      readonly play: boolean
    } & EntryRef)
  | { readonly _tag: "Play" | "Pause" | "Stop"; readonly command: number }
  | { readonly _tag: "Seek"; readonly command: number; readonly position: number }
  | { readonly _tag: "SetSpeed"; readonly command: number; readonly speed: number }
  | { readonly _tag: "Retry"; readonly delayMillis: number }
  | ({
      readonly _tag: "ReportPosition"
      readonly position: number
      readonly listenedSeconds: number
    } & EntryRef)
  | ({ readonly _tag: "RecordListening"; readonly listenedSeconds: number } & EntryRef)
  | ({ readonly _tag: "MarkPlayed" | "Advance" } & EntryRef)

export interface PlaybackStatus extends EntryRef {
  readonly load: number
  readonly position: number
  readonly duration: number | null
  readonly speed: number
  readonly playing: boolean
  readonly buffering: boolean
  readonly finished: boolean
  readonly ended: boolean
  readonly failure: FailureReason | null
  readonly sleep:
    | { readonly _tag: "Until"; readonly at: number }
    | { readonly _tag: "ChapterEnd"; readonly position: number }
    | { readonly _tag: "EpisodeEnd" }
    | null
}

export interface PrefetchInput {
  readonly bufferedTo: number
  readonly skipOutro: number
  readonly metered: boolean
}

export interface PlaybackContract {
  /** `at` is whole milliseconds since the epoch. Carry out the effects in order. */
  apply(
    at: number,
    input: PlaybackInput
  ): { readonly effects: ReadonlyArray<PlaybackEffect>; readonly status: PlaybackStatus | null }
  prefetch(at: number, input: PrefetchInput): "fetch" | "wait" | "cancel"
  /** Frees it. Apply `Stop` first to get the last reports. */
  dispose(): void
}

/** One for each transport, kept as long as it: command numbers must never repeat. */
export function createPlaybackContract(core: Pick<CoreWasmClient, "call">): PlaybackContract {
  const { handle } = core.call<{ handle: number }>("playback_contract_create")
  return {
    apply: (at, input) => core.call("playback_contract_apply", { handle, at, input }),
    prefetch: (at, input) => core.call("playback_contract_prefetch", { handle, at, input }),
    dispose: () => {
      core.call("playback_contract_dispose", { handle })
    }
  }
}

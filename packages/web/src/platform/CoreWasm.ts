import wasmUrl from "./core.wasm?url&no-inline"

interface CoreWasmExports extends WebAssembly.Exports {
  memory: WebAssembly.Memory
  podlist_alloc(len: number): number
  podlist_dealloc(ptr: number, len: number): void
  podlist_out_ptr(): number
  podlist_out_len(): number
  podlist_call(opPtr: number, opLen: number, reqPtr: number, reqLen: number): number
}

const encoder = new TextEncoder()
const decoder = new TextDecoder()

export interface CoreWasmClient {
  call<T>(op: string, payload?: unknown): T
  version(): { protocolVersion: number; crateVersion: string }
  foldMentions(text: string): string
  parsePodListLink(
    raw: string
  ):
    | { kind: "episode" | "view" | "playlist"; id: string }
    | { kind: "podcast"; feedUrl: string }
    | null
  parseOpml(bytes: Uint8Array): ReadonlyArray<{ feedUrl: string; title: string }>
  writeOpml(podcasts: ReadonlyArray<{ feedUrl: string; title: string }>): string
  parseId3Chapters(bytes: Uint8Array): ReadonlyArray<{
    start: number
    title: string
    artwork: { url: string } | null
    url: string | null
  }>
  parseFeed(xml: string): unknown
  applyChange<TState>(state: TState, change: unknown, at: number): TState
  inverseChanges<TChange>(before: unknown, change: unknown, at: number): ReadonlyArray<TChange>
  compileView(input: {
    filter: unknown
    sort: string
    limit: number | null
    now: number
    useFts5?: boolean
    allSubscribed?: boolean
  }): { sql: string; params: ReadonlyArray<string | number> }
  resolveAudioSettings(
    current: unknown,
    subscriptionId: string,
    legacyBoost?: boolean
  ): {
    trimSilence: string
    normalizeVolume: boolean
    enhanceSpeech: string
    monoAudio: boolean
    volumeBoost: boolean
  }
  requiredProtocolVersion(tags: ReadonlyArray<string>): number
  isFinished(position: number, duration: number | null, threshold: number | null): boolean
}

function wrapInstance(instance: WebAssembly.Instance): CoreWasmClient {
  const exports = instance.exports as CoreWasmExports

  const call = <T>(op: string, payload: unknown = {}): T => {
    const opBytes = encoder.encode(op)
    const reqBytes = encoder.encode(JSON.stringify(payload))
    const opPtr = exports.podlist_alloc(opBytes.length)
    const reqPtr = exports.podlist_alloc(reqBytes.length)
    try {
      new Uint8Array(exports.memory.buffer, opPtr, opBytes.length).set(opBytes)
      new Uint8Array(exports.memory.buffer, reqPtr, reqBytes.length).set(reqBytes)
      const status = exports.podlist_call(opPtr, opBytes.length, reqPtr, reqBytes.length)
      const outPtr = exports.podlist_out_ptr()
      const outLen = exports.podlist_out_len()
      const outText = decoder.decode(new Uint8Array(exports.memory.buffer, outPtr, outLen))
      const parsed = JSON.parse(outText) as T & { error?: string }
      if (status !== 0) {
        throw new Error(parsed.error ?? `podlist-core-wasm error (${op})`)
      }
      return parsed
    } finally {
      exports.podlist_dealloc(opPtr, opBytes.length)
      exports.podlist_dealloc(reqPtr, reqBytes.length)
    }
  }

  return {
    call,
    version: () => call("version", {}),
    foldMentions: (text) => call<{ folded: string }>("fold_mentions", { text }).folded,
    parsePodListLink: (raw) => call("parse_podlist_link", { raw }),
    parseOpml: (bytes) => call("parse_opml", { bytes: Array.from(bytes) }),
    writeOpml: (podcasts) => call<{ xml: string }>("write_opml", { podcasts }).xml,
    parseId3Chapters: (bytes) => call("parse_id3_chapters", { bytes: Array.from(bytes) }),
    parseFeed: (xml) => call("parse_feed", { xml }),
    applyChange: (state, change, at) => call("apply_change", { state, change, at }),
    inverseChanges: (before, change, at) => call("inverse_changes", { before, change, at }),
    compileView: (input) => call("compile_view", input),
    resolveAudioSettings: (current, subscriptionId, legacyBoost = false) =>
      call("resolve_audio_settings", { current, subscriptionId, legacyBoost }),
    requiredProtocolVersion: (tags) =>
      call<{ version: number }>("required_protocol_version", { tags }).version,
    isFinished: (position, duration, threshold) =>
      call<{ finished: boolean }>("is_finished", { position, duration, threshold }).finished
  }
}

let readyClient: CoreWasmClient | undefined
let loading: Promise<CoreWasmClient> | undefined

/** Returns the initialized Rust WASM core synchronously once loaded. */
export function getCoreWasm(): CoreWasmClient | undefined {
  return readyClient
}

/** Loads and instantiates `core.wasm` (singleton). */
export function initCoreWasm(): Promise<CoreWasmClient> {
  if (readyClient) return Promise.resolve(readyClient)
  return (loading ??= fetch(wasmUrl)
    .then(async (response) => {
      const bytes = await response.arrayBuffer()
      const { instance } = await WebAssembly.instantiate(bytes, {})
      readyClient = wrapInstance(instance)
      return readyClient
    })
    .catch((error) => {
      loading = undefined
      throw error
    }))
}

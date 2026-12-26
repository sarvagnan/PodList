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
  foldMentionsBatch(texts: ReadonlyArray<string>): ReadonlyArray<string>
  parsePodListLink(
    raw: string
  ):
    | { kind: "episode" | "view" | "playlist"; id: string }
    | { kind: "podcast"; feedUrl: string }
    | null
  decodeOpml(bytes: Uint8Array): string
  parseOpml(bytes: Uint8Array): ReadonlyArray<{ feedUrl: string; title: string }>
  parseOpmlXml(xml: string): ReadonlyArray<{ feedUrl: string; title: string }>
  writeOpml(podcasts: ReadonlyArray<{ feedUrl: string; title: string }>): string
  parseId3Chapters(bytes: Uint8Array): ReadonlyArray<{
    start: number
    title: string
    artwork: { url: string } | null
    url: string | null
  }>
  id3TagByteLength(bytes: Uint8Array): number | null
  parseJsonChapters(raw: string): ReadonlyArray<{
    start: number
    title: string
    artwork: { url: string } | null
    url: string | null
  }>
  plainShowNotes(html: string): string
  parseFeed(xml: string): unknown
  applyChange<TState>(state: TState, change: unknown, at: number): TState
  applyOperations<TState>(state: TState, operations: ReadonlyArray<unknown>): TState
  inverseChanges<TChange>(before: unknown, change: unknown, at: number): ReadonlyArray<TChange>
  compileView(input: {
    filter: unknown
    sort: string
    limit: number | null
    now: number
    useFts5?: boolean
    allSubscribed?: boolean
  }): { sql: string; params: ReadonlyArray<string | number> }
  compileViewCount(input: {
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
    trimSilence: "off" | "gentle" | "balanced" | "aggressive"
    normalizeVolume: boolean
    enhanceSpeech: "off" | "light" | "strong"
    monoAudio: boolean
    volumeBoost: boolean
  }
  minimumProtocolVersion(tag: string): number | null
  requiredProtocolVersion(tags: ReadonlyArray<string>): number
  unknownOperations(operations: ReadonlyArray<unknown>): ReadonlyArray<string>
  isFinished(position: number, duration: number | null, threshold: number | null): boolean
  listeningSample(
    before: { at: number; position: number } | null,
    after: { at: number; position: number },
    speed: number,
    offsetMinutes: number
  ): ReadonlyArray<{ day: string; seconds: number }>
  listeningStatsWithBounds(input: {
    log: Record<string, Record<string, number>>
    played: ReadonlyArray<{ at: number; source: unknown }>
    localNow: string
    nowMs: number
    weekStartMs: number
    monthStartMs: number
  }): {
    totals: ReadonlyArray<{ seconds: number; finished: number }>
    days: ReadonlyArray<{ day: string; seconds: number }>
    streak: number
    podcasts: ReadonlyArray<[string, number]>
  }
  planDownloads(input: {
    rules: ReadonlyArray<unknown>
    episodes: ReadonlyArray<unknown>
    stored: ReadonlyArray<unknown>
  }): { fetch: ReadonlyArray<string>; discard: ReadonlyArray<string> }
  playbackShouldReport(position: number, last: number, finished: boolean, pending: boolean): boolean
  playbackHoldLoaded(playing: boolean, finished: boolean, ended: boolean): boolean
  playbackAtAudioEnd(sleepAtEnd: boolean, hasNext: boolean): "sleep" | "advance" | "stop"
  playbackSourceCandidates(
    url: string,
    proxy: string | null,
    boost: boolean
  ): Array<{ url: string; boost: boolean }>
  resolveArtworkLevels<T>(
    chapter: T | null | undefined,
    episode: T | null | undefined,
    podcast: T | null | undefined
  ): { value: T | null; level: "chapter" | "episode" | "podcast" | null }
  chapterAtPosition<TChapter>(
    chapters: ReadonlyArray<TChapter>,
    position: number | null
  ): TChapter | null
  feedPollDecision(input: {
    checkedAt: number | null
    failures: number
    now: number
    intervalMillis: number
  }): { due: boolean; nextCheckAt: number | null }
  matchEpisodes(input: {
    incoming: ReadonlyArray<{ guid: string; audioUrl: string; title: string; published: number }>
    stored: ReadonlyArray<{
      id: string
      guid: string
      audioUrl: string
      title: string
      published: number
    }>
    completeFeed: boolean
  }): ReadonlyArray<string | null>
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
    foldMentionsBatch: (texts) => call("fold_mentions_batch", { texts }),
    parsePodListLink: (raw) => call("parse_podlist_link", { raw }),
    decodeOpml: (bytes) => call<{ xml: string }>("decode_opml", { bytes: Array.from(bytes) }).xml,
    parseOpml: (bytes) => call("parse_opml", { bytes: Array.from(bytes) }),
    parseOpmlXml: (xml) => call("parse_opml", { xml }),
    writeOpml: (podcasts) => call<{ xml: string }>("write_opml", { podcasts }).xml,
    parseId3Chapters: (bytes) => call("parse_id3_chapters", { bytes: Array.from(bytes) }),
    id3TagByteLength: (bytes) =>
      call<{ length: number | null }>("id3_tag_byte_length", { bytes: Array.from(bytes) }).length,
    parseJsonChapters: (raw) => call("parse_json_chapters", { raw }),
    plainShowNotes: (html) => call<{ text: string }>("plain_show_notes", { html }).text,
    parseFeed: (xml) => call("parse_feed", { xml }),
    applyChange: (state, change, at) => call("apply_change", { state, change, at }),
    applyOperations: (state, operations) => call("apply_operations", { state, operations }),
    inverseChanges: (before, change, at) => call("inverse_changes", { before, change, at }),
    compileView: (input) => call("compile_view", input),
    compileViewCount: (input) => call("compile_view_count", input),
    resolveAudioSettings: (current, subscriptionId, legacyBoost = false) =>
      call("resolve_audio_settings", { current, subscriptionId, legacyBoost }),
    minimumProtocolVersion: (tag) =>
      call<{ version: number | null }>("minimum_protocol_version", { tag }).version,
    requiredProtocolVersion: (tags) =>
      call<{ version: number }>("required_protocol_version", { tags }).version,
    unknownOperations: (operations) => call("unknown_operations", { operations }),
    isFinished: (position, duration, threshold) =>
      call<{ finished: boolean }>("is_finished", { position, duration, threshold }).finished,
    listeningSample: (before, after, speed, offsetMinutes) =>
      call("listening_sample", { before, after, speed, offsetMinutes }),
    listeningStatsWithBounds: (input) => call("listening_stats_with_bounds", input),
    planDownloads: (input) => call("plan_downloads", input),
    playbackShouldReport: (position, last, finished, pending) =>
      call<{ shouldReport: boolean }>("playback_should_report", {
        position,
        last,
        finished,
        pending
      }).shouldReport,
    playbackHoldLoaded: (playing, finished, ended) =>
      call<{ hold: boolean }>("playback_hold_loaded", { playing, finished, ended }).hold,
    playbackAtAudioEnd: (sleepAtEnd, hasNext) =>
      call("playback_at_audio_end", { sleepAtEnd, hasNext }),
    playbackSourceCandidates: (url, proxy, boost) =>
      call("playback_source_candidates", { url, proxy, boost }),
    resolveArtworkLevels: (chapter, episode, podcast) =>
      call("resolve_artwork_levels", {
        chapter: chapter ?? null,
        episode: episode ?? null,
        podcast: podcast ?? null
      }),
    chapterAtPosition: (chapters, position) => call("chapter_at_position", { chapters, position }),
    feedPollDecision: (input) => call("feed_poll_decision", input),
    matchEpisodes: (input) => call("match_episodes", input)
  }
}

let ready: CoreWasmClient | undefined
let loading: Promise<CoreWasmClient> | undefined
let failed = false

/** Returns the initialized Rust WASM core synchronously once loaded. */
export const getCoreWasm = () => ready

// Bound silence before headers and during the download. A slow transfer that keeps
// making progress can take longer, and compilation on a slow CPU has no deadline.
async function downloadCore() {
  const controller = new AbortController()
  const watch = () => setTimeout(() => controller.abort(), 10_000)
  let timer = watch()
  try {
    const response = await fetch(wasmUrl, { signal: controller.signal })
    if (!response.ok || !response.body) throw new Error(`core.wasm: HTTP ${response.status}`)
    const stream = response.body.pipeThrough(
      new TransformStream({
        transform(chunk, output) {
          clearTimeout(timer)
          timer = watch()
          output.enqueue(chunk)
        }
      })
    )
    return await new Response(stream).arrayBuffer()
  } finally {
    clearTimeout(timer)
  }
}

/** Share each attempt, including its failure, until a caller explicitly retries. */
export function initCoreWasm({ retry = true } = {}): Promise<CoreWasmClient> {
  if (loading && (!failed || !retry)) return loading
  failed = false
  loading = downloadCore()
    .then(async (bytes) => {
      const { instance } = await WebAssembly.instantiate(bytes, {})
      const client = wrapInstance(instance)
      ready = client
      return client
    })
    .catch((error) => {
      failed = true
      throw error
    })
  return loading
}

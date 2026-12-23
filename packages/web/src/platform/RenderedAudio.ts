// EXPERIMENT (pod-5dio.15), off unless `experimentalRenderer` is on. A media element whose audio
// is decoded with WebCodecs and sped up by the shared Rust renderer in an AudioWorklet, instead of
// by the browser. docs/performance/browser-renderer.md has its measurements and limits.
//
// It is a real <audio> element with its playback replaced, so whenever the renderer can't do
// something the replacement is taken off and the element itself plays on from there: hosts
// without CORS, effects and Volume Boost (which need the element's own output), formats that
// WebCodecs lacks, and any failure.
import processorUrl from "./render-worklet.js?url&no-inline"
import type { RenderReply, RenderRequest } from "./render.worker.ts"
import wasmUrl from "./render.wasm?url&no-inline"

export interface RenderOptions {
  /** Where the sound goes: the speakers, unless a test wants it. */
  readonly connect?: (node: AudioNode, context: AudioContext) => void
  /** How far into a remote MP3 to start, in seconds. Further on, the element plays it. */
  readonly farSeconds?: number
  /** Why the element took over. */
  readonly onDirect?: (reason: string) => void
}

/** What the worklet says about frame `frame` of the context: it plays source second `seconds`. */
interface Report {
  readonly turn: number
  readonly state: "playing" | "waiting" | "ended"
  readonly frame: number
  readonly seconds: number | null
  readonly speed: number
}

export const supportsRendering = () =>
  typeof AudioWorkletNode !== "undefined" &&
  typeof WebAssembly !== "undefined" &&
  typeof AudioDecoder !== "undefined"

/** Without permission to play, `resume` never answers. */
const resumeMillis = 5_000

let compiled: Promise<WebAssembly.Module> | undefined
const renderModule = () =>
  (compiled ??= fetch(wasmUrl)
    .then(async (response) => WebAssembly.compile(await response.arrayBuffer()))
    .catch((error) => {
      compiled = undefined
      throw error
    }))

interface Graph {
  readonly context: AudioContext
  readonly node: AudioWorkletNode
}

export function renderedAudio(options: RenderOptions = {}): HTMLAudioElement {
  const element = document.createElement("audio")
  if (!supportsRendering()) return element

  let url = ""
  let rate = 1
  let duration = Number.NaN
  let paused = true
  let ended = false
  let seeking = false
  let readyState = 0
  /** Where to start, or where the current turn started. */
  let target = 0
  let turn = 0
  let worker: Worker | null = null
  let graph: Graph | null = null
  /** The last reports, oldest first: rendered audio takes a moment to be heard. */
  let reports: Array<Report> = []
  /** What was last told, so that a new estimate never goes back. */
  let latest = 0
  let toldAt = 0
  /** Why no more audio comes, while there is still some to play. */
  let lost: string | null = null
  let ending: ReturnType<typeof setTimeout> | undefined
  let waiters: Array<{ resolve: () => void; reject: (error: unknown) => void }> = []

  const fire = (name: string) => element.dispatchEvent(new Event(name))
  const send = (message: RenderRequest, transfer: Array<Transferable> = []) =>
    worker?.postMessage(message, transfer)

  /** The context time of what is being heard now. */
  const heardAt = (context: AudioContext) =>
    context.currentTime - (context.outputLatency || context.baseLatency || 0)

  const position = () => {
    if (!graph || seeking) return target
    const frame = heardAt(graph.context) * graph.context.sampleRate
    while (reports[1] && reports[1].frame <= frame) reports.shift()
    const report = reports[0]
    if (!report || report.seconds === null) return Math.max(target, latest)
    const passed = (frame - report.frame) / graph.context.sampleRate
    const moving = report.state === "playing" ? Math.max(0, passed) * report.speed : 0
    // The next report may already say where this stretch ends.
    const limit = reports[1]?.seconds ?? Infinity
    latest = Math.max(latest, Math.min(report.seconds + moving, limit))
    return latest
  }

  // WebKit refuses a context that has yet to make a sound, or is about to close.
  const rest = () => void graph?.context.suspend().catch(() => undefined)

  const release = () => {
    clearTimeout(ending)
    worker?.terminate()
    worker = null
    reports = []
    const old = graph
    graph = null
    if (!old) return
    old.node.port.onmessage = null
    old.node.disconnect()
    void old.context.close().catch(() => undefined)
  }

  const settle = (error?: unknown) => {
    const waiting = waiters
    waiters = []
    for (const { resolve, reject } of waiting) {
      if (error === undefined) resolve()
      else reject(error)
    }
  }

  /** Takes the replacement off and has the element play from here. */
  const direct = (reason: string) => {
    if (!Object.hasOwn(element, "play")) return
    const from = position()
    release()
    for (const name of Object.keys(replaced)) Reflect.deleteProperty(element, name)
    options.onDirect?.(reason)
    element.playbackRate = rate
    if (!url) return
    element.src = url
    if (from > 0) element.currentTime = from
    if (paused) return
    element.play().then(() => settle(), settle)
  }

  const heard = (report: Report) => {
    if (report.turn !== turn || !graph) return
    const context = graph.context
    if (report.state === "ended") {
      const left = report.frame / context.sampleRate - heardAt(context)
      ending = setTimeout(() => finish(report.seconds ?? target), Math.max(0, left * 1000))
      return
    }
    const before = reports.at(-1)?.state
    reports.push(report)
    if (report.state === "waiting") {
      if (lost !== null) return direct(lost)
      readyState = 2
      fire("waiting")
      return
    }
    readyState = 4
    if (before !== "playing") {
      fire("playing")
      settle()
    }
    if (performance.now() - toldAt > 240) tell()
  }

  const tell = () => {
    toldAt = performance.now()
    // The duration from the file's header can be a guess.
    duration = Math.max(duration, position())
    fire("timeupdate")
  }

  const finish = (at: number) => {
    if (paused || ended) return
    ended = true
    paused = true
    latest = at
    reports = []
    duration = at
    rest()
    fire("durationchange")
    tell()
    fire("pause")
    fire("ended")
  }

  const seek = (seconds: number) => {
    clearTimeout(ending)
    target = Math.max(0, Math.min(seconds, duration || Infinity))
    latest = target
    reports = []
    ended = false
    if (lost !== null) return direct(lost)
    if (!graph) return
    seeking = true
    readyState = 1
    turn++
    graph.node.port.postMessage({ turn }, [])
    send({ turn, at: target })
    fire("seeking")
  }

  const build = async (opened: { rate: number; channels: number; duration: number | null }) => {
    const mine = worker
    const module = await renderModule()
    if (mine !== worker) return
    const context = new AudioContext({ sampleRate: opened.rate, latencyHint: "playback" })
    try {
      await context.audioWorklet.addModule(processorUrl)
      if (mine !== worker) return void context.close()
      const node = new AudioWorkletNode(context, "podlist-render", {
        numberOfInputs: 0,
        outputChannelCount: [opened.channels],
        processorOptions: { module, channels: opened.channels, speed: rate }
      })
      graph = { context, node }
      node.onprocessorerror = () => direct("The renderer stopped")
      node.port.onmessage = ({ data }: MessageEvent<Report>) => heard(data)
      if (options.connect) options.connect(node, context)
      else node.connect(context.destination)
      const channel = new MessageChannel()
      node.port.postMessage({ pcm: channel.port1 }, [channel.port1])
      send({ pcm: channel.port2 }, [channel.port2])
    } catch (error) {
      if (!graph) void context.close()
      throw error
    }
    duration = opened.duration ?? Number.NaN
    readyState = 1
    latest = target
    turn++
    send({ turn, at: target })
    fire("durationchange")
    fire("loadedmetadata")
    if (paused) rest()
    else await resume()
  }

  const resume = async () => {
    const context = graph?.context
    if (!context) return
    const running = await Promise.race([
      context.resume().then(() => true),
      new Promise<boolean>((resolve) => setTimeout(() => resolve(false), resumeMillis))
    ])
    // The element is refused in the same way, and says so in a way the player knows.
    if (!running && context === graph?.context && !paused) direct("Web Audio may not start")
  }

  const open = () => {
    const mine = new Worker(new URL("./render.worker.ts", import.meta.url), { type: "module" })
    worker = mine
    mine.onerror = (event) => direct(event.message || "The decoder stopped")
    mine.onmessage = ({ data }: MessageEvent<RenderReply>) => {
      if (mine !== worker) return
      if ("failed" in data) {
        if (readyState === 4 && !seeking) lost = data.failed
        else direct(data.failed)
      } else if ("opened" in data)
        build(data.opened).catch((error: unknown) => {
          if (mine === worker) direct(String(error))
        })
      else if (data.ready === turn && seeking) {
        seeking = false
        target = data.at
        latest = data.at
        fire("seeked")
        tell()
      }
    }
    send({ open: url, farSeconds: options.farSeconds ?? 120 })
  }

  const play = () => {
    if (ended) seek(0)
    const already = !paused && readyState === 4
    if (paused) {
      paused = false
      fire("play")
      if (!worker) open()
      else
        void resume().then(() => {
          // Audio that was already there goes on without a report of its own.
          if (paused || seeking || readyState !== 4) return
          fire("playing")
          settle()
        })
    }
    return already
      ? Promise.resolve()
      : new Promise<void>((resolve, reject) => waiters.push({ resolve, reject }))
  }

  const pause = () => {
    if (paused) return
    latest = position()
    paused = true
    rest()
    settle(new DOMException("The play() request was interrupted", "AbortError"))
    tell()
    fire("pause")
  }

  const reset = () => {
    release()
    url = ""
    lost = null
    duration = Number.NaN
    readyState = 0
    seeking = false
    ended = false
    paused = true
    settle(new DOMException("The play() request was interrupted", "AbortError"))
  }

  const value = <A>(get: () => A, set?: (next: A) => void): PropertyDescriptor => ({
    configurable: true,
    enumerable: true,
    get,
    ...(set ? { set } : {})
  })
  const method = (run: (...args: Array<never>) => unknown): PropertyDescriptor => ({
    configurable: true,
    enumerable: true,
    value: run
  })
  const replaced: Record<string, PropertyDescriptor> = {
    currentTime: value(position, seek),
    duration: value(() => duration),
    paused: value(() => paused),
    ended: value(() => ended),
    seeking: value(() => seeking),
    readyState: value(() => readyState),
    playbackRate: value(
      () => rate,
      (next) => {
        if (next === rate) return
        rate = next
        graph?.node.port.postMessage({ speed: next }, [])
        fire("ratechange")
      }
    ),
    src: value(
      () => url,
      (next) => {
        reset()
        target = 0
        latest = 0
        url = next
      }
    ),
    // Set only when the player is about to send the element's own output through Web Audio.
    crossOrigin: value<string | null>(
      () => null,
      (next) => {
        direct("Effects use the element")
        element.crossOrigin = next
      }
    ),
    play: method(play),
    pause: method(pause),
    load: method(() => undefined),
    removeAttribute: method((name: string) => {
      if (name === "src") reset()
      else HTMLElement.prototype.removeAttribute.call(element, name)
    })
  }
  Object.defineProperties(element, replaced)
  return element
}

// Loaded by AudioWorklet, outside the page. Plays decoded PCM through the shared Rust renderer
// (packages/audio/RENDER.md), which applies the speed. Part of the experiment in
// RenderedAudio.ts. Never fetch, grow memory or allocate PCM in process().

/** The most frames given to the renderer at once: its own block size. */
const BLOCK = 256
/** Source seconds to hold before playing, at a start and after running dry. */
const CUSHION = 0.5
/** Render quanta between two reports: about 20 a second. */
const REPORT = 16
/** Quanta to stay silent at first. Chromium loses up to 64 ms after a new context's first one. */
const SETTLE = 8

class PodcastRender extends AudioWorkletProcessor {
  constructor({ processorOptions: { module, channels, speed } }) {
    super()
    this.dsp = new WebAssembly.Instance(module).exports
    // Creation can grow memory, so the views come after it.
    this.stream = this.dsp.pl_stream_create(sampleRate, channels)
    if (!this.stream) throw new Error("Unsupported format")
    this.pointers = Array.from({ length: channels }, (_, c) => this.dsp.stream_buffer(c))
    this.pcm = this.pointers.map((at) => new Float32Array(this.dsp.memory.buffer, at, BLOCK))
    this.source = new Float64Array(this.dsp.memory.buffer, this.dsp.stream_source(), 2)
    this.speed = speed
    this.dsp.pl_stream_speed(this.stream, speed)
    /** Counts starts and seeks. Audio for an older turn is dropped. */
    this.turn = 0
    this.quanta = 0
    this.settling = SETTLE
    this.begin(0)
    this.port.onmessage = ({ data }) => {
      if (data.pcm) {
        this.feed = data.pcm
        this.feed.onmessage = (event) => this.receive(event.data)
      } else if (data.turn !== undefined) {
        if (data.turn > this.turn) this.begin(data.turn)
      } else {
        this.speed = data.speed
        this.dsp.pl_stream_speed(this.stream, data.speed)
      }
    }
  }

  begin(turn) {
    this.turn = turn
    for (const block of this.queue ?? []) this.giveBack(block)
    /** Blocks of planar PCM from render.worker.ts, and how much of the first was used. */
    this.queue = []
    this.used = 0
    this.queued = 0
    this.last = false
    this.anchored = false
    this.state = "waiting"
  }

  receive(block) {
    if (block.turn > this.turn) this.begin(block.turn)
    if (block.turn < this.turn) {
      if (!block.last) this.giveBack(block)
    } else if (block.last) this.last = true
    else {
      this.queue.push(block)
      this.queued += block.frames
    }
  }

  /** Blocks are reused, which also tells the decoder how much was played. */
  giveBack(block) {
    this.feed.postMessage(block, [block.samples.buffer])
  }

  /** Give the renderer a little more audio: false when there is none. */
  supply() {
    const block = this.queue[0]
    if (!block) {
      if (!this.last || !this.anchored) return false
      this.dsp.pl_stream_finish(this.stream)
      return this.dsp.pl_stream_waiting(this.stream) > 0
    }
    if (!this.anchored) {
      this.dsp.pl_stream_reset(this.stream, block.at)
      this.anchored = true
    }
    const frames = Math.min(BLOCK, block.frames - this.used)
    const size = block.samples.length / this.pcm.length
    for (let c = 0; c < this.pcm.length; c++)
      for (let i = 0; i < frames; i++) this.pcm[c][i] = block.samples[c * size + this.used + i]
    // Only called with nothing left to read, so the renderer takes all of it.
    this.dsp.pl_stream_write(this.stream, this.pointers[0], this.pointers[1] ?? 0, frames)
    this.used += frames
    this.queued -= frames
    if (this.used === block.frames) {
      this.giveBack(this.queue.shift())
      this.used = 0
    }
    return true
  }

  tell(state, frame, seconds) {
    this.state = state
    this.quanta = 0
    this.port.postMessage({ turn: this.turn, state, frame, seconds, speed: this.speed }, [])
  }

  process(_, [output]) {
    if (this.settling > 0) {
      this.settling--
      return true
    }
    if (this.state === "ended") return true
    if (this.state === "waiting" && !this.last && this.queued < CUSHION * sampleRate) return true
    const size = output[0].length
    let made = 0
    let start = null
    while (made < size) {
      // Until the first block of a turn resets it, the renderer still holds the last turn's audio.
      const n = this.anchored
        ? this.dsp.pl_stream_read(
            this.stream,
            this.pointers[0],
            this.pointers[1] ?? 0,
            Math.min(BLOCK, size - made),
            this.dsp.stream_source()
          )
        : 0
      if (n === 0) {
        if (this.supply()) continue
        break
      }
      start ??= this.source[0]
      for (let c = 0; c < output.length; c++)
        for (let i = 0; i < n; i++) output[c][made + i] = this.pcm[c][i]
      made += n
    }
    if (start !== null && (this.state === "waiting" || ++this.quanta >= REPORT))
      this.tell("playing", currentFrame, start)
    if (made < size)
      this.tell(
        this.last ? "ended" : "waiting",
        currentFrame + made,
        this.anchored ? this.dsp.pl_stream_position(this.stream) : null
      )
    return true
  }
}
registerProcessor("podlist-render", PodcastRender)

// Decodes an Episode for the experimental player in RenderedAudio.ts and sends PCM straight to
// its worklet. It needs CORS for another host's audio, like every fetch. Whatever it can't do
// ends in `failed`, and the player goes on with a plain media element.
import {
  ADTS,
  type AudioSample,
  AudioSampleSink,
  FLAC,
  Input,
  type InputAudioTrack,
  MP3,
  MP4,
  OGG,
  UrlSource,
  WAVE
} from "mediabunny"

export type RenderRequest =
  /** `farSeconds`: how far ahead of what was read a remote MP3 may start. See `tooFar`. */
  | { readonly open: string; readonly farSeconds: number }
  | { readonly pcm: MessagePort }
  | { readonly turn: number; readonly at: number }

export type RenderReply =
  | { readonly opened: { rate: number; channels: number; duration: number | null } }
  /** The first audio of this turn is on its way to the worklet. */
  | { readonly ready: number; readonly at: number }
  | { readonly failed: string }

/** Planar samples in a buffer that the worklet gives back once it has played them. */
interface Block {
  readonly turn: number
  readonly at: number
  readonly frames: number
  readonly samples: Float32Array<ArrayBuffer>
}

const blockSeconds = 0.1
/** Ten decoded seconds: under 4 MB of 48 kHz stereo. */
const blocksAhead = 100
/** A jump in the audio's own timestamps that would put Position wrong. */
const gapSeconds = 0.05

let opened: { track: InputAudioTrack; rate: number; channels: number } | null = null
let farSeconds = 0
let sequentialSeek = false
/** The furthest second reached so far. */
let reached = 0
let output: MessagePort | null = null
let turn = 0
let free: Array<Float32Array<ArrayBuffer>> = []
let made = 0
let wake = () => {}

const reply = (message: RenderReply) => self.postMessage(message, { transfer: [] })
const fail = (error: unknown) =>
  reply({ failed: error instanceof Error ? error.message : String(error) })

async function open(url: string) {
  const input = new Input({
    source: new UrlSource(url, {
      // Before it opens this is most likely a host without CORS, and the element is waiting to
      // take over. It has its own way of coping with a bad connection.
      getRetryDelay: (attempts) => (opened && attempts < 3 ? 0.5 * 2 ** attempts : null),
      handleUnhandledError: fail
    }),
    formats: [MP3, MP4, ADTS, WAVE, FLAC, OGG]
  })
  const track = await input.getPrimaryAudioTrack()
  if (!track) throw new Error("No audio track")
  const [rate, channels] = await Promise.all([track.getSampleRate(), track.getNumberOfChannels()])
  if (channels > 2) throw new Error("More than two channels")
  if (!(await track.canDecode())) throw new Error("This browser can't decode it")
  sequentialSeek = !url.startsWith("blob:") && (await input.getFormat()) === MP3
  opened = { track, rate, channels }
  const duration = await track.getDurationFromMetadata()
  reply({ opened: { rate, channels, duration } })
}

/** MP3 has no index, and mediabunny finds a time in it by reading every frame before it. Resuming
 * an hour in would download that hour first. */
const tooFar = (at: number) => sequentialSeek && at > reached + farSeconds

/** Waits for the worklet to play something once enough is ahead of it. */
async function buffer(mine: number, size: number) {
  // oxlint-disable-next-line eslint/no-unmodified-loop-condition -- Messages change these.
  while (mine === turn && free.length === 0 && made >= blocksAhead)
    await new Promise<void>((resolve) => {
      wake = resolve
    })
  if (mine !== turn) return null
  const ready = free.pop()
  if (ready) return ready
  made++
  return new Float32Array(size)
}

async function decode(mine: number, at: number) {
  if (!opened || !output) throw new Error("Not open")
  if (tooFar(at)) throw new Error("Too far into an MP3 without an index")
  const { track, rate, channels } = opened
  const size = Math.round(blockSeconds * rate)
  // The worklet may still hold the last turn's buffers, so this one has its own.
  free = []
  made = 0
  let samples: Float32Array<ArrayBuffer> | null = null
  let filled = 0
  /** The time of the first frame sent, and the frames sent or filled since. */
  let origin: number | null = null
  let frames = 0
  let told = false
  const send = () => {
    if (!samples || filled === 0 || origin === null) return
    const start = origin + (frames - filled) / rate
    const block: Block = { turn: mine, at: start, frames: filled, samples }
    output?.postMessage(block, [samples.buffer])
    samples = null
    filled = 0
    if (!told) reply({ ready: mine, at: origin })
    told = true
  }
  const take = async (sample: AudioSample) => {
    if (sample.sampleRate !== rate || sample.numberOfChannels !== channels)
      throw new Error("The audio format changes")
    let from = 0
    if (origin === null) {
      from = Math.max(0, Math.round((at - sample.timestamp) * rate))
      if (from >= sample.numberOfFrames) return
      origin = sample.timestamp + from / rate
    } else if (Math.abs(sample.timestamp - origin - frames / rate) > gapSeconds) {
      throw new Error("The audio's timestamps jump")
    }
    while (from < sample.numberOfFrames) {
      samples ??= await buffer(mine, size * channels)
      if (!samples || mine !== turn) return
      const count = Math.min(size - filled, sample.numberOfFrames - from)
      for (let c = 0; c < channels; c++)
        sample.copyTo(samples.subarray(c * size + filled, c * size + filled + count), {
          format: "f32-planar",
          planeIndex: c,
          frameOffset: from,
          frameCount: count
        })
      from += count
      filled += count
      frames += count
      if (filled === size) send()
    }
    reached = Math.max(reached, sample.timestamp)
  }
  for await (const sample of new AudioSampleSink(track).samples(at)) {
    try {
      if (mine !== turn) return
      await take(sample)
    } finally {
      sample.close()
    }
  }
  if (mine !== turn) return
  send()
  output.postMessage({ turn: mine, last: true }, [])
  if (!told) reply({ ready: mine, at })
}

self.onmessage = ({ data }: MessageEvent<RenderRequest>) => {
  if ("open" in data) {
    farSeconds = data.farSeconds
    open(data.open).catch(fail)
  } else if ("pcm" in data) {
    output = data.pcm
    output.onmessage = ({ data }: MessageEvent<Block>) => {
      if (data.turn !== turn) return
      free.push(data.samples)
      wake()
    }
  } else {
    turn = data.turn
    wake()
    decode(turn, data.at).catch((error: unknown) => {
      if (data.turn === turn) fail(error)
    })
  }
}

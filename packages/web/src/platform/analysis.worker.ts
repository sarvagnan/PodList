// A local Blob source prevents playlist references or decoder probes from fetching media.
import { ADTS, AudioSampleSink, BlobSource, FLAC, Input, MP3, MP4, OGG, WAVE } from "mediabunny"

interface Scan {
  memory: WebAssembly.Memory
  pl_scan_create(rate: number, channels: number): number
  pl_scan_input(scan: number): number
  pl_scan_push(scan: number, samples: number): number
  pl_scan_finish(scan: number): number
  pl_scan_gains(scan: number): number
  pl_scan_destroy(scan: number): void
}

async function analyze(file: File, module: WebAssembly.Module) {
  const dsp = new WebAssembly.Instance(module).exports as unknown as Scan
  const input = new Input({
    source: new BlobSource(file),
    formats: [MP3, MP4, ADTS, WAVE, FLAC, OGG]
  })
  let scan = 0
  try {
    const track = await input.getPrimaryAudioTrack()
    if (!track) return null
    const sink = new AudioSampleSink(track)
    let channels = 0
    let rate = 0
    for await (const sample of sink.samples()) {
      try {
        if (!scan) {
          rate = sample.sampleRate
          channels = sample.numberOfChannels
          scan = dsp.pl_scan_create(rate, channels)
        }
        if (!scan || sample.sampleRate !== rate || sample.numberOfChannels !== channels) return null
        for (let offset = 0; offset < sample.numberOfFrames; offset += 2048) {
          const count = Math.min(2048, sample.numberOfFrames - offset)
          // Growing the records vector can invalidate the previous WASM view.
          const dst = new Float32Array(dsp.memory.buffer, dsp.pl_scan_input(scan), count * channels)
          sample.copyTo(dst, {
            format: "f32",
            planeIndex: 0,
            frameOffset: offset,
            frameCount: count
          })
          if (!dsp.pl_scan_push(scan, dst.length)) return null
        }
      } finally {
        sample.close()
      }
    }
    if (!scan) return null
    const length = dsp.pl_scan_finish(scan)
    return length
      ? new Float32Array(dsp.memory.buffer, dsp.pl_scan_gains(scan), length).slice()
      : null
  } finally {
    dsp.pl_scan_destroy(scan)
    input.dispose()
  }
}

self.onmessage = async ({ data }) => {
  const gains = await analyze(data.file, data.module).catch(() => null)
  self.postMessage(gains, { transfer: gains ? [gains.buffer] : [] })
}

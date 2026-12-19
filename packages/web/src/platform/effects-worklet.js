// Loaded by AudioWorklet, outside the page. The audio thread owns one fixed
// WebAssembly memory. Never fetch, grow memory or allocate PCM in process().
class PodcastEffects extends AudioWorkletProcessor {
  constructor({ processorOptions: { module, settings, detect } }) {
    super()
    this.detect = detect
    this.factor = 1
    this.sequence = 0
    this.frames = 0
    this.lastOnset = -1
    this.lastSent = 0
    this.dsp = new WebAssembly.Instance(module).exports
    this.dsp.configure(sampleRate)
    this.left = new Float32Array(this.dsp.memory.buffer, this.dsp.channel(0), 2048)
    this.right = new Float32Array(this.dsp.memory.buffer, this.dsp.channel(1), 2048)
    this.settings = settings
    this.port.onmessage = ({ data }) => {
      if (data.gains) {
        this.gains = data.gains
      } else if (data.position !== undefined) {
        this.anchor = data
      } else if (data === "seek" || data.reset) {
        this.sequence = data.sequence ?? 0
        if (data === "seek" || data.seek) this.dsp.configure(sampleRate)
        else this.dsp.reset_timing()
        this.factor = 1
        this.frames = 0
        this.lastSent = 0
        this.lastOnset = -1
      } else if (typeof data.detect === "boolean") this.detect = data.detect
      else this.settings = data
    }
  }

  gainAt(seconds) {
    const x = seconds * 10
    const i = Math.floor(x)
    const first = this.gains[i]
    return first + ((this.gains[i + 1] ?? first) - first) * (x - i)
  }

  process(inputs, outputs) {
    const input = inputs[0]
    const output = outputs[0]
    if (!input.length) return true
    const n = input[0].length
    const { normalizeVolume, enhanceSpeech, monoAudio, volumeBoost } = this.settings
    const trim = this.settings.trimSilence
    const level = trim === "aggressive" ? 3 : trim === "balanced" ? 2 : trim === "gentle" ? 1 : 0
    const dry = !normalizeVolume && enhanceSpeech === "off" && !monoAudio && !volumeBoost
    if (n > this.left.length || (dry && !level && !this.detect)) {
      output[0].set(input[0])
      output[1].set(input[1] ?? input[0])
      return true
    }
    this.left.set(input[0])
    this.right.set(input[1] ?? input[0])
    if (level || this.detect) {
      const factor = this.dsp.analyze(n, level, this.frames / sampleRate)
      this.frames += n
      const onset = this.dsp.onset()
      const speechStart = onset >= 0 && onset !== this.lastOnset
      // Keep a short lease on faster playback. A stalled worklet or suspended
      // tab cannot leave the media element at the last requested trim rate.
      if (
        factor !== this.factor ||
        speechStart ||
        (factor > 1 && this.frames - this.lastSent > sampleRate / 16)
      ) {
        this.port.postMessage({ factor, speechStart, at: currentTime, sequence: this.sequence }, [])
        this.lastOnset = onset
        this.factor = factor
        this.lastSent = this.frames
      }
    }
    if (dry) {
      output[0].set(input[0])
      output[1].set(input[1] ?? input[0])
      return true
    }
    const speech = enhanceSpeech === "strong" ? 2 : enhanceSpeech === "light" ? 1 : 0
    if (normalizeVolume && this.gains && this.anchor) {
      const { position, clock, rate } = this.anchor
      const start = position + Math.max(0, currentTime - clock) * rate
      const from = this.gainAt(start)
      const to = this.gainAt(start + (n * rate) / sampleRate)
      if (Number.isFinite(from)) this.dsp.ramp(from, Number.isFinite(to) ? to : from, n)
    }
    this.dsp.process(n, normalizeVolume, speech, monoAudio, volumeBoost)
    for (let i = 0; i < n; ++i) {
      output[0][i] = this.left[i]
      output[1][i] = this.right[i]
    }
    return true
  }
}
registerProcessor("podlist-effects", PodcastEffects)

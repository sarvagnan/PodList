// Exercise the shipped processor in render-sized blocks using the actual Wasm asset.
import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { runInNewContext } from "node:vm"

const read = (file) =>
  readFileSync(new URL("../../packages/web/src/platform/" + file, import.meta.url))
const module = new WebAssembly.Module(read("effects.wasm"))
let Processor
const context = {
  AudioWorkletProcessor: class {
    port = {}
  },
  registerProcessor(name, type) {
    assert.equal(name, "podlist-effects")
    Processor = type
  },
  sampleRate: 48000,
  currentTime: 0
}
runInNewContext(read("effects-worklet.js").toString(), context)
const settings = {
  normalizeVolume: false,
  enhanceSpeech: "off",
  monoAudio: false,
  volumeBoost: false
}
const worklet = new Processor({ processorOptions: { module, settings } })
const input = [new Float32Array(128).fill(0.2), new Float32Array(128)]
const output = [new Float32Array(128), new Float32Array(128)]
const run = () => worklet.process([input], [output])
run()
assert.deepEqual(input, output)
worklet.port.onmessage({ data: { ...settings, monoAudio: true } })
for (let i = 0; i < 128; ++i) run()
for (const channel of output) assert.ok(Math.abs(channel[127] - 0.1) < 0.0001)
worklet.port.onmessage({ data: settings })
run()
assert.deepEqual(input, output)
worklet.port.onmessage({ data: "seek" })
worklet.port.onmessage({ data: { ...settings, normalizeVolume: true, enhanceSpeech: "light" } })
for (let i = 0; i < 1200; ++i) {
  for (let j = 0; j < 128; ++j) input[0][j] = 0.04 * Math.sin(((i * 128 + j) * Math.PI) / 24)
  run()
}
assert.ok(Math.max(...output[0]) > 0.08)
input[0][3] = 1
run()
assert.ok(Math.max(...output[0]) < 0.81)
console.log(
  "Audio worklet passed stereo bypass, live mono, seek reset, speech, gain and transient checks."
)

// The native verification harness supplies identical stereo float samples and
// render quantum sizes to both engines. Keep binary output out of the console.
if (process.argv.length >= 4) {
  const { writeFileSync } = await import("node:fs")
  const raw = new Float32Array(new Uint8Array(readFileSync(process.argv[2])).buffer)
  assert.equal(raw.length % 256, 0)
  const stereo = new Float32Array(raw.length)
  const events = []
  worklet.port.postMessage = (event) => events.push(event)
  worklet.port.onmessage({ data: "seek" })
  worklet.port.onmessage({
    data: {
      ...settings,
      normalizeVolume: true,
      enhanceSpeech: "strong",
      monoAudio: true,
      trimSilence: process.argv[4]
    }
  })
  for (let offset = 0; offset < raw.length; offset += 256) {
    context.currentTime = offset / (2 * context.sampleRate)
    for (let i = 0; i < 256; ++i) input[i % 2][i >> 1] = raw[offset + i]
    run()
    for (let i = 0; i < 256; ++i) stereo[offset + i] = output[i % 2][i >> 1]
  }
  writeFileSync(process.argv[3], stereo)
  if (process.argv[4]) writeFileSync(process.argv[3] + ".json", JSON.stringify(events))
}

// A cached map is indexed by the media clock including playback speed and seek resets.
{
  const mapped = new Processor({
    processorOptions: { module, settings: { ...settings, normalizeVolume: true } }
  })
  const send = (data) => mapped.port.onmessage({ data })
  const samples = [new Float32Array(128).fill(0.1), new Float32Array(128).fill(0.1)]
  send({ gains: new Float32Array([0.5, 0.5, 2, 2]) })
  for (const [position, expected] of [
    [0.2, 0.2],
    [0, 0.05],
    [4, 0.1]
  ]) {
    send("seek")
    send({ position, clock: context.currentTime, rate: 1 })
    mapped.process([samples], [output])
    assert.ok(Math.abs(output[0][0] - expected) < 0.00001)
  }
}

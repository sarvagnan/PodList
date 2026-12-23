// Renders stereo Float32 PCM with the browser's renderer module, without a browser, for ../render.py.
// node render-direct.mjs module.wasm speed input.f32 output.f32
import { readFileSync, writeFileSync } from "node:fs"

const [file, speed, input, output] = process.argv.slice(2)
const x = new WebAssembly.Instance(new WebAssembly.Module(readFileSync(file))).exports
const pcm = new Float32Array(new Uint8Array(readFileSync(input)).buffer)
const frames = pcm.length / 2
const stream = x.pl_stream_create(48000, 2)
const at = [x.stream_buffer(0), x.stream_buffer(1)]
const [left, right] = at.map((p) => new Float32Array(x.memory.buffer, p, 4096))
const made = new Float32Array(Math.ceil((pcm.length / speed) * 1.1) + 9600)
let best = Infinity
let size = 0
x.pl_stream_speed(stream, Number(speed))
for (let pass = 0; pass < 5; pass++) {
  x.pl_stream_reset(stream, 0)
  size = 0
  // As the worklet does it: one block in, then quanta out.
  const drain = () => {
    let n
    while ((n = x.pl_stream_read(stream, at[0], at[1], 128, x.stream_source())))
      for (let i = 0; i < n; i++) {
        made[size++] = left[i]
        made[size++] = right[i]
      }
  }
  const start = performance.now()
  for (let from = 0; from < frames; from += 256) {
    const count = Math.min(256, frames - from)
    for (let i = 0; i < count; i++) {
      left[i] = pcm[(from + i) * 2]
      right[i] = pcm[(from + i) * 2 + 1]
    }
    x.pl_stream_write(stream, at[0], at[1], count)
    drain()
  }
  x.pl_stream_finish(stream)
  drain()
  best = Math.min(best, performance.now() - start)
}
writeFileSync(output, made.subarray(0, size))
console.log(JSON.stringify({ ms: best, frames: size / 2, memory: x.memory.buffer.byteLength }))

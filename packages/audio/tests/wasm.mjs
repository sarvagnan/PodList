// The renderer through WebAssembly, the way a worklet would call it.
// node packages/audio/tests/wasm.mjs packages/web/src/platform/render.wasm
import assert from "node:assert/strict"
import { readFileSync } from "node:fs"

const module = new WebAssembly.Module(readFileSync(process.argv[2]))
const x = new WebAssembly.Instance(module).exports
const RATE = 48000
const QUANTUM = 128
const total = RATE * 3
const stream = x.pl_stream_create(RATE, 2)
assert.notEqual(stream, 0)
assert.equal(x.pl_stream_create(RATE, 3), 0)
const memory = x.memory.buffer
const [left, right] = [0, 1].map((c) => new Float32Array(memory, x.stream_buffer(c), 4096))
const source = new Float64Array(memory, x.stream_source(), 2)

const RAMP = 2 ** -26
x.pl_stream_speed(stream, 1.5)
x.pl_stream_reset(stream, 10)
let [at, made, end, worst] = [0, 0, 10, 0]
const read = () => {
  let n
  while (
    (n = x.pl_stream_read(
      stream,
      x.stream_buffer(0),
      x.stream_buffer(1),
      QUANTUM,
      x.stream_source()
    ))
  ) {
    assert.ok(n <= QUANTUM)
    assert.ok(Math.abs(source[0] - end) < 1e-9)
    end = source[1]
    for (let i = 0; i < n; i++, made++) {
      const said = source[0] - 10 + ((source[1] - source[0]) * i) / n
      if (made > 1000 && at < total)
        worst = Math.max(worst, Math.abs(right[i] / RAMP / RATE - said))
    }
  }
}
while (at < total) {
  if (at === RATE) x.pl_stream_speed(stream, 1)
  const frames = Math.min(QUANTUM, total - at)
  for (let i = 0; i < frames; i++) {
    left[i] = 0.3 * Math.sin((2 * Math.PI * 220 * (at + i)) / RATE)
    right[i] = (at + i) * RAMP
  }
  at += x.pl_stream_write(stream, x.stream_buffer(0), x.stream_buffer(1), frames)
  read()
}
x.pl_stream_finish(stream)
read()
assert.equal(x.pl_stream_ended(stream), 1)
assert.ok(Math.abs(end - 13) < 1e-6)
assert.ok(Math.abs(made - (RATE / 1.5 + RATE * 2)) < RATE * 0.05, `${made} frames`)
assert.ok(worst < 0.006, `${worst} s`)
// A grown memory would have detached the views.
assert.equal(x.memory.buffer, memory)
assert.equal(left.length, 4096)
x.pl_stream_destroy(stream)
console.log(`${made} frames, clock within ${(worst * 1000).toFixed(1)} ms`)

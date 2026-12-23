// Host driver for ../speed.py. Plays local fixtures through a real media element
// in headless Chromium and captures them in a worklet. Chromium gets no audio
// device and every request is answered from the job list. Runs in real time.
import { readFile, writeFile } from "node:fs/promises"
import { createRequire } from "node:module"

const { chromium } = createRequire(new URL("../../../packages/web/package.json", import.meta.url))(
  "playwright"
)
const jobs = JSON.parse(await readFile(process.argv[2], "utf8"))
const browser = await chromium.launch({
  headless: true,
  args: [
    "--autoplay-policy=no-user-gesture-required",
    "--mute-audio",
    "--disable-audio-output",
    "--disable-background-networking"
  ]
})

const play = async ({ speed, changes, seeks }) => {
  const RATE = 48000
  const ctx = new AudioContext({ sampleRate: RATE })
  const code = `registerProcessor("capture", class extends AudioWorkletProcessor {
    process([input]) {
      const left = input[0] ?? new Float32Array(128)
      this.port.postMessage([currentFrame, left.slice(), (input[1] ?? left).slice()])
      return true
    }
  })`
  const module = URL.createObjectURL(new Blob([code], { type: "text/javascript" }))
  await ctx.audioWorklet.addModule(module)
  const audio = new Audio()
  const node = new AudioWorkletNode(ctx, "capture", { channelCount: 2 })
  const blocks = []
  node.port.onmessage = ({ data }) => blocks.push(data)
  ctx.createMediaElementSource(audio).connect(node).connect(ctx.destination)
  const event = (name) => new Promise((done) => audio.addEventListener(name, done, { once: true }))
  const until = async (ready) => {
    const start = performance.now()
    while (!ready()) {
      if (audio.error || performance.now() - start > 30000) throw Error("stalled")
      await new Promise((done) => setTimeout(done, 2))
    }
  }
  const loaded = event("canplaythrough")
  audio.preload = "auto"
  // PodList leaves preservesPitch at its default. Assert that instead of setting it.
  if (!audio.preservesPitch) throw Error("pitch preservation is off")
  audio.src = URL.createObjectURL(await (await fetch("/fixture.wav")).blob())
  audio.playbackRate = speed
  await loaded
  await ctx.resume()
  const ended = event("ended")
  const started = performance.now()
  await audio.play()
  const now = () => Math.round(ctx.currentTime * RATE)
  const report = { changes: [], seeks: [] }
  for (const [at, next] of changes ?? []) {
    await until(() => audio.currentTime >= at)
    report.changes.push({ frame: now(), speed: next })
    audio.playbackRate = next
  }
  for (const target of seeks ?? []) {
    await until(() => !audio.seeking && audio.currentTime > 0.5)
    await new Promise((done) => setTimeout(done, 1000))
    const seeked = event("seeked")
    const start = performance.now()
    const frame = now()
    audio.currentTime = target
    await seeked
    report.seeks.push({ frame, target, position: target, ms: performance.now() - start })
  }
  if (seeks) await new Promise((done) => setTimeout(done, 1000))
  else {
    await ended
    report.ended_ms = performance.now() - started
    await new Promise((done) => setTimeout(done, 300))
  }
  audio.pause()
  await ctx.close()
  report.first = blocks[0][0]
  // Count render quanta lost after the media started, not while the graph woke up.
  const sound = blocks.findIndex(([, left]) => left.some((v) => v !== 0))
  report.missed = blocks.filter((b, i) => i > sound && b[0] !== blocks[i - 1][0] + 128).length
  // Keep the graph's own clock, so a quantum that never arrived stays silent.
  const pcm = new Float32Array((blocks.at(-1)[0] + 128 - report.first) * 2)
  for (const [frame, left, right] of blocks)
    for (let j = 0; j < 128; j++) {
      pcm[(frame - report.first + j) * 2] = left[j]
      pcm[(frame - report.first + j) * 2 + 1] = right[j]
    }
  const url = await new Promise((done) => {
    const reader = new FileReader()
    reader.onload = () => done(reader.result)
    reader.readAsDataURL(new Blob([pcm]))
  })
  return { report, data: url.slice(url.indexOf(",") + 1) }
}

try {
  const results = []
  const queue = [...jobs.entries()]
  const work = async () => {
    const next = queue.shift()
    if (!next) return
    const [index, job] = next
    const page = await browser.newPage()
    await page.route("**/*", (route) => {
      const { pathname } = new URL(route.request().url())
      if (pathname === "/fixture.wav")
        return route.fulfill({ path: job.input, contentType: "audio/wav" })
      if (pathname === "/")
        return route.fulfill({ body: "<!doctype html>", contentType: "text/html" })
      return route.abort()
    })
    await page.goto("http://localhost/")
    const { report, data } = await page.evaluate(play, job)
    await writeFile(job.output, Buffer.from(data, "base64"))
    results[index] = report
    await page.close()
    await work()
  }
  // Playback is real time and light on CPU, so share the wait between pages.
  await Promise.all(Array.from({ length: 6 }, work))
  console.log(JSON.stringify({ version: browser.version(), results }))
} finally {
  await browser.close()
}

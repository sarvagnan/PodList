// Host driver for ../render.py. Plays local fixtures in headless browsers through the experimental
// player (packages/web/src/platform/RenderedAudio.ts) or a plain media element, and records both in
// a worklet. A silent gain follows the recorder, and Chromium gets no audio device either. The page
// is a production build, and the podcast host is a local server that counts what it sends.
import { execFileSync } from "node:child_process"
import { mkdir, readFile, stat, writeFile } from "node:fs/promises"
import { createServer } from "node:http"
import { createRequire } from "node:module"
import { join } from "node:path"
import { fileURLToPath } from "node:url"

const repo = fileURLToPath(new URL("../../..", import.meta.url))
const web = createRequire(join(repo, "packages/web/package.json"))
const browsers = web("playwright")
const { jobs, folder, lanes } = JSON.parse(await readFile(process.argv[2], "utf8"))
const site = join(folder, "page")
const home = join(folder, "home")
await mkdir(join(home, "Library/Application Support"), { recursive: true })
const listen = async (handler) => {
  const server = createServer(handler)
  await new Promise((done) => server.listen(0, "127.0.0.1", done))
  return { server, origin: `http://127.0.0.1:${server.address().port}` }
}
const types = { html: "text/html", js: "text/javascript", wasm: "application/wasm" }
const app = await listen(async (request, response) => {
  const { pathname } = new URL(request.url, "http://app")
  const body = await readFile(join(site, pathname)).catch(() => null)
  response.writeHead(body ? 200 : 404, { "content-type": types[pathname.split(".").pop()] ?? "" })
  response.end(body)
})

// `/job/file?cors=0&rate=<bytes a second>&stall=<byte>&hold=<ms>&gone=1&drop=1`
const sent = new Map()
const stalled = new Set()
const host = await listen(async (request, response) => {
  const url = new URL(request.url, "http://host")
  const [, job, name] = url.pathname.split("/")
  const file = await readFile(join(folder, name)).catch(() => null)
  if (!file) return response.writeHead(404).end()
  const [, from, to] = /^bytes=(\d+)-(\d*)$/.exec(request.headers.range ?? "") ?? []
  let at = Number(from ?? 0)
  const end = to ? Number(to) + 1 : file.length
  const count = sent.get(job) ?? { requests: 0, bytes: 0 }
  sent.set(job, count)
  count.requests++
  const option = (key) => Number(url.searchParams.get(key) ?? 0)
  if (option("gone") && stalled.has(job)) return request.socket.destroy()
  response.writeHead(from ? 206 : 200, {
    "content-type":
      { mp3: "audio/mpeg", m4a: "audio/mp4", ogg: "audio/ogg" }[name.slice(-3)] ?? "audio/wav",
    "content-length": end - at,
    "accept-ranges": "bytes",
    ...(from ? { "content-range": `bytes ${at}-${end - 1}/${file.length}` } : {}),
    ...(url.searchParams.get("cors") === "0" ? {} : { "access-control-allow-origin": "*" })
  })
  const rate = option("rate")
  const stall = option("stall")
  const chunk = rate ? Math.max(1024, Math.round(rate / 50)) : 65_536
  while (at < end && !response.destroyed) {
    if (stall && at >= stall && !stalled.has(job)) {
      stalled.add(job)
      if (option("gone") || option("drop")) return response.destroy()
      await new Promise((done) => setTimeout(done, option("hold")))
    }
    const part = file.subarray(at, Math.min(end, at + chunk))
    at += part.length
    count.bytes += part.length
    if (!response.write(part))
      await new Promise((done) => {
        response.once("drain", done)
        response.once("close", done)
      })
    if (rate) await new Promise((done) => setTimeout(done, 20))
  }
  response.end()
})

const play = async (job) => {
  const { rendered, url, speed, start, stop, changes, seeks, far, capture } = job
  const code = `registerProcessor("capture", class extends AudioWorkletProcessor {
    process([input]) {
      if (input[0]) this.port.postMessage([currentFrame, input[0].slice(), (input[1] ?? input[0]).slice()])
      return true
    }
  })`
  const recorder = URL.createObjectURL(new Blob([code], { type: "text/javascript" }))
  const blocks = []
  const report = { events: [], reasons: [], clock: [], changes: [], seeks: [], resumed: [] }
  let ctx
  const record = async (node, context) => {
    ctx = context
    await context.audioWorklet.addModule(recorder)
    const tap = new AudioWorkletNode(context, "capture", { channelCount: 2 })
    tap.port.onmessage = ({ data }) => blocks.push(data)
    node
      .connect(tap)
      .connect(new GainNode(context, { gain: 0 }))
      .connect(context.destination)
  }
  let audio
  if (rendered) {
    audio = globalThis.renderedAudio({
      ...(capture ? { connect: record } : {}),
      ...(far === null ? {} : { farSeconds: far }),
      onDirect: (reason) => report.reasons.push(reason)
    })
  } else {
    audio = new Audio()
    if (capture) {
      audio.crossOrigin = "anonymous"
      const context = new AudioContext({ sampleRate: 48000 })
      await record(context.createMediaElementSource(audio), context)
      await context.resume()
    }
  }
  if (!capture) audio.muted = job.muted
  const began = performance.now()
  for (const name of ["playing", "waiting", "seeked", "ended", "error"])
    audio.addEventListener(name, () =>
      report.events.push([name, Math.round(performance.now() - began), audio.currentTime])
    )
  const until = async (ready, limit = 60_000) => {
    const from = performance.now()
    while (!ready()) {
      if (performance.now() - from > limit) throw Error(`stuck: ${JSON.stringify(report)}`)
      await new Promise((done) => setTimeout(done, 4))
    }
  }
  const heard = () => ctx.currentTime - (rendered ? ctx.outputLatency || ctx.baseLatency : 0)
  const watch = setInterval(() => {
    if (ctx && !audio.paused && !audio.seeking && audio.readyState > 2)
      report.clock.push([heard() * ctx.sampleRate, audio.currentTime])
  }, 20)
  audio.preload = rendered ? "none" : "auto"
  audio.src = url
  audio.playbackRate = speed
  audio.currentTime = start
  await audio.play()
  report.play_ms = performance.now() - began
  for (const [at, next] of changes) {
    await until(() => audio.currentTime >= at)
    report.changes.push([ctx.currentTime * ctx.sampleRate, next])
    audio.playbackRate = next
  }
  for (const target of seeks) {
    await new Promise((done) => setTimeout(done, 1500))
    report.seeks.push([ctx.currentTime * ctx.sampleRate, target])
    audio.currentTime = target
    await until(() => !audio.seeking && audio.currentTime > target)
  }
  for (let i = 0; i < job.pauses; i++) {
    await new Promise((done) => setTimeout(done, 700))
    audio.pause()
    await new Promise((done) => setTimeout(done, 300))
    report.resumed.push(ctx.currentTime * ctx.sampleRate)
    await audio.play()
  }
  if (seeks.length) await new Promise((done) => setTimeout(done, 1000))
  await until(
    () =>
      audio.ended ||
      audio.error ||
      performance.now() - began > job.limit ||
      (stop !== null && audio.currentTime >= stop)
  )
  await new Promise((done) => setTimeout(done, 300))
  clearInterval(watch)
  report.duration = Number.isFinite(audio.duration) ? audio.duration : null
  report.position = audio.currentTime
  report.error = audio.error?.message
  report.latency = ctx?.outputLatency
  report.rate = ctx?.sampleRate
  audio.pause()
  audio.removeAttribute("src")
  audio.load()
  if (!blocks.length) return { report }
  // A busy browser can number two quanta alike and then skip a number. Neither was lost.
  /** Where the graph lost time: its frame, and how many. */
  report.missed = []
  for (let i = 1; i < blocks.length; i++) {
    const next = blocks[i - 1][0] + 128
    if (blocks[i][0] > next) report.missed.push([next - blocks[0][0], blocks[i][0] - next])
    else blocks[i][0] = next
  }
  report.first = blocks[0][0]
  const pcm = new Float32Array((blocks.at(-1)[0] + 128 - report.first) * 2)
  for (const [frame, left, right] of blocks)
    for (let j = 0; j < 128; j++) {
      pcm[(frame - report.first + j) * 2] = left[j]
      pcm[(frame - report.first + j) * 2 + 1] = right[j]
    }
  const data = await new Promise((done) => {
    const reader = new FileReader()
    reader.onload = () => done(reader.result)
    reader.readAsDataURL(new Blob([pcm]))
  })
  return { report, data: data.slice(data.indexOf(",") + 1) }
}

/** CPU seconds and memory of every process of a browser. */
const usage = async (session) => {
  const { processInfo } = await session.send("SystemInfo.getProcessInfo")
  const ids = processInfo.map((p) => p.id).join(",")
  const rows = execFileSync("ps", ["-o", "rss=", "-p", ids]).toString().trim().split(/\s+/)
  return {
    cpu: processInfo.reduce((sum, p) => sum + p.cpuTime, 0),
    mb: rows.reduce((sum, v) => sum + Number(v), 0) / 1024
  }
}

const launch = (name) =>
  browsers[name].launch({
    headless: true,
    ...(name === "chromium"
      ? {
          args: [
            "--autoplay-policy=no-user-gesture-required",
            "--mute-audio",
            "--disable-audio-output",
            "--disable-background-networking"
          ]
        }
      : name === "firefox"
        ? {
            firefoxUserPrefs: { "media.autoplay.default": 0, "media.volume_scale": "0.0" },
            // It reads its profile list from the home folder, also when it is given a profile.
            env: { ...process.env, HOME: home, CFFIXED_USER_HOME: home },
            ...(process.env.PODLIST_FIREFOX ? { executablePath: process.env.PODLIST_FIREFOX } : {})
          }
        : {})
  })
const shared = new Map()
try {
  await (
    await import(web.resolve("vite"))
  ).build({
    configFile: false,
    logLevel: "warn",
    root: join(repo, "scripts/audio/engines"),
    base: "./",
    worker: { format: "es" },
    build: {
      outDir: site,
      emptyOutDir: true,
      rolldownOptions: { input: join(repo, "scripts/audio/engines/render.html") }
    }
  })
  const results = []
  const queue = [...jobs.entries()]
  const work = async () => {
    const next = queue.shift()
    if (!next) return
    const [index, job] = next
    let own = null
    try {
      // A cost measurement gets a browser of its own.
      if (job.cost) own = await launch(job.browser)
      else if (!shared.has(job.browser)) shared.set(job.browser, launch(job.browser))
      const browser = own ?? (await shared.get(job.browser))
      const page = await browser.newPage()
      const errors = []
      page.on("pageerror", (error) => errors.push(String(error)))
      await page.goto(`${app.origin}/render.html`)
      await page.waitForFunction(() => globalThis.renderedAudio)
      // Autoplay in the other browsers needs a click first.
      await page.mouse.click(5, 5)
      const session = own ? await own.newBrowserCDPSession() : null
      const before = session && (await usage(session))
      const url = `${host.origin}/${index}/${job.file}?${job.query}`
      const run = page.evaluate(play, { ...job, url, muted: job.browser !== "chromium" })
      let peak = 0
      let running = true
      const watch = (async () => {
        // oxlint-disable-next-line eslint/no-unmodified-loop-condition -- The run below ends it.
        while (session && running) {
          peak = Math.max(peak, (await usage(session)).mb)
          await new Promise((done) => setTimeout(done, 500))
        }
      })()
      const { report, data } = await run.finally(() => (running = false))
      await watch
      const cost = session && { cpu: (await usage(session)).cpu - before.cpu, mb: peak - before.mb }
      if (data) await writeFile(job.output, Buffer.from(data, "base64"))
      results[index] = {
        ...report,
        errors,
        cost,
        sent: sent.get(String(index)),
        version: browser.version()
      }
      await page.close()
    } catch (error) {
      results[index] = { failed: String(error).split("\n")[0], sent: sent.get(String(index)) }
    } finally {
      await own?.close()
    }
    await work()
  }
  await Promise.all(Array.from({ length: lanes }, work))
  const { readdirSync } = await import("node:fs")
  const assets = []
  for (const name of readdirSync(join(site, "assets")))
    assets.push([name, (await stat(join(site, "assets", name))).size])
  console.log(JSON.stringify({ results, assets }))
} finally {
  for (const browser of shared.values()) await browser.then((b) => b.close()).catch(() => {})
  for (const { server } of [app, host]) {
    server.close()
    server.closeAllConnections()
  }
}

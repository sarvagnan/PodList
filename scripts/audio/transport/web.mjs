// Local Playwright media test. Keep the real Wasm effect and silence its output.
import { createRequire } from "node:module"

const { chromium } = createRequire(new URL("../../../packages/web/package.json", import.meta.url))(
  "playwright"
)
const browser = await chromium.launch({ args: ["--autoplay-policy=no-user-gesture-required"] })
try {
  const page = await browser.newPage()
  await page.goto(process.env.PODLIST_PROBE_URL)
  for (let i = 1; i <= 4; i++) {
    const metrics = await page.evaluate(async (clip) => {
      const ctx = new AudioContext()
      const audio = new Audio()
      audio.preload = "none"
      const module = await WebAssembly.compile(await (await fetch("effects.wasm")).arrayBuffer())
      await ctx.audioWorklet.addModule("effects-worklet.js")
      const settings = {
        normalizeVolume: true,
        monoAudio: false,
        enhanceSpeech: "off",
        volumeBoost: false
      }
      const worklet = new AudioWorkletNode(ctx, "podlist-effects", {
        outputChannelCount: [2],
        processorOptions: { module, settings }
      })
      // Verify that the actual worklet produces non-silent output. Web Audio
      // has no media timestamp on the callback, so bound how far it could
      // have run ahead by counting even the quanta before audio first arrived.
      const processor = `class Counter extends AudioWorkletProcessor {
        sent=false
        process(inputs){
          const data=inputs[0][0]
          if(!this.sent && data && data.some(v=>v!==0)){
            this.sent=true
            this.port.postMessage(true,[])
          }
          return true
        }
      }
      registerProcessor("counter",Counter)`
      const url = URL.createObjectURL(new Blob([processor], { type: "text/javascript" }))
      await ctx.audioWorklet.addModule(url)
      URL.revokeObjectURL(url)
      const counter = new AudioWorkletNode(ctx, "counter")
      ctx.createMediaElementSource(audio).connect(worklet).connect(counter).connect(ctx.destination)
      let active = false
      let leadBound = 0
      counter.port.onmessage = () => (active = true)
      const wait = async (target) => {
        const t = performance.now()
        while (
          audio.seeking ||
          audio.currentTime < target + 0.05 ||
          audio.currentTime > target + 0.5
        ) {
          if (audio.error || performance.now() - t > 12000)
            throw Error("stalled " + audio.currentTime)
          await new Promise((r) => setTimeout(r, 5))
        }
      }
      const buffered = () =>
        Array.from({ length: audio.buffered.length }, (_, j) => [
          audio.buffered.start(j),
          audio.buffered.end(j)
        ])
      await ctx.resume()
      const t = performance.now()
      const graphStart = ctx.currentTime
      audio.src = clip + ".mp3"
      await audio.play()
      await wait(0)
      const startup = performance.now() - t
      while (audio.currentTime < 1.5) {
        if (performance.now() - t > 14000) throw Error("timeout")
        if (audio.currentTime > 0.3)
          leadBound = Math.max(leadBound, ctx.currentTime - graphStart - audio.currentTime)
        await new Promise((r) => setTimeout(r, 10))
      }
      if (!active) throw Error("no processed audio")
      const seeks = []
      for (const target of [3, 20]) {
        const ranges = buffered()
        const start = performance.now()
        worklet.port.postMessage("seek", [])
        audio.currentTime = target
        await wait(target)
        seeks.push({ target, ranges, ms: performance.now() - start })
      }
      audio.pause()
      audio.removeAttribute("src")
      audio.load()
      await ctx.close()
      return { clip, startup, leadBound, seeks }
    }, i)
    console.log(JSON.stringify(metrics))
  }
} finally {
  await browser.close()
}

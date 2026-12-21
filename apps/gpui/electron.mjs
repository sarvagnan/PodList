import { openCatalogue, scrollCatalogue } from "./bench/scroll.mjs"
import { app } from "electron"
import { writeFileSync } from "node:fs"
import { setTimeout as delay } from "node:timers/promises"

// The normal entry point runs unchanged, including preload, profile, local sync and protocol.
if (
  !process.env.PODLIST_USER_DATA ||
  process.env.PODLIST_HIDDEN_WINDOW !== "1" ||
  !/^http:\/\/127\.0\.0\.1:\d+$/.test(process.env.PODLIST_URL)
)
  throw new Error("Use node run.mjs bench")

async function openPlaylist() {
  async function waitFor(selector, title) {
    for (let i = 0; i < 600; i++) {
      const element = document.querySelector(selector)
      if (element && (!title || element.textContent.trim() === title)) return element
      await new Promise(requestAnimationFrame)
    }
    throw new Error("Missing " + selector)
  }
  const link = await waitFor('nav a[href="/playlists/large"]')
  link.click()
  const first = await waitFor('main [data-row="0"] [data-cell="title"]', "Long Episode 001")
  first.focus()
  if (first !== document.activeElement || !first.getBoundingClientRect().width)
    throw new Error("Missing first entry")
}

async function press(key, index) {
  const event = new KeyboardEvent("keydown", {
    key,
    bubbles: true,
    cancelable: true,
    metaKey: key === "Home" || key === "End"
  })
  const expected = "Long Episode " + String(index + 1).padStart(3, "0")
  const find = () => document.querySelector("article h2")
  if (find()?.textContent.trim() === expected) throw new Error("Already at " + expected)
  return new Promise((resolve, reject) => {
    const observer = new MutationObserver(() => {
      const title = find()
      if (title?.textContent.trim() !== expected) return
      const box = title.getBoundingClientRect()
      if (box.width > 0 && box.bottom > 0 && box.top < innerHeight) {
        const ms = performance.now() - start
        observer.disconnect()
        clearTimeout(timeout)
        resolve(ms)
      }
    })
    observer.observe(document.body, { childList: true, characterData: true, subtree: true })
    const timeout = setTimeout(() => {
      observer.disconnect()
      reject(new Error("Missing inspector " + expected))
    }, 3000)
    const start = performance.now()
    document.activeElement.dispatchEvent(event)
    if (!event.defaultPrevented) reject(new Error("Unhandled " + key))
  })
}

async function beginPlayback() {
  const play = document.querySelector('main button[aria-label="Play Long Episode 001 from here"]')
  if (!play) throw new Error("Missing Play from here")
  play.click()
  for (let i = 0; i < 240; i++) {
    if (
      document.querySelector('[aria-label="Open Now Playing: Long Episode 001"]') &&
      Number(
        document.querySelector('[aria-label="Now playing"] input[aria-label="Position"]')?.value
      ) > 0
    )
      return
    await new Promise(requestAnimationFrame)
  }
  throw new Error("Electron playback did not advance")
}

async function renameOnDesktop() {
  async function wait(read, label) {
    for (let i = 0; i < 500; i++) {
      const value = read()
      if (value) return value
      await new Promise(requestAnimationFrame)
    }
    throw new Error("Missing " + label)
  }
  const via = (name) =>
    Array.from(document.querySelectorAll('nav a[href^="/playlists/"]')).find((a) =>
      a.textContent.includes(name)
    )
  ;(await wait(() => via("Via Mac"), "Mac rename")).click()
  await wait(
    () =>
      document
        .querySelector('main [data-row="0"] [data-cell="title"]')
        ?.textContent.includes("Long Episode 001"),
    "GPUI Entry"
  )
  ;(
    await wait(
      () => document.querySelector('main [aria-label="Playlist settings"]'),
      "Playlist settings"
    )
  ).click()
  ;(await wait(() => document.querySelector("main button[data-rename]"), "Rename button")).click()
  const field = await wait(
    () => document.querySelector('form[aria-label="Rename Playlist"] input'),
    "Rename input"
  )
  Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(
    field,
    "Via Electron"
  )
  field.dispatchEvent(new Event("input", { bubbles: true }))
  await wait(() => !field.form.querySelector("button[type=submit]").disabled, "submit")
  field.form.requestSubmit()
  await wait(() => via("Via Electron"), "Electron rename")
}

async function full(web) {
  if (process.env.PODLIST_MODE === "template") {
    // Let the desktop client create its own schema before seeding test rows.
    await delay(3500)
    return
  }
  if (process.env.PODLIST_MODE === "scale") {
    await web.executeJavaScript(
      "(" + openCatalogue.toString() + ")(" + Number(process.env.PODLIST_SCALE) + ")"
    )
    console.log("READY")
    await delay(1200)
    console.log("IDLE")
    await delay(300)
    const result = await web.executeJavaScript("(" + scrollCatalogue.toString() + ")()")
    console.log("IDLE_END")
    console.log("RESULT " + JSON.stringify(result))
    await delay(300)
    return
  }
  if (process.env.PODLIST_MODE === "handoff") {
    await web.executeJavaScript("(" + renameOnDesktop.toString() + ")()")
    for (let i = 0; i < 150; i++) {
      const { snapshot } = await (
        await fetch(process.env.PODLIST_URL + "/api/sync/pull?since=0")
      ).json()
      if (snapshot.playlists.some((p) => p.name === "Via Electron")) {
        console.log("RENAMED")
        return
      }
      await delay(100)
    }
    throw new Error("Electron rename not synced")
  }
  await web.executeJavaScript("(" + openPlaylist.toString() + ")()")
  await web.executeJavaScript(
    `document.querySelector('main [data-row="0"] [data-cell="title"]').click()`
  )
  await web.executeJavaScript(`new Promise((resolve,reject)=>{
    let attempts=0
    function ready(){
      if(document.querySelector("article h2")?.textContent.trim()==="Long Episode 001")resolve(true)
      else if(++attempts>300)reject(new Error("No inspector"))
      else requestAnimationFrame(ready)
    }
    ready()
  })`)
  console.log("READY")
  await delay(1200)
  console.log("IDLE")
  await delay(2600)
  console.log("IDLE_END")
  await web.executeJavaScript("(" + beginPlayback.toString() + ")()", true)
  await delay(700)
  console.log("PLAY")
  await delay(3400)
  console.log("PLAY_END")
  await web.executeJavaScript(
    `document.querySelector('main [data-row="0"] [data-cell="title"]').focus()`
  )
  const ms = []
  for (let i = 0; i < 24; i++) {
    await delay(100)
    const result = await web.executeJavaScript(
      "(" + press.toString() + ")(" + (i % 2 ? '"ArrowUp",0' : '"ArrowDown",1') + ")"
    )
    if (i >= 4) ms.push(result)
  }
  const seconds = await web.executeJavaScript(
    `Number(document.querySelector('[aria-label="Now playing"] input[aria-label="Position"]')?.value)`
  )
  console.log("RESULT " + JSON.stringify({ ms, seconds: [seconds] }))
}

async function run(web) {
  if (process.env.PODLIST_MODE) return full(web)
  await web.executeJavaScript("(" + openPlaylist.toString() + ")()")
  console.log("READY")
  await web.executeJavaScript(
    'document.querySelector(`main [data-row="0"] [data-cell="title"]`).click()'
  )
  const playing = process.env.PODLIST_GPUI_PLAYING === "1"
  if (playing) await web.executeJavaScript("(" + beginPlayback.toString() + ")()", true)
  await delay(900)
  await web.executeJavaScript(
    'document.querySelector(`main [data-row="0"] [data-cell="title"]`).focus()'
  )
  const layout = [],
    capture = []
  let titleRect, previousTitle
  const knownTitles = new Map()
  let staleReadbacks = 0
  for (const phase of ["warm", "layout", "capture"]) {
    if (phase === "layout") {
      console.log("BASE")
      await delay(400)
    }
    if (phase === "capture") {
      // A hidden Chromium compositor can hand back the preceding image even
      // after layout has changed. Only compare the heading, never the moving scrubber.
      const [x, y, width, height, viewport] = await web.executeJavaScript(
        '(()=>{const r=document.querySelector("article h2").getBoundingClientRect();return [r.x,r.y,r.width,r.height,innerWidth]})()'
      )
      const baseline = await web.capturePage()
      const scale = baseline.getSize().width / viewport
      titleRect = {
        x: Math.round(x * scale),
        y: Math.round(y * scale),
        width: Math.round(width * scale),
        height: Math.round(height * scale)
      }
      previousTitle = baseline.crop(titleRect).toBitmap()
      if (!previousTitle.length) throw new Error("Empty baseline inspector")
      knownTitles.set(0, previousTitle)
      console.log("GPU")
      await delay(400)
    }
    const cycles = phase === "warm" ? 1 : phase === "layout" ? 10 : 3
    for (let cycle = 0; cycle < cycles; cycle++) {
      for (const [key, index] of [
        ["End", 499],
        ["Home", 0],
        ["ArrowDown", 1],
        ["ArrowUp", 0]
      ]) {
        await delay(65)
        const code = "(" + press.toString() + ")(" + JSON.stringify(key) + "," + index + ")"
        const start = performance.now()
        const ms = await web.executeJavaScript(code)
        if (phase === "layout") layout.push(ms)
        if (phase === "capture") {
          let image
          for (let attempt = 0; attempt < 8; attempt++) {
            const frame = await web.capturePage()
            if (frame.isEmpty()) throw new Error("Empty readback")
            const title = frame.crop(titleRect).toBitmap()
            if (
              !title.equals(previousTitle) &&
              (!knownTitles.has(index) || knownTitles.get(index).equals(title))
            ) {
              image = frame
              previousTitle = title
              knownTitles.set(index, title)
              break
            }
            staleReadbacks++
          }
          if (!image) throw new Error("No fresh inspector pixels at " + index)
          capture.push(performance.now() - start)
          if (cycle === 0 && index === 499) {
            console.error("Electron readback", image.getSize(), image.getScaleFactors())
            if (process.env.PODLIST_BENCH_IMAGES)
              writeFileSync(
                process.env.PODLIST_BENCH_IMAGES + "/electron.png",
                image.toPNG({ scaleFactor: 2 })
              )
          }
        }
      }
    }
    if (phase === "layout") {
      console.log("END")
      await delay(400)
    }
  }
  console.log("DONE")
  if (playing) {
    const seconds = await web.executeJavaScript(
      'Number(document.querySelector(`[aria-label="Now playing"] input[aria-label="Position"]`)?.value)'
    )
    if (!(seconds > 4)) throw new Error("Electron playback stalled")
    console.error("Electron position at end", seconds, "s")
  }
  await delay(400)
  console.log("RESULT " + JSON.stringify({ layout, capture, staleReadbacks }))
}
app.once("browser-window-created", (_, win) => {
  win.webContents.setAudioMuted(true)
  win.setContentSize(1280, process.env.PODLIST_MODE ? 800 : 780)
  win.webContents.once("did-finish-load", () => {
    run(win.webContents)
      .then(() => app.quit())
      .catch((error) => {
        console.error(error)
        app.exit(1)
      })
  })
})
// bench/electron-stage.mjs bundles the shell the way the packaged app does.
await import(
  process.env.PODLIST_ELECTRON_SHELL
    ? new URL("src/main.js", "file://" + process.env.PODLIST_ELECTRON_SHELL + "/").href
    : "../../packages/desktop/src/main.ts"
)

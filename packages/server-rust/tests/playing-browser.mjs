// One Device plays at a time: the built web app in two browsers, the shared Rust client, and the
// desktop app without its window (`desktop-*`), against a real server. Headless and without sound,
// with synthetic, disposable data.
//
//   cargo build --release --example playing_peer   (in packages/server-rust)
//   cargo build --release --example session_peer   (in packages/core)
//   pnpm --filter @podlist/web build
//   node packages/server-rust/tests/playing-browser.mjs [--shots DIR] [--only NAME,NAME]
//     [--browser chromium|firefox|webkit] [--server PATH] [--node]
//
// --server runs another server, like one from before protocol 13, and --node the Node one: only
// `hidden` and `desktop-hidden` run then, which check that nothing of the feature shows and that
// playing works.
import assert from "node:assert/strict"
import { spawn } from "node:child_process"
import { once } from "node:events"
import { mkdirSync, mkdtempSync, readFileSync, rmSync } from "node:fs"
import { createServer } from "node:http"
import { createRequire } from "node:module"
import { connect, createServer as listen } from "node:net"
import { tmpdir } from "node:os"
import { join, resolve } from "node:path"
import { createInterface } from "node:readline"
import { setTimeout as delay } from "node:timers/promises"
import { parseArgs } from "node:util"
import { seed, startFixtures } from "../../web/ui-flows/demo.mjs"

const root = resolve(import.meta.dirname, "../../..")
const playwright = createRequire(join(root, "packages/web/package.json"))("playwright")
const { values } = parseArgs({
  options: {
    shots: { type: "string" },
    only: { type: "string" },
    browser: { type: "string", default: "chromium" },
    server: { type: "string" },
    node: { type: "boolean", default: false }
  }
})
const built = join(root, "packages/server-rust/target/release")
const old = values.server !== undefined || values.node
const dir = mkdtempSync(join(tmpdir(), "podlist-playing-"))
const db = join(dir, "library.db")
const web = join(root, "packages/web/dist")
readFileSync(join(web, "index.html"))
if (values.shots) mkdirSync(values.shots, { recursive: true })

const freePort = async () => {
  const probe = createServer().listen(0, "127.0.0.1")
  await once(probe, "listening")
  const { port } = probe.address()
  await new Promise((done) => probe.close(done))
  return port
}
const port = await freePort()
const origin = `http://127.0.0.1:${port}`
const fixtures = await startFixtures(false)

let server
const start = async () => {
  server = spawn(
    values.node ? process.execPath : (values.server ?? join(built, "podlist-server")),
    values.node ? [join(root, "packages/server/src/main.ts")] : [],
    {
      env: {
        PATH: process.env.PATH,
        HOME: dir,
        HOST: "127.0.0.1",
        PORT: String(port),
        DATABASE_PATH: db,
        WEB_ROOT: web,
        PODLIST_LOG: "quiet",
        ITUNES_SEARCH_URL: `${fixtures.origin}/search`
      },
      stdio: ["ignore", "ignore", process.env.PLAYING_DEBUG ? "inherit" : "ignore"]
    }
  )
  await until("the server answers", () =>
    fetch(`${origin}/api/health`).then(
      (r) => r.ok,
      () => false
    )
  )
}
const stop = async () => {
  if (server?.exitCode !== null || server.signalCode) return
  const exited = once(server, "exit")
  server.kill("SIGKILL")
  await exited
}

/** Another address of the server, whose connections can be cut. */
const cuttable = async () => {
  const at = await freePort()
  const sockets = new Set()
  let door
  const open = async () => {
    door = listen((near) => {
      const far = connect(port, "127.0.0.1")
      for (const [one, other] of [
        [near, far],
        [far, near]
      ]) {
        sockets.add(one)
        one.pipe(other)
        one.on("error", () => other.destroy())
        one.on("close", () => sockets.delete(one))
      }
    }).listen(at, "127.0.0.1")
    await once(door, "listening")
  }
  await open()
  return {
    origin: `http://127.0.0.1:${at}`,
    open,
    cut: () => {
      door.close()
      for (const socket of sockets) socket.destroy()
    }
  }
}

const until = async (what, ready, time = 10_000) => {
  const end = Date.now() + time
  for (;;) {
    const found = await ready()
    if (found) return found
    if (Date.now() > end) throw new Error(`never: ${what}`)
    await delay(50)
  }
}

// The browsers. Each context is a Device.

const browser = await playwright[values.browser].launch({
  args: values.browser === "chromium" ? ["--mute-audio"] : [],
  ...(values.browser === "firefox" ? { firefoxUserPrefs: { "media.volume_scale": "0.0" } } : {})
})
const pages = []
const failures = []
const persistent = []
const prepare = async (context) => {
  await context.addInitScript(() => {
    // Players aren't in the document.
    const all = (window.__audio = new Set())
    const real = Object.getOwnPropertyDescriptor(HTMLMediaElement.prototype, "play").value
    HTMLMediaElement.prototype.play = function () {
      all.add(this)
      return real.call(this)
    }
    window.__sounds = () => {
      const on = [...all].find((a) => !a.paused && !a.muted && a.readyState > 2)
      return on ? { at: on.currentTime, rate: on.playbackRate } : null
    }
  })
}
const openPage = async (context) => {
  const page = await context.newPage()
  page.setDefaultTimeout(8_000)
  if (process.env.PLAYING_DEBUG) {
    const say = (...what) => console.log(new Date().toISOString().slice(17, 23), ...what)
    page.on("request", (request) => {
      if (request.url().endsWith("/api/playing")) say(request.postData()?.slice(100, 460))
    })
    page.on("response", async (response) => {
      if (response.url().endsWith("/api/playing"))
        say("answer", (await response.text().catch(String)).slice(0, 900))
    })
    page.on("websocket", (socket) => {
      say("live opens")
      socket.on("close", () => say("live closes"))
      socket.on("framereceived", ({ payload }) => say("live", String(payload).slice(0, 900)))
    })
  }
  pages.push(page)
  page.on("pageerror", (error) => {
    // WebKit reports these two, and neither is a mistake: a list that measures itself, and a
    // request that was cut off.
    if (!/ResizeObserver loop|access control checks/.test(String(error)))
      failures.push(String(error))
  })
  return page
}
const agents = {
  "Android phone":
    "Mozilla/5.0 (Linux; Android 16; Pixel 10) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/150.0.0.0 Mobile Safari/537.36",
  "Mac browser":
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/150.0.0.0 Safari/537.36"
}
let admin
const access = async (body, at = origin) => {
  const answer = await admin.request.post(`${at}/api/access`, {
    headers: { origin: at },
    data: body
  })
  assert.equal(answer.status(), 200, await answer.text())
  return answer.json()
}
const device = async (name, options) => {
  const how = { userAgent: agents[name], ...options }
  // WebKit keeps no files in a private window.
  const context =
    values.browser === "webkit"
      ? await playwright.webkit.launchPersistentContext(mkdtempSync(join(dir, "webkit-")), how)
      : await browser.newContext(how)
  if (values.browser === "webkit") persistent.push(context)
  await prepare(context)
  const page = await openPage(context)
  const code = admin
    ? (await access({ action: "invite" })).code
    : await until("the setup code", () => {
        try {
          return readFileSync(`${db}.access.setup`, "utf8").trim()
        } catch {
          return ""
        }
      })
  // Without `kind` the server sets a cookie, as for its own page.
  await page.goto(origin)
  await page.fill("#code", code)
  await page.fill("#name", name)
  await page.click("#submit")
  await page.waitForURL(`${origin}/`)
  admin ??= context
  return { page, context, name }
}

const player = (page) => page.getByRole("region", { name: "Now playing" })
const button = (page, name) => player(page).getByRole("button", { name, exact: true })
const sounds = (page) => page.evaluate(() => window.__sounds())
const shows = async (page, text, time) => {
  await player(page)
    .getByText(text)
    .first()
    .waitFor({ timeout: time ?? 10_000 })
}
const hidden = async (page, text) => {
  await player(page).getByText(text).first().waitFor({ state: "hidden", timeout: 15_000 })
}
const dialog = (page) => page.getByRole("alertdialog")
const answer = (page, name) => dialog(page).getByRole("button", { name, exact: true }).click()
const plays = (page) => until("sound", () => sounds(page))
const silent = (page, time) => until("silence", async () => (await sounds(page)) === null, time)
const shot = async (page, name) => {
  if (!values.shots) return
  await delay(350)
  await page.screenshot({ path: join(values.shots, `${name}.png`) })
}
const toast = (page, text) => page.getByText(text).first().waitFor()

const cursorTo = ({ playlistId, episodeId }) =>
  push([
    { _tag: "SetActivePlaylist", playlistId },
    { _tag: "SetCursor", playlistId, episodeId }
  ])

/** The shared Rust client, named Pixel, with a player that makes no sound. */
const peer = async (name = "Pixel") => {
  const { code } = await access({ action: "invite" })
  const child = spawn(join(built, "examples/playing_peer"), [origin, code, name], {
    stdio: ["pipe", "pipe", "inherit"]
  })
  const state = { view: null, player: null, playing: false, effects: [], device: null }
  createInterface({ input: child.stdout }).on("line", (line) => {
    const said = JSON.parse(line)
    if (said.view) state.view = said.view
    if (said.effect) state.effects.push(said.effect)
    if (said.device) state.device = said.device
    if ("player" in said) Object.assign(state, { player: said.player, playing: said.playing })
  })
  const tell = (line) => child.stdin.write(`${JSON.stringify(line)}\n`)
  tell({ _tag: "OnScreen", visible: true })
  await until("the Rust client connects", () => state.view?.available)
  return {
    state,
    tell,
    /** As a person's pick there: it is recorded too. */
    play: async (item) => {
      await cursorTo(item)
      tell({ play: item })
    },
    press: (pressed, canAsk = true) =>
      tell({ _tag: "Press", button: pressed, canAsk, exact: false }),
    /** Like an app that hangs: connected, but it doesn't answer. */
    freeze: () => child.kill("SIGSTOP"),
    choose: (choice) => tell({ _tag: "Choose", choice }),
    end: async () => {
      if (child.exitCode !== null) return
      const exited = once(child, "exit")
      child.kill("SIGKILL")
      await exited
    }
  }
}

const desktopName = `PodList Desktop (${{ darwin: "macOS", win32: "Windows" }[process.platform] ?? "Linux"})`
/** The desktop app without its window, with the engine's own clock instead of sound. */
const desktop = async (at = origin, own = null) => {
  const child = spawn(
    join(root, "packages/core/target/release/examples/session_peer"),
    [mkdtempSync(join(dir, "desktop-"))],
    { stdio: ["pipe", "pipe", "inherit"] }
  )
  const state = { player: null, library: null, notices: [], errors: [], answers: [], own: null }
  createInterface({ input: child.stdout }).on("line", (line) => {
    const said = JSON.parse(line)
    if (process.env.PLAYING_DEBUG) console.log("desktop", line.slice(0, 300))
    if ("answer" in said) state.answers.push(said.answer)
    else if (said.kind === "player") state.player = said
    else if (said.kind === "library") state.library = said
    else if (said.kind === "notice") state.notices.push(said.message)
    else if (said.kind === "error") state.errors.push(said.message)
    else if (said.kind === "ownplaychoices") state.own = said
    else if (said.kind === "panel") state.panel = said
  })
  const write = (line) => child.stdin.write(`${JSON.stringify(line)}\n`)
  const send = (action, value = "", number = 0, id = "") => write({ action, id, value, number })
  // An invitation is for the address that gave it.
  const { code } = await access({ action: "invite" }, at)
  const { serverId } = await access({ action: "status" })
  send("connect", `${at}/devices#pair=${encodeURIComponent(code)}&server=${serverId}`)
  await until(
    "the desktop app has the Library",
    () => state.library?.items.length > 0 && !state.library.busy,
    20_000
  )
  // What the window kept from before the choices were shared.
  if (own) send("ownPlayChoices", JSON.stringify(own))
  return {
    state,
    send,
    where: () => state.player?.elsewhere ?? {},
    plays: () =>
      until("the desktop app plays", () => state.player?.playing && !state.player.elsewhere.status),
    stops: (time) =>
      until(
        "the desktop app stops",
        () => !state.player?.playing || state.player.elsewhere.status,
        time
      ),
    shows: (status, time) =>
      until(
        `the desktop app shows ${status}`,
        () => state.player?.elsewhere.status === status,
        time
      ),
    play: (index, how = "playRow") => {
      const { episodeId } = library.playlists[0].entries[index]
      send(how, "default", 0, episodeId)
      return episodeId
    },
    choose: (choice) => send("choose", choice),
    /** As the `podlist` command does. */
    tool: async (tool, args = {}) => {
      const before = state.answers.length
      write({ tool, arguments: args })
      await until(`an answer to ${tool}`, () => state.answers.length > before)
      return state.answers.at(-1)
    },
    end: async () => {
      if (child.exitCode !== null || child.signalCode) return
      const exited = once(child, "exit")
      child.stdin.end()
      const late = setTimeout(() => child.kill("SIGKILL"), 5000)
      await exited
      clearTimeout(late)
    }
  }
}
const withDesktop = (run) => async () => {
  const desk = await desktop()
  try {
    await run(desk)
  } catch (error) {
    console.log(
      "desktop:",
      JSON.stringify(desk.state.player),
      desk.state.notices,
      desk.state.errors
    )
    throw error
  } finally {
    await desk.end()
  }
}

const passed = []
const scenarios = []
const scenario = (name, run) => scenarios.push([name, run])
const near = (a, b, by = 2.5) => assert(Math.abs(a - b) <= by, `${a} isn't within ${by} s of ${b}`)

let mac
let phone
let library
const itemOf = (index, position, more = {}) => {
  const entry = library.playlists[0].entries[index]
  return {
    episodeId: entry.episodeId,
    playlistId: "default",
    position,
    duration: null,
    speed: 1,
    sleep: null,
    ...more
  }
}
/** Nothing plays anywhere, and nobody is controlled. */
const quiet = async () => {
  for (const page of [mac.page, phone.page]) {
    // One that was answered can still be on its way out.
    if (await dialog(page).isVisible()) {
      const cancel = dialog(page).getByRole("button", { name: "Cancel", exact: true })
      await cancel.click({ timeout: 1000 }).catch(() => {})
      await dialog(page).waitFor({ state: "hidden" })
    }
    const release = button(page, "Stop controlling")
    if (await release.isVisible()) await release.click()
    if (await sounds(page)) await button(page, "Pause").click()
    await silent(page)
  }
  await until(
    "nothing plays",
    async () => !(await player(mac.page).getByText("Playing on").isVisible())
  )
}

scenario("ask", async () => {
  await button(mac.page, "Play").click()
  await plays(mac.page)
  await shows(phone.page, "Playing on Mac browser")
  assert.equal(await dialog(phone.page).isVisible(), false)
  await shot(phone.page, "01-playing-on-narrow")
  // Space is Play here too. It asks, and Escape leaves everything as it is.
  await phone.page.locator("main").focus()
  await phone.page.keyboard.press("Space")
  await dialog(phone.page).getByRole("heading", { name: "Playing on Mac browser" }).waitFor()
  await shot(phone.page, "02-question-same-episode-narrow")
  await until("the focus on it", () =>
    phone.page.evaluate(() => document.activeElement.textContent === "Move here")
  )
  await phone.page.keyboard.press("Escape")
  await dialog(phone.page).waitFor({ state: "hidden" })
  assert(await sounds(mac.page))
  assert.equal(await sounds(phone.page), null)
})

scenario("move", async () => {
  await button(mac.page, "Play").click()
  await plays(mac.page)
  await shows(phone.page, "Playing on Mac browser")
  await button(phone.page, "Move here").click()
  await plays(phone.page)
  await silent(mac.page)
  const [at] = [await sounds(phone.page)]
  await shows(mac.page, "Playing on Android phone")
  await toast(mac.page, "Now playing on Android phone")
  await shot(mac.page, "03-moved-away-wide")
  const there = (await mac.page.evaluate(() => [...window.__audio].at(-1).currentTime)) || 0
  near(at.at, there, 3)
  // And back.
  await button(mac.page, "Move here").click()
  await plays(mac.page)
  await silent(phone.page)
  await shows(phone.page, "Playing on Mac browser")
})

scenario("control", async () => {
  await button(mac.page, "Play").click()
  await plays(mac.page)
  await shows(phone.page, "Playing on Mac browser")
  await button(phone.page, "Control").click()
  await shows(phone.page, "Controlling Mac browser")
  await shot(phone.page, "04-controlling-narrow")
  const before = (await sounds(mac.page)).at
  await button(phone.page, "Forward 30 seconds").click()
  await until("the skip", async () => ((await sounds(mac.page))?.at ?? 0) > before + 25)
  await button(phone.page, "Pause").click()
  await silent(mac.page)
  await shows(phone.page, "Controlling Mac browser")
  await button(phone.page, "Play").click()
  await plays(mac.page)
  assert.equal(await sounds(phone.page), null)
  // The lock screen shows that Episode, with where it plays, and no sound from here.
  const [artist, claims] = await phone.page.evaluate(() => [
    navigator.mediaSession.metadata?.artist,
    navigator.mediaSession.playbackState
  ])
  assert.equal(artist, "On Mac browser")
  assert.notEqual(claims, "playing")
  // Now Playing has the speed and the sleep timer of the other Device.
  await player(phone.page)
    .getByRole("button", { name: /^Open Now Playing/ })
    .click()
  const drawer = phone.page.locator('[data-sheet="drawer"]')
  await drawer.getByText("Controlling Mac browser").waitFor()
  await drawer.getByRole("button", { name: /^Speed/ }).click()
  await phone.page.getByRole("menuitemradio", { name: "1.5×" }).click()
  await until("the speed", async () => (await sounds(mac.page))?.rate === 1.5)
  await drawer.getByRole("button", { name: "Speed: 1.5×" }).waitFor()
  // The menu stays open for another try.
  await phone.page.keyboard.press("Escape")
  await phone.page.getByRole("menuitemradio").first().waitFor({ state: "hidden" })
  await shot(phone.page, "05-controlling-now-playing-narrow")
  await drawer.getByRole("button", { name: "Stop controlling" }).click()
  await drawer.getByText("Playing on Mac browser", { exact: true }).waitFor()
  await shot(phone.page, "06-playing-on-now-playing-narrow")
  await drawer.getByRole("button", { name: "Close Now Playing" }).click()
  await drawer.waitFor({ state: "hidden" })
  assert(await sounds(mac.page))
})

scenario("another", async () => {
  await button(phone.page, "Play").click()
  await plays(phone.page)
  await shows(mac.page, "Playing on Android phone")
  await shot(mac.page, "07-playing-on-wide")
  await mac.page.goto(`${origin}/playlists/commute`)
  await shows(mac.page, "Playing on Android phone")
  await mac.page
    .getByRole("button", { name: /^Play .* from here$/ })
    .first()
    .click()
  await dialog(mac.page).getByRole("heading", { name: "Android phone is playing" }).waitFor()
  await shot(mac.page, "08-question-other-episode-wide")
  const title = /“(.+)”/.exec(await dialog(mac.page).getByText("Where should").textContent())[1]
  await answer(mac.page, "Play on Android phone")
  await shows(phone.page, title)
  await plays(phone.page)
  await shows(mac.page, "Controlling Android phone")
  await shot(mac.page, "09-controlling-wide")
  assert.equal(await sounds(mac.page), null)
  await button(mac.page, "Stop controlling").click()
  await mac.page
    .getByRole("button", { name: /^Play .* from here$/ })
    .nth(1)
    .click()
  await answer(mac.page, "Play here")
  await plays(mac.page)
  await silent(phone.page)
  await shows(phone.page, "Playing on Mac browser")
})

scenario("tabs", async () => {
  await button(mac.page, "Play").click()
  await plays(mac.page)
  const second = await openPage(mac.context)
  await second.goto(origin)
  await button(second, "Play").waitFor()
  assert.equal(await player(second).getByText("Playing on").isVisible(), false)
  await button(second, "Play").click()
  await plays(second)
  await silent(mac.page)
  await shows(phone.page, "Playing on Mac browser")
  // The tab that is left can control and take back playback.
  await button(mac.page, "Play").click()
  await plays(mac.page)
  await silent(second)
  await second.close()
  await delay(500)
  await shows(phone.page, "Playing on Mac browser")
  assert(await sounds(mac.page))
})

scenario("rust", async () => {
  const pixel = await peer()
  try {
    await pixel.play(itemOf(1, 600, { speed: 1.2 }))
    await shows(mac.page, "Playing on Pixel")
    await shot(mac.page, "10-playing-on-rust-wide")
    await button(mac.page, "Move here").click()
    const here = await plays(mac.page)
    near(here.at, 601, 4)
    assert.equal(here.rate, 1.2)
    await until("Pixel stops", () => !pixel.state.playing)
    // Moving doesn't save that speed.
    assert.notEqual((await state()).playbackSettings.speed, 1.2)
    // And back, with a sleep timer.
    await player(mac.page)
      .getByRole("button", { name: /^Sleep timer/ })
      .click()
    await mac.page.getByRole("menuitem", { name: /30 minutes/ }).click()
    pixel.choose("moveHere")
    await until("Pixel plays", () => pixel.state.playing)
    assert.equal(pixel.state.player.sleep?._tag, "After")
    near(pixel.state.player.sleep.remainingSeconds, 1800, 10)
    await silent(mac.page)
    near(pixel.state.player.position, here.at + 1, 4)
    await button(mac.page, "Control").click()
    await button(mac.page, "Pause").click()
    await until("Pixel pauses", () => !pixel.state.playing)
    await button(mac.page, "Play").click()
    await until("Pixel plays again", () => pixel.state.playing)
    // It controls this one.
    await button(mac.page, "Move here").click()
    await plays(mac.page)
    await until("Pixel shows the Mac", () => pixel.state.view.bar._tag === "PlayingOn")
    pixel.choose("control")
    await until("Pixel controls", () => pixel.state.view.bar.controlling)
    pixel.press({ _tag: "Pause" })
    await silent(mac.page)
    pixel.press({ _tag: "Play" })
    await plays(mac.page)
  } finally {
    await pixel.end()
  }
})

scenario("noanswer", async () => {
  const pixel = await peer()
  try {
    await pixel.play(itemOf(1, 700))
    await shows(mac.page, "Playing on Pixel")
    pixel.freeze()
    await button(mac.page, "Control").click()
    await button(mac.page, "Pause").click()
    await toast(mac.page, "Pixel didn’t answer")
    await shot(mac.page, "11-no-answer-wide")
    const from = Date.now()
    await button(mac.page, "Move here").click()
    await player(mac.page).getByText("Moving playback here").waitFor()
    await shot(mac.page, "12-moving-wide")
    const here = await plays(mac.page)
    assert(Date.now() - from < 8000)
    near(here.at, 700 + (Date.now() - from) / 1000, 8)
  } finally {
    await pixel.end()
  }
})

scenario("lost", async () => {
  const pixel = await peer()
  await pixel.play(itemOf(1, 800))
  await shows(mac.page, "Playing on Pixel")
  await pixel.end()
  await shows(mac.page, "Pixel stopped answering", 45_000)
  await shot(mac.page, "13-lost-wide")
  await shows(phone.page, "Pixel stopped answering")
  await shot(phone.page, "14-lost-narrow")
  await button(phone.page, "Continue here").click()
  const here = await plays(phone.page)
  near(here.at, 805, 10)
})

scenario("offline", async () => {
  // The host of the audio stays reachable, as when only the server is down.
  const line = await cuttable()
  const guest = await device("Android phone", { viewport: { width: 390, height: 844 } })
  // A cookie counts for every port.
  await guest.page.goto(line.origin)
  await button(mac.page, "Play").click()
  await plays(mac.page)
  await shows(guest.page, "Playing on Mac browser")
  line.cut()
  await hidden(guest.page, "Playing on Mac browser")
  // It plays by itself, and asks nothing about Devices it can't hear.
  await button(guest.page, "Play").click()
  await plays(guest.page)
  assert.equal(await dialog(guest.page).count(), 0)
  // Back: Play was pressed here last, so the other one stops.
  await line.open()
  await silent(mac.page, 40_000)
  assert(await sounds(guest.page))
  await shows(mac.page, "Playing on Android phone")
  // The one that plays goes on without the server, and is found again after.
  line.cut()
  await delay(1500)
  assert(await sounds(guest.page))
  await line.open()
  await delay(1500)
  await shows(mac.page, "Playing on Android phone", 40_000)
  assert(await sounds(guest.page))
  // Playback is moved while it can't be reached. It stops when it hears of that.
  line.cut()
  await button(mac.page, "Move here").click()
  await plays(mac.page)
  assert(await sounds(guest.page))
  await line.open()
  await silent(guest.page, 40_000)
  await shows(guest.page, "Playing on Mac browser")
  assert(await sounds(mac.page))
  line.cut()
  await guest.context.close()
})

scenario("offer", async () => {
  // Both play without the server. Play was pressed here last, and Pixel was further along.
  const pixel = await peer()
  try {
    const item = itemOf(1, 1500)
    await cursorTo(item)
    await delay(1000)
    await stop()
    // The Mac doesn't hear of this place, or it would go on from there.
    pixel.tell({ play: item })
    await until("Pixel plays", () => pixel.state.playing)
    await button(mac.page, "Play").click()
    await plays(mac.page)
    assert(pixel.state.playing)
    await start()
    await shows(mac.page, "Pixel was at", 30_000)
    await until("Pixel pauses", () => !pixel.state.playing)
    await shot(mac.page, "15-offer-wide")
    await player(mac.page)
      .getByRole("button", { name: /^Jump to/ })
      .click()
    await until("the jump", async () => ((await sounds(mac.page))?.at ?? 0) > 1490)
    await hidden(mac.page, "Pixel was at")
  } finally {
    await pixel.end()
  }
})

scenario("restart", async () => {
  await button(mac.page, "Play").click()
  await plays(mac.page)
  await shows(phone.page, "Playing on Mac browser")
  await stop()
  await delay(1000)
  assert(await sounds(mac.page))
  await start()
  await shows(phone.page, "Playing on Mac browser", 30_000)
  assert(await sounds(mac.page))
  await button(phone.page, "Move here").click()
  await plays(phone.page)
  await silent(mac.page)
})

scenario("refused", async () => {
  // A browser that nobody clicked in since it was opened refuses sound.
  await button(mac.page, "Play").click()
  await plays(mac.page)
  await button(mac.page, "Pause").click()
  await silent(mac.page)
  await shows(phone.page, "Playing on Mac browser").catch(() => {})
  const pixel = await peer()
  try {
    await button(mac.page, "Play").click()
    await plays(mac.page)
    await until("Pixel shows it", () => pixel.state.view.bar._tag === "PlayingOn")
    pixel.choose("control")
    pixel.press({ _tag: "Pause" })
    await silent(mac.page)
    await mac.page.evaluate(() => {
      HTMLMediaElement.prototype.play = () =>
        Promise.reject(new DOMException("play() needs a click", "NotAllowedError"))
    })
    pixel.press({ _tag: "Play" })
    const told = await until("Pixel hears of it", () =>
      pixel.state.effects.find((e) => e._tag === "Tell")
    )
    assert.deepEqual(told.message, { _tag: "NeedsClick", name: "Mac browser" })
    await shows(mac.page, "Press Play to start")
    await shot(mac.page, "16-needs-click-wide")
  } finally {
    await pixel.end()
    await mac.page.reload()
    await button(mac.page, "Play").waitFor()
  }
})

scenario("choices", async () => {
  // One that was changed on this Device before is carried over, and another gives way.
  await push([{ _tag: "SetPlayChoices", choices: { playPlacement: "top" }, ifUnset: false }])
  await phone.page.evaluate(() => {
    localStorage.setItem("podlist:playlist-play", "top")
    localStorage.setItem("podlist:resume-context", "on")
  })
  await phone.page.goto(`${origin}/settings`)
  await until("carried over", async () => (await state()).playChoices?.playlistPlay === "top")
  assert.equal((await state()).playChoices.resumeContext, true)
  await until("forgotten here", () =>
    phone.page.evaluate(() => localStorage.getItem("podlist:playlist-play") === null)
  )
  await push([{ _tag: "SetPlayChoices", choices: { resumeContext: false }, ifUnset: false }])
  // Set while the app isn't open, which would take it over at once.
  await phone.page.goto(`${origin}/api/health`)
  await phone.page.evaluate(() => localStorage.setItem("podlist:resume-context", "on"))
  await phone.page.goto(`${origin}/settings`)
  await toast(phone.page, "Resume with context is now off, as on your other devices.")
  await shot(phone.page, "17-replaced-choice-narrow")
  // A change here arrives there.
  await mac.page.goto(`${origin}/settings`)
  await mac.page.getByLabel("Play puts an Episode").selectOption("beforeCurrent")
  await until("saved", async () => (await state()).playChoices.playPlacement === "beforeCurrent")
  await shot(mac.page, "18-settings-wide")
  await mac.page.goto(origin)
})

scenario("speed", async () => {
  await button(mac.page, "Play").click()
  await plays(mac.page)
  await player(mac.page)
    .getByRole("button", { name: /^Speed/ })
    .click()
  await shot(mac.page, "19-speed-wide")
  await mac.page.getByRole("menuitemradio", { name: "1.75×" }).click()
  await until("saved", async () => (await state()).playbackSettings.speed === 1.75)
  assert.equal((await sounds(mac.page)).rate, 1.75)
  await mac.page.getByRole("menuitemradio", { name: "This podcast", exact: true }).click()
  await mac.page.getByRole("menuitemradio", { name: "1.2×" }).click()
  await until("its own", async () => (await sounds(mac.page))?.rate === 1.2)
  await mac.page.getByRole("menuitemradio", { name: "All podcasts", exact: true }).click()
  await mac.page.getByText("This podcast uses its own speed (1.2×)").waitFor()
  await shot(mac.page, "20-speed-own-wide")
  await mac.page.getByRole("menuitemradio", { name: "This podcast", exact: true }).click()
  await mac.page.getByRole("menuitemradio", { name: /^Same as all podcasts/ }).click()
  await until("back", async () => (await sounds(mac.page))?.rate === 1.75)
  await mac.page.keyboard.press("Escape")
})

scenario("podcast-speed", async () => {
  const { episodeId } = itemOf(1)
  await cursorTo(itemOf(1))
  await shows(mac.page, "The long life of a shipping container")
  await button(mac.page, "Play").click()
  await plays(mac.page)
  const own = async () => {
    const at = `${origin}/api/reads/episodes/${episodeId}`
    const headers = { "x-podlist-protocol-version": "13" }
    return (await admin.request.get(at, { headers })).json()
  }
  const { subscriptionId } = await own()
  const save = (playbackSettings) =>
    push([
      { _tag: "SetSubscriptionOverrides", subscriptionId, playbackSettings, playedThreshold: null }
    ])
  const all = (await sounds(mac.page)).rate
  await save({ speed: 1.35 })
  await until("the podcast's speed", async () => (await sounds(mac.page))?.rate === 1.35)
  // A later speed is for this podcast then, wherever it is chosen.
  await button(phone.page, "Control").click()
  await player(phone.page)
    .getByRole("button", { name: /^Open Now Playing/ })
    .first()
    .click()
  await phone.page.getByRole("button", { name: /^Speed/ }).click()
  await phone.page.getByRole("menuitemradio", { name: "1.2×" }).click()
  await until("the new speed", async () => (await sounds(mac.page))?.rate === 1.2)
  await until("saved for the podcast", async () => (await own()).override.speed === 1.2)
  assert.equal((await state()).playbackSettings.speed, all)
  await phone.page.keyboard.press("Escape")
  await phone.page.getByRole("button", { name: "Close Now Playing" }).click()
  await save({})
  await until("the speed of all", async () => (await sounds(mac.page))?.rate === all)
})

scenario("offline-pick", async () => {
  await cursorTo(itemOf(1))
  const line = await cuttable()
  const guest = await device("Android phone", { viewport: { width: 390, height: 844 } })
  await guest.page.goto(`${line.origin}/playlists/default`)
  const { cursor } = (await state()).playlists[0]
  // Not the one that is loaded.
  const row = guest.page.getByRole("button", { name: /^Play The quiet edge/ })
  await row.waitFor()
  // The moment that the page notices. After that, the buttons of the rows are off.
  await row.evaluate((row) => {
    dispatchEvent(new Event("offline"))
    row.click()
  })
  line.cut()
  await toast(guest.page, "This Episode doesn’t play")
  await shot(guest.page, "24-pick-not-saved-narrow")
  await delay(1500)
  assert.equal(await sounds(guest.page), null)
  assert.equal((await state()).playlists[0].cursor, cursor)
  // What it already has goes on without the server.
  await button(guest.page, "Play").click()
  await plays(guest.page)
  await line.open()
  await shows(mac.page, "Playing on Android phone", 40_000)
  await button(guest.page, "Pause").click()
  await silent(guest.page)
  await hidden(mac.page, "Playing on Android phone")
  line.cut()
  await guest.context.close()
})

scenario("symbols", async () => {
  for (const [name, symbol] of [
    ["Sam’s iPhone", "smartphone"],
    ["iPad", "tablet"],
    ["Mac mini", "laptop"]
  ]) {
    const other = await peer(name)
    try {
      await other.play(itemOf(1, 60))
      await shows(mac.page, `Playing on ${name}`)
      await player(mac.page).locator(`svg.lucide-${symbol}`).waitFor()
      if (symbol !== "laptop") await shot(mac.page, `25-${symbol}-wide`)
      other.press({ _tag: "Pause" })
      await until("the pause", () => !other.state.playing)
    } finally {
      await other.end()
    }
  }
})

scenario("keyboard", async () => {
  await button(mac.page, "Play").click()
  await plays(mac.page)
  await shows(phone.page, "Playing on Mac browser")
  // Space asks too. Escape leaves everything as it was, with the focus back where it came from.
  await phone.page.locator("main").focus()
  await phone.page.keyboard.press("Space")
  await dialog(phone.page).waitFor()
  await phone.page.keyboard.press("Escape")
  await dialog(phone.page).waitFor({ state: "hidden" })
  assert(await sounds(mac.page))
  await phone.page.keyboard.press("Space")
  const focused = (name) =>
    until(`the focus on ${name}`, () =>
      phone.page.evaluate((name) => document.activeElement.textContent === name, name)
    )
  await focused("Move here")
  // Safari goes to buttons with Option only.
  await phone.page.keyboard.press(values.browser === "webkit" ? "Alt+Tab" : "Tab")
  await focused("Control")
  await phone.page.keyboard.press("Enter")
  await shows(phone.page, "Controlling Mac browser")
  await dialog(phone.page).waitFor({ state: "hidden" })
  await phone.page.keyboard.press("Space")
  await silent(mac.page)
  await phone.page.keyboard.press("Space")
  await plays(mac.page)
  await button(phone.page, "Move here").focus()
  await phone.page.keyboard.press("Enter")
  await plays(phone.page)
  await shows(mac.page, "Playing on Android phone")
  await player(mac.page)
    .getByRole("button", { name: /^Open Now Playing/ })
    .first()
    .click()
  await mac.page
    .locator('[data-sheet="drawer"]')
    .getByText("Playing on Android phone", { exact: true })
    .waitFor()
  await shot(mac.page, "21-playing-on-now-playing-wide")
  await mac.page.getByRole("button", { name: "Close Now Playing" }).click()
})

scenario("recent", async () => {
  await button(phone.page, "Play").click()
  await plays(phone.page)
  await button(phone.page, "Pause").click()
  await silent(phone.page)
  await shows(mac.page, "Played on Android phone just now")
  await shot(mac.page, "22-recently-played-wide")
  await button(mac.page, "Play").click()
  await plays(mac.page)
  await button(mac.page, "Pause").click()
  await silent(mac.page)
  await shows(phone.page, "Played on Mac browser just now")
  await shot(phone.page, "23-recently-played-narrow")
  await player(phone.page)
    .getByRole("button", { name: /^Open Now Playing/ })
    .first()
    .click()
  await phone.page.getByText("Played on Mac browser just now").last().waitFor()
  await phone.page.getByRole("button", { name: "Close Now Playing" }).click()
})

scenario("revoked", async () => {
  const known = new Set((await access({ action: "status" })).devices.map((d) => d.id))
  const guest = await device("Android phone", { viewport: { width: 390, height: 844 } })
  await button(guest.page, "Play").click()
  await plays(guest.page)
  await shows(mac.page, "Playing on Android phone")
  const { devices } = await access({ action: "status" })
  await access({ action: "revoke", id: devices.find((d) => !known.has(d.id)).id })
  await until(
    "it vanishes",
    async () => !(await player(mac.page).getByText("Playing on").isVisible())
  )
  await guest.context.close()
})

scenario(
  "desktop-move",
  withDesktop(async (desk) => {
    desk.play(1)
    await desk.plays()
    await shows(mac.page, `Playing on ${desktopName}`)
    desk.send("seek", "", 400)
    desk.send("sleep", "", 30)
    await until("the seek", () => desk.state.player.position >= 400)
    await delay(500)
    await button(mac.page, "Move here").click()
    const here = await plays(mac.page)
    near(here.at, 401, 4)
    await desk.shows("playing")
    assert.equal(desk.where().name, "Mac browser")
    assert.equal(desk.where().phone, false)
    // The sleep timer went along.
    await player(mac.page)
      .getByRole("button", { name: /^Sleep timer: (29|30) min/ })
      .waitFor()
    desk.choose("moveHere")
    await desk.plays()
    await silent(mac.page)
    near(desk.state.player.position, here.at + 1, 5)
    assert.equal(desk.state.player.sleep_mode, "timer")
    near(desk.state.player.sleep_left, 1800, 15)
    await shows(mac.page, `Playing on ${desktopName}`)
  })
)

scenario(
  "desktop-controls",
  withDesktop(async (desk) => {
    await button(mac.page, "Play").click()
    await plays(mac.page)
    await desk.shows("playing")
    assert(desk.where().can_control)
    desk.choose("control")
    await until("it controls", () => desk.where().controlling)
    const before = (await sounds(mac.page)).at
    desk.send("skip", "", 30)
    await until("the skip", async () => ((await sounds(mac.page))?.at ?? 0) > before + 25)
    desk.send("toggle")
    await silent(mac.page)
    await desk.shows("paused")
    desk.send("toggle")
    await plays(mac.page)
    desk.send("speed", "", 1.5)
    await until("the speed", async () => (await sounds(mac.page))?.rate === 1.5)
    await until("it shows the speed", () => desk.state.player.speed === 1.5)
    desk.send("sleep", "", 15)
    await player(mac.page)
      .getByRole("button", { name: /^Sleep timer: 15 min/ })
      .waitFor()
    // The command and AI agents control it as well, and are told what plays where.
    const now = await desk.tool("now_playing")
    assert.equal(now.structuredContent.playing_on, "Mac browser")
    assert.equal(now.structuredContent.controlling, true)
    assert.equal((await desk.tool("seek", { position: 100 })).isError, false)
    await until("the seek", async () => Math.abs(((await sounds(mac.page))?.at ?? 0) - 101) < 5)
    assert.equal((await desk.tool("pause")).isError, false)
    await silent(mac.page)
    assert.equal((await desk.tool("play")).isError, false)
    await plays(mac.page)
    assert.equal(desk.state.player.playing && !desk.where().status, false)
    desk.send("speed", "", 1)
    desk.send("sleep", "", 0)
    await until("the speed again", async () => (await sounds(mac.page))?.rate === 1)
    desk.choose("releaseControl")
    await until("it lets go", () => !desk.where().controlling)
    assert(await sounds(mac.page))
  })
)

scenario(
  "desktop-controlled",
  withDesktop(async (desk) => {
    desk.play(2)
    await desk.plays()
    await shows(mac.page, `Playing on ${desktopName}`)
    await button(mac.page, "Control").click()
    await button(mac.page, "Pause").click()
    await desk.stops()
    await button(mac.page, "Play").click()
    await desk.plays()
    const before = desk.state.player.position
    await button(mac.page, "Forward 30 seconds").click()
    await until("the skip", () => desk.state.player.position > before + 25)
    // Another Episode, picked in the browser.
    await mac.page.goto(`${origin}/playlists/commute`)
    await shows(mac.page, `Playing on ${desktopName}`)
    // It says "from here" only while playing keeps the order, which is a choice.
    await mac.page
      .getByRole("button", { name: /^Play Inflation, explained/ })
      .first()
      .click()
    await answer(mac.page, `Play on ${desktopName}`)
    await until("the other Episode", () => desk.state.player.key === "commute")
    await desk.plays()
    assert.equal(await sounds(mac.page), null)
    await mac.page.goto(`${origin}/playlists/default`)
  })
)

scenario(
  "desktop-question",
  withDesktop(async (desk) => {
    await button(mac.page, "Play").click()
    await plays(mac.page)
    await desk.shows("playing")
    desk.send("toggle")
    await until("it asks", () => desk.where().question)
    assert.equal(desk.where().question.same_episode, true)
    desk.choose("cancel")
    await until("the question goes", () => !desk.where().question)
    assert(await sounds(mac.page))
    const other = desk.play(3)
    await until("it asks", () => desk.where().question)
    assert.equal(desk.where().question.same_episode, false)
    assert(desk.where().question.title.length > 0)
    desk.choose("playHere")
    await desk.plays()
    assert.equal(desk.state.player.id, other)
    await silent(mac.page)
    await shows(mac.page, `Playing on ${desktopName}`)
    // Nobody can be asked on the command line.
    await button(mac.page, "Move here").click()
    await plays(mac.page)
    await desk.shows("playing")
    const { episodeId } = library.playlists[0].entries[2]
    const answered = await desk.tool("play_in_playlist", {
      episode_id: episodeId,
      playlist_id: "default"
    })
    assert.equal(answered.isError, false, JSON.stringify(answered))
    assert(!desk.where().question)
    await until("one of them plays it", async () => {
      const here = desk.state.player.playing && !desk.where().status
      return desk.state.player.id === episodeId && here !== ((await sounds(mac.page)) !== null)
    })
    // It is wherever the player shows it.
    desk.send(desk.where().status ? "choose" : "toggle", "moveHere")
  })
)

scenario(
  "desktop-noanswer",
  withDesktop(async (desk) => {
    const pixel = await peer()
    try {
      await pixel.play(itemOf(1, 700))
      await desk.shows("playing")
      assert.equal(desk.where().phone, false)
      pixel.freeze()
      desk.choose("control")
      await until("it controls", () => desk.where().controlling)
      desk.send("toggle")
      await until("it says so", () => desk.state.notices.includes("Pixel didn’t answer"))
      const from = Date.now()
      desk.choose("moveHere")
      await until("it moves", () => desk.where().moving)
      await desk.plays()
      assert(Date.now() - from < 8000)
      near(desk.state.player.position, 700 + (Date.now() - from) / 1000, 8)
    } finally {
      await pixel.end()
    }
  })
)

scenario(
  "desktop-lost",
  withDesktop(async (desk) => {
    const pixel = await peer()
    await pixel.play(itemOf(1, 800))
    await desk.shows("playing")
    await pixel.end()
    await desk.shows("lost", 45_000)
    assert(desk.where().at > 0)
    desk.choose("continueHere")
    await desk.plays()
    near(desk.state.player.position, 805, 10)
  })
)

scenario("desktop-offline", async () => {
  const line = await cuttable()
  const desk = await desktop(line.origin)
  try {
    await button(mac.page, "Play").click()
    await plays(mac.page)
    await desk.shows("playing")
    line.cut()
    await until("it forgets", () => !desk.where().status, 15_000)
    desk.play(1)
    await desk.plays()
    assert(!desk.where().question)
    await line.open()
    await silent(mac.page, 40_000)
    await shows(mac.page, `Playing on ${desktopName}`)
    assert(desk.state.player.playing)
    // Playback is moved while it can't be reached. It stops when it hears of that.
    line.cut()
    await button(mac.page, "Move here").click()
    await plays(mac.page)
    assert(desk.state.player.playing)
    await line.open()
    await desk.shows("playing", 40_000)
    assert(await sounds(mac.page))
  } finally {
    await desk.end()
    line.cut()
  }
})

scenario(
  "desktop-restart",
  withDesktop(async (desk) => {
    desk.play(1)
    await desk.plays()
    await shows(mac.page, `Playing on ${desktopName}`)
    await stop()
    await delay(1000)
    assert(desk.state.player.playing)
    await start()
    // Both connect again by themselves. Until then the server knows of nobody who plays, so a
    // press does nothing and controlling ends.
    await shows(mac.page, `Playing on ${desktopName}`, 30_000)
    const from = Date.now()
    await until(
      "Pause arrives",
      async () => {
        for (const name of ["Control", "Pause"]) {
          const found = button(mac.page, name)
          if (await found.isVisible()) await found.click({ timeout: 500 }).catch(() => {})
        }
        return desk.stops(2000).catch(() => false)
      },
      40_000
    )
    if (process.env.PLAYING_DEBUG) console.log("paused after", Date.now() - from, "ms")
    desk.send("toggle")
    await desk.plays()
  })
)

scenario(
  "desktop-quits",
  withDesktop(async (desk) => {
    desk.play(1)
    await desk.plays()
    await shows(mac.page, `Playing on ${desktopName}`)
    const from = Date.now()
    await desk.end()
    assert(Date.now() - from < 3000, "it quits at once")
    await hidden(mac.page, `Playing on ${desktopName}`)
    await shows(mac.page, `Played on ${desktopName}`)
  })
)

scenario("desktop-revoked", async () => {
  const known = new Set((await access({ action: "status" })).devices.map((d) => d.id))
  const desk = await desktop()
  try {
    desk.play(1)
    await desk.plays()
    await shows(mac.page, `Playing on ${desktopName}`)
    const { devices } = await access({ action: "status" })
    await access({ action: "revoke", id: devices.find((d) => !known.has(d.id)).id })
    await hidden(mac.page, `Playing on ${desktopName}`)
    assert(desk.state.player.playing)
    desk.send("toggle")
    await desk.stops()
    desk.send("toggle")
    await desk.plays()
  } finally {
    await desk.end()
  }
})

scenario("desktop-choices", async () => {
  await push([
    {
      _tag: "SetPlayChoices",
      choices: { playPlacement: "top", resumeContext: true },
      ifUnset: false
    }
  ])
  const desk = await desktop(origin, { playPlacement: "beforeCurrent", resumeContext: true })
  try {
    await until("it is told", () =>
      desk.state.notices.includes(
        "Play puts an Episode is now “At the top of the Playlist”, as on your other devices."
      )
    )
    assert.deepEqual(Object.keys(desk.state.own), ["kind"])
    desk.send("settings")
    await until("the settings", () => desk.state.panel?.panel === "settings")
    desk.send("playlistPlay", "beforeCurrent")
    await until("saved", async () => (await state()).playChoices?.playlistPlay === "beforeCurrent")
    // A change elsewhere arrives at once, over the live connection.
    const from = Date.now()
    await push([{ _tag: "SetPlayChoices", choices: { playlistPlay: "keep" }, ifUnset: false }])
    await until("it arrives", () => desk.state.panel.play?.playlistPlay === "keep")
    assert(Date.now() - from < 3000, `${Date.now() - from} ms`)
  } finally {
    await desk.end()
  }
})

scenario(
  "desktop-speed",
  withDesktop(async (desk) => {
    desk.play(1)
    await desk.plays()
    const speed = async (all, own, plays) => {
      await until(`all ${all}`, async () => (await state()).playbackSettings.speed === all)
      await until(`own ${own}, plays ${plays}`, () => {
        const now = desk.state.player
        return now.podcast_speed === own && now.speed === plays && now.all_speed === all
      })
    }
    desk.send("speed", "", 1.75)
    await speed(1.75, null, 1.75)
    desk.send("speed", "", 1.25, "podcast")
    await speed(1.75, 1.25, 1.25)
    desk.send("speed", "", 2)
    await speed(2, 1.25, 1.25)
    // A tool has no menu to choose what it is for.
    const told = await desk.tool("set_speed", { speed: 1.5 })
    assert.equal(told.structuredContent.speed, 1.5)
    await speed(2, 1.5, 1.5)
    desk.send("speed", "", 0, "likeAll")
    await speed(2, null, 2)
    desk.send("speed", "", 1)
    await speed(1, null, 1)
  })
)

const state = async () => {
  const answer = await admin.request.get(`${origin}/api/sync/pull?since=0`, {
    headers: { "x-podlist-protocol-version": values.server ? "12" : "13" }
  })
  const pulled = await answer.json()
  assert(pulled.snapshot, JSON.stringify(pulled).slice(0, 300))
  return pulled.snapshot
}
let sequence = 1000
const push = async (changes) => {
  const answer = await admin.request.post(`${origin}/api/sync/push`, {
    headers: { origin, "x-podlist-protocol-version": "13" },
    data: {
      operations: changes.map((change) => ({
        id: `playing-${++sequence}`,
        deviceId: "demo-seed",
        sequence,
        recordedAt: Date.now(),
        change
      }))
    }
  })
  assert.equal(answer.status(), 200, await answer.text())
}

/** An older server, or the Node one: playing works, and nothing of the other Devices shows. */
const hiddenEverywhere = async () => {
  await button(mac.page, "Play").click()
  await plays(mac.page)
  await button(phone.page, "Play").click()
  await plays(phone.page)
  await delay(3000)
  assert(await sounds(mac.page))
  assert(await sounds(phone.page))
  for (const { page } of [mac, phone])
    for (const text of ["Playing on", "Controlling", "Played on", "stopped answering"])
      assert.equal(await player(page).getByText(text).count(), 0)
  await button(mac.page, "Pause").click()
  await silent(mac.page)
  await mac.page.goto(`${origin}/settings`)
  // The Node server shares the choices. It only knows nothing of what plays.
  if (!values.node)
    await mac.page.getByText("When you play outside a Playlist. On this Device.").waitFor()
  await mac.page.getByLabel("Play puts an Episode").selectOption("top")
  await mac.page.reload()
  await until(
    "its own choice stays",
    async () => (await mac.page.getByLabel("Play puts an Episode").inputValue()) === "top"
  )
  if (values.node)
    await until("it is shared", async () => (await state()).playChoices?.playPlacement === "top")
  else assert.equal((await state()).playChoices, undefined)
  await shot(mac.page, values.node ? "30-node-server-settings" : "30-old-server-settings")
  await mac.page.goto(origin)
  await mac.page.getByRole("button", { name: /^Speed/ }).click()
  await mac.page.getByRole("menuitemradio", { name: "2×", exact: true }).click()
  await until("the speed is saved", async () => (await state()).playbackSettings.speed === 2)
}

const desktopHidden = withDesktop(async (desk) => {
  await button(mac.page, "Play").click()
  await plays(mac.page)
  desk.play(1)
  await desk.plays()
  await delay(3000)
  assert(await sounds(mac.page))
  assert(desk.state.player.playing)
  assert.equal(desk.where().status, "")
  assert(!desk.where().question && !desk.where().offer)
  assert.equal((await desk.tool("now_playing")).structuredContent.playing_on, undefined)
  desk.send("settings")
  await until("the settings", () => desk.state.panel?.panel === "settings")
  assert.equal(desk.state.panel.play_shared, values.server === undefined)
  desk.send("playlistPlay", "top")
  if (values.node)
    await until("it is shared", async () => (await state()).playChoices?.playlistPlay === "top")
  else await until("it is kept", () => desk.state.own?.playlistPlay === "top")
  await button(mac.page, "Pause").click()
})

let failed = 0
try {
  await start()
  mac = await device("Mac browser", { viewport: { width: 1280, height: 820 } })
  const { fetch } = globalThis
  const cookie = (await mac.context.cookies()).map((c) => `${c.name}=${c.value}`).join("; ")
  globalThis.fetch = (input, init = {}) =>
    fetch(input, { ...init, headers: { ...init.headers, cookie, origin } })
  await seed(origin, fixtures.origin)
  globalThis.fetch = fetch
  library = await state()
  phone = await device("Android phone", {
    viewport: { width: 390, height: 844 },
    hasTouch: values.browser !== "firefox",
    deviceScaleFactor: 2
  })
  for (const { page } of [mac, phone]) {
    await page.evaluate(() => localStorage.setItem("podlist:first-run-done", "1"))
    await page.goto(`${origin}/playlists/default`)
    await button(page, "Play")
      .waitFor()
      .catch(async (error) => {
        await page.screenshot({ path: join(tmpdir(), "podlist-playing-start.png") })
        throw error
      })
  }
  const only = values.only?.split(",")
  const wanted = old
    ? [
        ["hidden", hiddenEverywhere],
        ["desktop-hidden", desktopHidden]
      ]
    : scenarios.filter(([name]) => !only || only.includes(name))
  for (const [name, run] of wanted) {
    const from = Date.now()
    try {
      await run()
      if (!old) await quiet()
      passed.push(name)
      console.log(`PASS ${name} (${((Date.now() - from) / 1000).toFixed(1)} s)`)
    } catch (error) {
      failed++
      console.log(`FAIL ${name}: ${error.stack}`)
      for (const [index, page] of pages.entries())
        if (!page.isClosed())
          await page
            .screenshot({ path: join(tmpdir(), `podlist-playing-${name}-${index}.png`) })
            .catch(() => {})
      await quiet().catch(() => {})
    }
  }
  if (failures.length) console.log("page errors:", failures)
  console.log(JSON.stringify({ passed: passed.length, failed, errors: failures.length }))
} finally {
  for (const context of persistent) await context.close()
  await browser.close()
  await stop()
  await fixtures.close()
  rmSync(dir, { recursive: true, force: true })
}
process.exit(failed || failures.length ? 1 : 0)

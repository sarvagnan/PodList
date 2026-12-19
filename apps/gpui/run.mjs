// Always launch against an ephemeral, seeded server, even for interactive use.
import { spawn, execFileSync } from "node:child_process"
import { createRequire } from "node:module"
import { mkdtempSync, rmSync, mkdirSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { createInterface } from "node:readline"
import { makeSample } from "./sample.mjs"
import { startDemo } from "../../packages/web/ui-flows/demo.mjs"

const dir = import.meta.dirname
const binary = join(dir, "target/release/podlist-gpui")
const mode = process.argv[2] ?? "demo"
const count = Number(process.argv[3] ?? 5)
const interactive = mode === "demo" || mode === "audible"
if (
  !["demo", "audible", "verify", "bench", "playing", "smoke"].includes(mode) ||
  !Number.isInteger(count) ||
  count < 1
)
  throw new Error("Expected demo, audible, verify, smoke, bench [pairs] or playing [pairs]")

// Snapshot the whole living tree. The server and the driver are siblings or ancestors.
function usage(pid) {
  const rows = execFileSync("/bin/ps", ["-axo", "pid=,ppid=,rss=,time="], { encoding: "utf8" })
    .trim()
    .split("\n")
    .map((line) => line.trim().split(/\s+/))
  const tree = new Set([String(pid)])
  let size
  do {
    size = tree.size
    for (const [id, ppid] of rows) if (tree.has(ppid)) tree.add(id)
  } while (size !== tree.size)
  let rssMiB = 0,
    cpuMs = 0
  for (const [id, , rss, time] of rows)
    if (tree.has(id)) {
      rssMiB += Number(rss) / 1024
      cpuMs += time.split(":").reduce((t, n) => t * 60 + Number(n), 0) * 1000
    }
  if (!rssMiB || !Number.isFinite(cpuMs)) throw new Error("Process sampling failed")
  return { rssMiB, cpuMs, processes: tree.size }
}

async function trial(kind, base, verification, shared) {
  const electron = kind === "electron"
  const profile = mkdtempSync(join(tmpdir(), "podlist-gpui-"))
  try {
    const env = {
      ...process.env,
      PODLIST_URL: base,
      PODLIST_USER_DATA: profile,
      PODLIST_HIDDEN_WINDOW: "1"
    }
    delete env.ELECTRON_RUN_AS_NODE
    delete env.PODLIST_WEB_ROOT
    delete env.PODLIST_GPUI_SAMPLE
    delete env.PODLIST_GPUI_PLAYING
    if (mode === "playing") env.PODLIST_GPUI_PLAYING = "1"
    const local = interactive ? join(dir, ".demo") : (shared ?? profile)
    mkdirSync(local, { recursive: true })
    env.PODLIST_GPUI_STATE = join(local, "state.json")
    if (mode === "audible" || verification === "sample") {
      env.PODLIST_GPUI_SAMPLE = join(profile, "demo.wav")
      makeSample(env.PODLIST_GPUI_SAMPLE)
    }
    const exe = electron
      ? createRequire(new URL("../../packages/desktop/package.json", import.meta.url))("electron")
      : binary
    const args = electron
      ? [join(dir, "electron.mjs")]
      : [
          new URL(base).port,
          ...(interactive ? [] : verification ? ["--verify-" + verification] : ["--bench"]),
          ...(mode === "playing" ? ["--playing"] : [])
        ]
    const start = performance.now()
    const child = spawn(exe, args, {
      env,
      stdio: ["ignore", "pipe", "inherit"],
      timeout: interactive ? 0 : 30000
    })
    const ended = new Promise((resolve, reject) => {
      child.on("error", reject)
      child.on("close", (code, signal) => resolve(code ?? signal))
    })
    const data = { kind }
    for await (const line of createInterface({ input: child.stdout })) {
      if (line.startsWith("VERIFIED ")) {
        data.verified = true
        console.log(line)
      }
      if (line === "READY") data.startupMs = performance.now() - start
      if (line === "BASE") data.before = usage(child.pid)
      if (line === "END") data.after = usage(child.pid)
      if (line === "GPU") data.readbackStart = usage(child.pid)
      if (line === "DONE") data.readbackEnd = usage(child.pid)
      if (line.startsWith("RESULT ")) Object.assign(data, JSON.parse(line.slice(7)))
    }
    const code = await ended
    if (code !== 0) throw new Error(kind + " exited " + code)
    if (interactive) return
    if (verification) {
      if (!data.verified) throw new Error("Verification failed")
      return
    }
    if (
      !data.startupMs ||
      !data.before ||
      !data.after ||
      !data.readbackStart ||
      !data.readbackEnd ||
      data.layout?.length !== 40 ||
      data.capture?.length !== 12 ||
      (electron && data.before.processes < 3)
    )
      throw new Error("Incomplete " + kind + " trial")
    console.log(JSON.stringify(data))
    return data
  } finally {
    rmSync(profile, { recursive: true, force: true })
  }
}

async function withDemo(run) {
  const demo = await startDemo({ large: true })
  try {
    return await run(demo.base)
  } finally {
    demo.stop()
    await demo.stopped
  }
}
if (interactive) await withDemo((base) => trial("gpui", base))
else if (mode === "verify") {
  const state = mkdtempSync(join(tmpdir(), "podlist-gpui-restart-"))
  try {
    await withDemo((base) => trial("gpui", base, "write", state))
    await withDemo((base) => trial("gpui", base, "read", state))
    await withDemo((base) => trial("gpui", base, "sample"))
  } finally {
    rmSync(state, { recursive: true, force: true })
  }
} else {
  const results = []
  const compare = async (base) => {
    for (let i = 0; i < (mode === "smoke" ? 1 : count); i++) {
      for (const kind of i % 2 === 0 ? ["gpui", "electron"] : ["electron", "gpui"]) {
        results.push(base ? await trial(kind, base) : await withDemo((url) => trial(kind, url)))
      }
    }
  }
  if (mode === "playing") await compare()
  else await withDemo(compare)
  for (const kind of ["gpui", "electron"]) {
    const runs = results.filter((r) => r.kind === kind)
    const stats = (samples) => {
      const v = samples.sort((a, b) => a - b)
      const p = (q) => v[Math.ceil(v.length * q) - 1]
      return { n: v.length, median: (p(0.5) + v[Math.floor(v.length / 2)]) / 2, p95: p(0.95) }
    }
    const summary = {
      kind,
      startup: stats(runs.map((r) => r.startupMs)),
      rss: stats(runs.map((r) => r.before.rssMiB)),
      rssAfter: stats(runs.map((r) => r.after.rssMiB)),
      cpuMs: stats(runs.map((r) => r.after.cpuMs - r.before.cpuMs)),
      readbackCpuMs: stats(runs.map((r) => r.readbackEnd.cpuMs - r.readbackStart.cpuMs)),
      readbackRss: stats(runs.map((r) => r.readbackEnd.rssMiB))
    }
    for (const phase of ["layout", "capture"]) {
      const all = runs.flatMap((r) => r[phase])
      summary[phase] = {
        jump: stats(all.filter((_, i) => i % 4 < 2)),
        near: stats(all.filter((_, i) => i % 4 >= 2))
      }
    }
    console.log(JSON.stringify(summary))
  }
}

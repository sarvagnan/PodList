// Disposable loopback servers. Each suite owns its fixtures, stderr and shutdown.
import { spawn } from "node:child_process"
import { once } from "node:events"
import { createServer } from "node:net"
import { resolve } from "node:path"
import { setTimeout as wait } from "node:timers/promises"

export const rust = resolve(import.meta.dirname, "../target/release/podlist-server")
const nodeEntry = resolve(import.meta.dirname, "../../server/src/main.ts")

export async function freePort() {
  const probe = createServer().listen(0, "127.0.0.1")
  await once(probe, "listening")
  const { port } = probe.address()
  await new Promise((done) => probe.close(done))
  return port
}

export function spawnServer({ port, db, node = false, binary = rust, env, stderr = "inherit" }) {
  return spawn(node ? process.execPath : binary, node ? [nodeEntry] : [], {
    env: {
      HOST: "127.0.0.1",
      PORT: String(port),
      DATABASE_PATH: db,
      PODLIST_LOG: "quiet",
      ...env
    },
    stdio: ["ignore", "ignore", stderr]
  })
}

export async function waitForHealth(child, port, { timeout = 10_000, interval = 25 } = {}) {
  const signal = AbortSignal.timeout(timeout)
  const url = `http://127.0.0.1:${port}/api/health`
  while (!signal.aborted) {
    if (child.exitCode !== null || child.signalCode !== null)
      throw Error(`${child.spawnfile} exited during startup: ${child.exitCode ?? child.signalCode}`)
    const response = await fetch(url, { signal, redirect: "manual" }).catch(() => null)
    if (response?.ok) return
    await wait(interval)
  }
  throw Error(`${child.spawnfile} did not become healthy on port ${port}`)
}

import assert from "node:assert/strict"
import { constants, copyFileSync } from "node:fs"
import { createServer } from "node:net"
import { setTimeout as delay } from "node:timers/promises"

export const clone = (from, to) => copyFileSync(from, to, constants.COPYFILE_FICLONE)

export async function freePort() {
  const probe = createServer().listen(0, "127.0.0.1")
  await new Promise((done) => probe.on("listening", done))
  const { port } = probe.address()
  await new Promise((done) => probe.close(done))
  return port
}

export function cloneAccess(fixture, db) {
  // A fresh copy of the access database makes the setup code usable again.
  for (const suffix of [".access", ".access.setup"]) clone(fixture + suffix, db + suffix)
}

export function serverEnv(db, port) {
  return { HOST: "127.0.0.1", PORT: String(port), DATABASE_PATH: db, PODLIST_LOG: "quiet" }
}

export async function waitForServer(child, port) {
  const origin = `http://127.0.0.1:${port}`
  for (let i = 0; ; i++) {
    try {
      await fetch(origin + "/api/access")
      return origin
    } catch (error) {
      assert(i < 1200 && child.exitCode === null, `server did not start: ${String(error)}`)
      await delay(50)
    }
  }
}

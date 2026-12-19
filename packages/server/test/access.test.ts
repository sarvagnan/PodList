import { mkdtempSync, readFileSync, rmSync, existsSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { createServer } from "node:net"
import { request } from "node:http"
import { spawn } from "node:child_process"
import { once } from "node:events"
import { setTimeout as delay } from "node:timers/promises"
import { NodeWS } from "@effect/platform-node"
import { it, expect } from "vitest"
import { AccessStore } from "../src/AccessStore.ts"

it("enrolls once, revokes across restarts, expires grants, protects the last administrator and recovers", () => {
  const dir = mkdtempSync(join(tmpdir(), "access-"))
  const path = join(dir, "auth")
  let now = 10000
  let store = new AccessStore(path, undefined, () => now)
  try {
    const pair = (code: string) =>
      store.pair({
        code,
        name: "Device",
        origin: "https://example.test",
        owner: false,
        recovery: false
      })
    const setup = readFileSync(store.setupPath, "utf8")
    const admin = pair(setup)
    expect(existsSync(store.setupPath)).toBe(false)
    expect(() => pair(setup)).toThrow()
    expect(() => store.remove(admin.id)).toThrow()
    const invite = () => store.invite(admin.id, false, "https://example.test")
    const expired = invite()
    now += 300001
    expect(() => pair(expired.code)).toThrow()
    const cancelled = invite()
    store.cancel(cancelled.id)
    expect(() => pair(cancelled.code)).toThrow()
    const granted = invite()
    const device = pair(granted.code)
    expect(() => pair(granted.code)).toThrow()
    expect(() => store.invite(device.id, true, "https://example.test")).toThrow()
    const recovery = store.recovery()
    store.close()
    store = new AccessStore(path)
    expect(store.authenticate(device.token)?.admin).toBe(0)
    store.remove(device.id)
    expect(store.authenticate(device.token)).toBeUndefined()
    const recover = () =>
      store.pair({
        code: recovery,
        origin: "https://example.test",
        name: "New",
        owner: false,
        recovery: true
      })
    expect(store.authenticate(recover().token)?.admin).toBe(1)
    expect(store.authenticate(admin.token)).toBeUndefined()
    expect(() => recover()).toThrow()
    for (let i = 0; i < 12; i++) expect(() => pair("bad")).toThrow()
    expect(() => pair("bad")).toThrow(/Too many/)
  } finally {
    store.close()
    rmSync(dir, { recursive: true, force: true })
  }
})

it("locks the production server on first boot, protects raw routes and terminates live access", async () => {
  const dir = mkdtempSync(join(tmpdir(), "pod-auth-"))
  const db = join(dir, "podlist.db")
  const listener = createServer().listen(0, "127.0.0.1")
  await once(listener, "listening")
  const port = String((listener.address() as { port: number }).port)
  listener.close()
  const base = "http://127.0.0.1:" + port
  const server = spawn(process.execPath, ["src/main.ts"], {
    cwd: new URL("../", import.meta.url),
    env: { PATH: process.env.PATH, PORT: port, DATABASE_PATH: db, BACKUP_DIR: dir },
    stdio: ["ignore", "ignore", "inherit"]
  })
  const post = async (
    action: string,
    props: Record<string, unknown> = {},
    headers: Record<string, string> = {}
  ) =>
    fetch(base + "/api/access", {
      method: "POST",
      headers: { "Content-Type": "application/json", ...headers },
      body: JSON.stringify({ action, ...props })
    })
  try {
    for (let n = 0; n < 200; n++) {
      if (server.exitCode !== null) throw new Error("server failed")
      if (
        await fetch(base + "/api/health").then(
          (r) => r.ok,
          () => false
        )
      )
        break
      await delay(50)
    }
    expect((await fetch(base + "/api/health")).headers.get("x-podlist-pairing")).toBe("required")
    for (const path of [
      "/api/sync/pull?since=0",
      "/api/artwork",
      "/api/episodes/test/audio",
      "/api/live",
      "/api/live/cursors"
    ]) {
      expect((await fetch(base + path)).status).toBe(401)
    }
    expect((await fetch(base + "/api/devices", { method: "POST" })).status).toBe(401)
    expect(
      (await post("claim", {}, { "tailscale-user-login": "someone", origin: base })).status
    ).toBe(403)
    const response = await post(
      "pair",
      { code: readFileSync(db + ".access.setup", "utf8"), name: "Browser" },
      { origin: base }
    )
    expect(response.status).toBe(200)
    const rawCookie = response.headers.get("set-cookie")!
    expect(rawCookie).toMatch(/httponly/i)
    const headers = { cookie: rawCookie.split(";")[0]!, origin: base }
    expect(
      (await post("invite", {}, { ...headers, origin: "https://another.example" })).status
    ).toBe(403)
    const invite = await post("invite", {}, headers)
    expect(invite.status).toBe(200)
    const { code, qr } = (await invite.json()) as { code: string; qr: string }
    expect(qr).toMatch(/^data:image/)
    expect((await post("pair", { code, serverId: "other", native: true })).status).toBe(409)
    const { token, id } = (await (
      await post("pair", { code, name: "Phone", native: true })
    ).json()) as { token: string; id: string }
    const native = { authorization: "Bearer " + token }
    expect((await post("invite", {}, native)).status).toBe(403)
    expect((await fetch(base + "/api/sync/pull?since=0", { headers: native })).status).toBe(200)
    expect((await post("panel", {}, native)).status).toBe(403)
    expect((await post("role", { id, admin: true }, headers)).status).toBe(200)
    const { ticket } = (await (await post("panel", {}, native)).json()) as { ticket: string }
    const manager = { authorization: "Bearer " + ticket }
    expect((await post("invite", {}, manager)).status).toBe(200)
    expect((await fetch(base + "/api/sync/pull?since=0", { headers: manager })).status).toBe(401)
    const socket = new NodeWS.WebSocket(base.replace("http:", "ws:") + "/api/live", {
      headers: { ...native, origin: base }
    })
    await once(socket, "open")
    const closed = once(socket, "close")
    expect((await post("revoke", { id }, headers)).status).toBe(200)
    await closed
    expect((await post("invite", {}, manager)).status).toBe(401)
    expect((await fetch(base + "/api/sync/pull?since=0", { headers: native })).status).toBe(401)
  } finally {
    if (server.exitCode === null) {
      const exit = once(server, "exit")
      server.kill()
      await exit
    }
    rmSync(dir, { recursive: true, force: true })
  }
}, 25000)

it("binds a single owner claim to the configured Serve login and exact HTTPS origin", async () => {
  const dir = mkdtempSync(join(tmpdir(), "pod-claim-"))
  const listener = createServer().listen(0, "127.0.0.1")
  await once(listener, "listening")
  const port = String((listener.address() as { port: number }).port)
  listener.close()
  const base = "http://127.0.0.1:" + port
  const host = "podlist.test.ts.net",
    login = "owner@example.test"
  const server = spawn(process.execPath, ["src/main.ts"], {
    cwd: new URL("../", import.meta.url),
    env: {
      PATH: process.env.PATH,
      PORT: port,
      DATABASE_PATH: join(dir, "podlist.db"),
      PODLIST_ORIGIN: "https://" + host,
      PODLIST_TAILSCALE_OWNER: login
    },
    stdio: ["ignore", "ignore", "inherit"]
  })
  const claim = (identity: string, origin = "https://" + host) =>
    new Promise<{ status?: number | undefined; cookie?: string | undefined }>((resolve, reject) => {
      const req = request(
        base + "/api/access",
        {
          method: "POST",
          headers: {
            host,
            origin,
            "tailscale-user-login": identity,
            "content-type": "application/json"
          }
        },
        (res) => {
          res.resume()
          resolve({ status: res.statusCode, cookie: res.headers["set-cookie"]?.[0] })
        }
      )
      req.on("error", reject)
      req.end(JSON.stringify({ action: "claim", name: "Browser" }))
    })
  try {
    for (let i = 0; i < 200; i++) {
      if (server.exitCode !== null) throw new Error("Server failed")
      if (
        await fetch(base + "/api/health").then(
          (r) => r.ok,
          () => false
        )
      )
        break
      await delay(50)
    }
    expect((await claim("other@example.test")).status).toBe(403)
    expect((await claim(login, "https://other.example.test")).status).toBe(403)
    const response = await claim(login)
    expect(response.status).toBe(200)
    expect(response.cookie).toMatch(/^__Host-podlist=.*Secure/i)
    expect((await claim(login)).status).toBe(403)
  } finally {
    if (server.exitCode === null) {
      const exit = once(server, "exit")
      server.kill()
      await exit
    }
    rmSync(dir, { recursive: true, force: true })
  }
}, 25000)

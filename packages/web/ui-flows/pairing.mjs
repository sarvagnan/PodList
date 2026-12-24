// Exercise the production entry point and real browser cookies with an empty, temporary Library.
import assert from "node:assert/strict"
import { spawn } from "node:child_process"
import { once } from "node:events"
import { mkdtempSync, readFileSync, rmSync } from "node:fs"
import { createServer } from "node:net"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { setTimeout as delay } from "node:timers/promises"
import { fileURLToPath } from "node:url"
import { chromium } from "playwright"

const dir = mkdtempSync(join(tmpdir(), "podlist-pair-"))
const db = join(dir, "podlist.db")
const listener = createServer().listen(0, "127.0.0.1")
await once(listener, "listening")
const port = String(listener.address().port)
listener.close()
const origin = "http://127.0.0.1:" + port
const server = spawn(process.execPath, ["src/main.ts"], {
  cwd: new URL("../../server/", import.meta.url),
  env: {
    PATH: process.env.PATH,
    PORT: port,
    DATABASE_PATH: db,
    WEB_ROOT: fileURLToPath(new URL("../dist/", import.meta.url))
  },
  stdio: ["ignore", "ignore", "inherit"]
})
let browser
try {
  for (let n = 0; n < 200; n++) {
    if (server.exitCode !== null) throw new Error("Failed to start server")
    if (
      await fetch(origin + "/api/health").then(
        (r) => r.ok,
        () => false
      )
    )
      break
    await delay(50)
  }
  browser = await chromium.launch()
  const owner = await browser.newPage()
  const guest = await browser.newPage({ viewport: { width: 375, height: 812 } })
  const permissions = async (page) =>
    (await page.request.get(origin + "/api/sync/pull?since=0")).status()
  await owner.goto(origin)
  assert.equal(owner.url(), origin + "/devices")
  await owner.fill("#code", readFileSync(db + ".access.setup", "utf8").trim())
  await owner.fill("#name", "Test administrator")
  await owner.click("#submit")
  await owner.waitForURL(origin + "/")
  assert.equal(await permissions(owner), 200)
  await owner.goto(origin + "/settings?group=server")
  await owner.getByText("Manage devices and server access").click()
  await owner.click("#invite button")
  await owner.waitForSelector("#share")
  assert.ok(await owner.locator("#qr").evaluate((el) => el.naturalWidth > 0))
  const link = await owner.inputValue("#link")
  assert.equal(await permissions(guest), 401)
  await guest.goto(link)
  await guest.waitForSelector("#entry")
  assert.equal(guest.url(), origin + "/devices")
  await guest.fill("#name", "Test phone")
  await guest.click("#submit")
  await guest.waitForURL(origin + "/")
  assert.equal(await permissions(guest), 200)
  await guest.goto(origin + "/devices")
  await guest.getByText("Test phone · Standard access").waitFor()
  assert.equal(await guest.isVisible("#management"), false)
  await owner.reload()
  owner.on("dialog", (dialog) => dialog.accept())
  await owner.locator("#devices .row").filter({ hasText: "Test phone" }).getByText("Revoke").click()
  await owner.getByText("Test phone").waitFor({ state: "detached" })
  assert.equal(await permissions(guest), 401)
  await guest.goto(link)
  await guest.waitForSelector("#entry")
  await guest.click("#submit")
  await guest.waitForSelector("#error")
  assert.equal(await permissions(guest), 401)
  console.log("Browser pairing passed: setup, Settings, QR, join, revoke, replay rejection")
} finally {
  await browser?.close()
  if (server.exitCode === null) {
    const exit = once(server, "exit")
    server.kill()
    await exit
  }
  rmSync(dir, { recursive: true, force: true })
}

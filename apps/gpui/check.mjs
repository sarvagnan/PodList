import assert from "node:assert/strict"
import { createServer, connect } from "node:net"
import { once } from "node:events"
import { spawn, execFileSync } from "node:child_process"
import { mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { startDemo } from "../../packages/web/ui-flows/demo.mjs"

const target = join(import.meta.dirname, "target")
const binary =
  process.platform === "darwin"
    ? join(target, "PodList GPUI Test.app/Contents/MacOS/podlist")
    : process.platform === "win32"
      ? join(target, "PodList-GPUI-windows", "podlist.exe")
      : join(target, "PodList-GPUI-linux", "bin", "podlist")
const mcpBinary =
  process.platform === "win32"
    ? join(target, "PodList-GPUI-windows", "podlist-mcp.exe")
    : binary + "-mcp"
const profile = mkdtempSync(
  join(process.platform === "darwin" ? "/private/tmp" : tmpdir(), "podlist-gpui-")
)

function checkAutomation() {
  const _meta = {
    "io.modelcontextprotocol/protocolVersion": "2026-07-28",
    "io.modelcontextprotocol/clientCapabilities": {}
  }
  const send = (id, method, params = {}) =>
    JSON.stringify({ jsonrpc: "2.0", id, method, params: { _meta, ...params } }) + "\n"
  const responses = execFileSync(mcpBinary, {
    env: { ...process.env, PODLIST_UI_DATA_DIRECTORY: profile },
    input: send(1, "tools/list") + send(2, "tools/call", { name: "list_playlists", arguments: {} }),
    timeout: 5000,
    encoding: "utf8"
  })
    .trim()
    .split("\n")
    .map((line) => JSON.parse(line))
  assert.equal(responses.find((r) => r.id === 1)?.result?.tools.length, 16)
  assert.match(JSON.stringify(responses.find((r) => r.id === 2)?.result), /On my Mac/)
  console.log("PASS bundled MCP bridge and isolated Playlist read")
}

function launch(mode, origin) {
  return new Promise((resolve, reject) => {
    const proc = spawn(binary, mode === "local" ? ["-PodList.mcpEnabled", "YES"] : [], {
      env: {
        ...process.env,
        PODLIST_UI_DATA_DIRECTORY: profile,
        GPUI_DEMO: origin ?? "",
        GPUI_CHECK: mode,
        GPUI_IMAGE: join(target, mode + ".png")
      },
      timeout: 90000,
      stdio: ["ignore", "pipe", "inherit"]
    })
    let result = ""
    let checked = false
    let automationFailure
    proc.stdout.on("data", (data) => {
      result += data
      process.stdout.write(data)
      if (mode === "local" && !checked && result.includes("OK local edit")) {
        checked = true
        try {
          checkAutomation()
        } catch (error) {
          automationFailure = error
        } finally {
          writeFileSync(join(profile, "automation-checked"), "")
        }
      }
    })
    proc.on("error", reject)
    proc.on("close", (code, signal) => {
      if (automationFailure) reject(automationFailure)
      else if ((mode === "local" && !checked) || code !== 0 || !result.includes("PASS " + mode))
        reject(new Error(mode + " failed " + (signal ?? code)))
      else resolve()
    })
  })
}

// Disconnect a TCP forwarding port between launches without destroying the
// server database. The cache and server must converge after reconnect.
async function playlists(base) {
  const res = await fetch(base + "/api/sync/pull?since=0")
  assert.equal(res.status, 200)
  return (await res.json()).snapshot.playlists
}

try {
  await launch("local")
  const demo = await startDemo({ large: true })
  const proxy = createServer((socket) => {
    const upstream = connect(Number(new URL(demo.base).port), "127.0.0.1")
    socket.on("error", () => upstream.destroy())
    upstream.on("error", () => socket.destroy())
    socket.pipe(upstream).pipe(socket)
  })
  async function start(port) {
    proxy.listen(port, "127.0.0.1")
    await once(proxy, "listening")
    return proxy.address().port
  }
  try {
    const port = await start(0)
    await launch("connected", "http://127.0.0.1:" + port)
    const lists = await playlists(demo.base)
    assert.equal(lists.find((p) => p.name === "Test queue")?.entries.length, 1)
    await new Promise((resolve) => proxy.close(resolve))
    await launch("offline")
    assert.ok(!(await playlists(demo.base)).some((p) => p.name === "Offline queue"))
    await start(port)
    await launch("reconnected")
    assert.ok((await playlists(demo.base)).some((p) => p.name === "Offline queue"))
    console.log("PASS server readback and offline replay")
  } finally {
    proxy.close()
    demo.stop()
    await demo.stopped
  }
} finally {
  rmSync(profile, { recursive: true, force: true })
}

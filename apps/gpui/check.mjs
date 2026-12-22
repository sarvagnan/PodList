import assert from "node:assert/strict"
import { createServer, connect } from "node:net"
import { once } from "node:events"
import { spawn, execFileSync } from "node:child_process"
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { tools as desktopTools } from "../../packages/desktop/src/automation/handler.ts"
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
    input:
      send(1, "tools/list") +
      send(2, "tools/call", { name: "list_playlists", arguments: {} }) +
      send(3, "tools/call", { name: "undo", arguments: {} }),
    timeout: 5000,
    encoding: "utf8"
  })
    .trim()
    .split("\n")
    .map((line) => JSON.parse(line))
  const tools = responses.find((r) => r.id === 1)?.result?.tools
  assert.deepEqual(
    tools.map((t) => t.name),
    desktopTools.map((t) => t.name)
  )
  for (const [i, desktop] of desktopTools.entries()) {
    const schema = structuredClone(tools[i].inputSchema)
    // As in the native Mac client, play_episode also accepts an optional Playlist.
    if (desktop.name === "play_episode") {
      assert.deepEqual(schema.properties.playlist_id, { type: "string", minLength: 1 })
      delete schema.properties.playlist_id
    }
    assert.deepEqual(schema, desktop.inputSchema, desktop.name)
  }
  assert.match(JSON.stringify(responses.find((r) => r.id === 2)?.result), /On my Mac/)
  // CLI-only actions never cross the MCP listener.
  assert.equal(responses.find((r) => r.id === 3)?.error?.code, -32602)
  const cli =
    process.platform === "win32" ? mcpBinary.replace(/-mcp\.exe$/, "-cli.exe") : binary + "-cli"
  const env = { ...process.env, PODLIST_UI_DATA_DIRECTORY: profile }
  delete env.PODLIST_MCP_BRIDGE
  const playlists = execFileSync(cli, ["playlists", "--json"], {
    env,
    timeout: 5000,
    encoding: "utf8"
  })
  assert.deepEqual(
    JSON.parse(playlists),
    responses.find((r) => r.id === 2)?.result.structuredContent
  )
  // The CLI listener adds speed, seek, Undo and Redo. Speed works without a current Episode.
  const speed = JSON.parse(
    execFileSync(cli, ["speed", "1.25", "--json"], { env, timeout: 5000, encoding: "utf8" })
  )
  assert.equal(speed.speed, 1.25)
  execFileSync(cli, ["speed", "1"], { env, timeout: 5000 })
  console.log(
    "PASS packaged CLI reads the isolated Playlist and sets speed through its own listener"
  )
  console.log("PASS bundled MCP bridge and isolated Playlist read")
}

function launch(mode, origin) {
  return new Promise((resolve, reject) => {
    const proc = spawn(binary, mode === "local" ? ["-PodList.mcpEnabled", "YES"] : [], {
      env: {
        ...process.env,
        PODLIST_UI_DATA_DIRECTORY: profile,
        // The CLI listener is off by default and independent of MCP.
        PODLIST_CLI_ENABLED: mode === "local" ? "1" : undefined,
        GPUI_DEMO: origin ?? "",
        GPUI_CHECK: mode,
        GPUI_IMAGE: join(target, mode + ".png"),
        GPUI_SHOTS:
          mode === "render" && process.platform === "darwin" ? join(target, "metal") : undefined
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
  if (process.argv.includes("--render")) {
    if (process.platform === "darwin") mkdirSync(join(target, "metal"), { recursive: true })
    await launch("render")
  }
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

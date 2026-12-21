// Run like bench/run.mjs scale, with one native or GPUI client. Observe
// request/response boundaries without decoding or changing catalogue pages.
import { createServer, request } from "node:http"
import { connect } from "node:net"
import { spawn } from "node:child_process"
import { appendFileSync } from "node:fs"
import { once } from "node:events"
import assert from "node:assert/strict"

const [count, origin, client, log] = process.argv.slice(2)
assert(/^http:\/\/127\.0\.0\.1:\d+$/.test(origin) && ["native", "gpui"].includes(client) && log)
assert(["10000", "100000", "1000000"].includes(count))
const target = new URL(origin)
let last
let i = 0
const proxy = createServer((req, res) => {
  const start = performance.now()
  const url = new URL(req.url, origin)
  if (url.origin !== origin) return res.writeHead(403).end()
  const catalogue = url.pathname === "/api/library/changes"
  const gap = catalogue && last ? start - last : null
  const upstream = request(
    url,
    { method: req.method, headers: { ...req.headers, host: target.host } },
    (r) => {
      res.writeHead(r.statusCode, r.headers)
      r.pipe(res)
      if (catalogue)
        res.on("finish", () => {
          last = performance.now()
          const row = {
            client,
            count: Number(count),
            page: ++i,
            since: Number(url.searchParams.get("since")),
            limit: Number(url.searchParams.get("limit") ?? 500),
            status: r.statusCode,
            responseMs: last - start,
            previousGapMs: gap
          }
          appendFileSync(log, JSON.stringify(row) + "\n")
        })
    }
  )
  upstream.on("error", () => res.destroy())
  req.pipe(upstream)
})
const sockets = new Set()
proxy.on("upgrade", (req, socket, head) => {
  const upstream = connect(Number(target.port), target.hostname)
  sockets.add(socket)
  upstream.on("error", () => socket.destroy())
  socket.on("error", () => upstream.destroy())
  socket.on("close", () => {
    sockets.delete(socket)
    upstream.destroy()
  })
  upstream.write(`GET ${req.url} HTTP/1.1\r\n`)
  for (let i = 0; i < req.rawHeaders.length; i += 2) {
    upstream.write(`${req.rawHeaders[i]}: ${req.rawHeaders[i + 1]}\r\n`)
  }
  upstream.write("\r\n")
  upstream.write(head)
  socket.pipe(upstream).pipe(socket)
})
proxy.listen(0, "127.0.0.1")
await once(proxy, "listening")
try {
  const base = `http://127.0.0.1:${proxy.address().port}`
  const child = spawn(
    process.execPath,
    [new URL("./run.mjs", import.meta.url).pathname, "scale", count, base, client],
    { stdio: "inherit" }
  )
  const [status] = await once(child, "close")
  assert.equal(status, 0)
  assert(i > 1)
} finally {
  proxy.close()
  proxy.closeAllConnections()
  for (const socket of sockets) socket.destroy()
}

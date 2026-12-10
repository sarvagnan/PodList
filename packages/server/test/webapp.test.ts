import { mkdirSync, mkdtempSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { brotliCompressSync, brotliDecompressSync, gunzipSync, gzipSync } from "node:zlib"
import { afterAll, describe, expect, it } from "@effect/vitest"
import { Layer } from "effect"
import { HttpRouter, HttpServer } from "effect/http"
import * as WebApp from "../src/WebApp.ts"

const root = mkdtempSync(join(tmpdir(), "podlist-webapp-"))
mkdirSync(join(root, "assets"), { recursive: true })

const indexHtml = "<!doctype html><html><body><div id='app'>PodList Shell</div></body></html>"
const appJs = `export const greeting = "${"podlist-bundle-".repeat(200)}";\n`
const cssOnlyGz = `body { color: #111; background: #fff; ${"/* pad */ ".repeat(100)} }\n`
const pngBytes = new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 1, 2, 3, 4])
const woff2Bytes = new Uint8Array([0x77, 0x4f, 0x46, 0x32, 0, 1, 2, 3])
const icoBytes = new Uint8Array([0, 0, 1, 0, 1, 0])

writeFileSync(join(root, "index.html"), indexHtml)
writeFileSync(join(root, "index.html.br"), brotliCompressSync(Buffer.from(indexHtml)))
writeFileSync(join(root, "index.html.gz"), gzipSync(Buffer.from(indexHtml)))

writeFileSync(join(root, "assets", "app-abc123.js"), appJs)
writeFileSync(join(root, "assets", "app-abc123.js.br"), brotliCompressSync(Buffer.from(appJs)))
writeFileSync(join(root, "assets", "app-abc123.js.gz"), gzipSync(Buffer.from(appJs)))

writeFileSync(join(root, "assets", "style-xyz.css"), cssOnlyGz)
writeFileSync(join(root, "assets", "style-xyz.css.gz"), gzipSync(Buffer.from(cssOnlyGz)))

// Even if stray .br/.gz sidecars exist for already-compressed formats, they must not be served.
writeFileSync(join(root, "logo.png"), pngBytes)
writeFileSync(join(root, "logo.png.br"), brotliCompressSync(pngBytes))
writeFileSync(join(root, "assets", "font.woff2"), woff2Bytes)
writeFileSync(join(root, "assets", "font.woff2.gz"), gzipSync(woff2Bytes))
writeFileSync(join(root, "favicon.ico"), icoBytes)
writeFileSync(join(root, "favicon.ico.br"), brotliCompressSync(icoBytes))

const { handler, dispose } = HttpRouter.toWebHandler(
  WebApp.route(root).pipe(Layer.provide(HttpServer.layerServices)),
  { disableLogger: true }
)
afterAll(() => dispose())

const get = (path: string, headers?: Readonly<Record<string, string>>) =>
  handler(
    new Request(`http://podlist.test${path}`, headers === undefined ? undefined : { headers })
  )

describe("WebApp static asset serving", () => {
  it("serves .br sidecar when Accept-Encoding includes br (preferring br over gzip)", async () => {
    const res = await get("/assets/app-abc123.js", { "accept-encoding": "gzip, deflate, br" })
    expect(res.status).toBe(200)
    expect(res.headers.get("content-encoding")).toBe("br")
    expect(res.headers.get("content-type")).toBe("text/javascript; charset=utf-8")
    expect(res.headers.get("vary")).toBe("Accept-Encoding")
    expect(res.headers.get("cache-control")).toBe("public, max-age=31536000, immutable")
    expect(res.headers.get("etag")).toMatch(/^"[0-9a-f]{16}-br"$/)

    const raw = Buffer.from(await res.arrayBuffer())
    expect(raw.byteLength).toBeLessThan(Buffer.byteLength(appJs))
    expect(brotliDecompressSync(raw).toString("utf8")).toBe(appJs)
  })

  it("falls back to .gz when br is absent or excluded with q=0, and to raw when neither is accepted", async () => {
    const gz = await get("/assets/app-abc123.js", { "accept-encoding": "br;q=0, gzip;q=0.9" })
    expect(gz.status).toBe(200)
    expect(gz.headers.get("content-encoding")).toBe("gzip")
    expect(gz.headers.get("content-type")).toBe("text/javascript; charset=utf-8")
    expect(gz.headers.get("vary")).toBe("Accept-Encoding")
    expect(gz.headers.get("etag")).toMatch(/^"[0-9a-f]{16}-gzip"$/)
    expect(gunzipSync(Buffer.from(await gz.arrayBuffer())).toString("utf8")).toBe(appJs)

    // When .br sidecar does not exist, falls back to .gz even if client accepts br.
    const cssGz = await get("/assets/style-xyz.css", { "accept-encoding": "br, gzip" })
    expect(cssGz.status).toBe(200)
    expect(cssGz.headers.get("content-encoding")).toBe("gzip")
    expect(cssGz.headers.get("content-type")).toBe("text/css; charset=utf-8")
    expect(gunzipSync(Buffer.from(await cssGz.arrayBuffer())).toString("utf8")).toBe(cssOnlyGz)

    // Identity fallback when client sends no Accept-Encoding.
    const plain = await get("/assets/app-abc123.js")
    expect(plain.status).toBe(200)
    expect(plain.headers.get("content-encoding")).toBeNull()
    expect(plain.headers.get("vary")).toBe("Accept-Encoding")
    expect(plain.headers.get("etag")).toMatch(/^"[0-9a-f]{16}"$/)
    expect(await plain.text()).toBe(appJs)
  })

  it("does not serve .br/.gz sidecars for already-compressed formats (.png, .woff2, .ico)", async () => {
    for (const [path, type, expected] of [
      ["/logo.png", "image/png", pngBytes],
      ["/assets/font.woff2", "font/woff2", woff2Bytes],
      ["/favicon.ico", "image/x-icon", icoBytes]
    ] as const) {
      const res = await get(path, { "accept-encoding": "br, gzip" })
      expect(res.status).toBe(200)
      expect(res.headers.get("content-encoding")).toBeNull()
      expect(res.headers.get("vary")).toBeNull()
      expect(res.headers.get("content-type")).toBe(type)
      expect(new Uint8Array(await res.arrayBuffer())).toEqual(expected)
    }
  })

  it("returns 304 Not Modified on matching If-None-Match (weak, comma-separated, and wildcard)", async () => {
    const first = await get("/assets/app-abc123.js", { "accept-encoding": "br" })
    const etag = first.headers.get("etag")!

    // Exact match.
    const exact = await get("/assets/app-abc123.js", {
      "accept-encoding": "br",
      "if-none-match": etag
    })
    expect(exact.status).toBe(304)
    expect((await exact.arrayBuffer()).byteLength).toBe(0)
    expect(exact.headers.get("etag")).toBe(etag)
    expect(exact.headers.get("cache-control")).toBe("public, max-age=31536000, immutable")
    expect(exact.headers.get("vary")).toBe("Accept-Encoding")

    // Weak comparison: W/"..." matches "..." in comma-separated list.
    const weak = await get("/assets/app-abc123.js", {
      "accept-encoding": "br",
      "if-none-match": `"other-tag", W/${etag}, "third"`
    })
    expect(weak.status).toBe(304)

    // Wildcard match.
    const star = await get("/assets/app-abc123.js", {
      "accept-encoding": "br",
      "if-none-match": "*"
    })
    expect(star.status).toBe(304)

    // Different encoding variant has a different ETag and does not match.
    const differentEncoding = await get("/assets/app-abc123.js", {
      "accept-encoding": "gzip",
      "if-none-match": etag
    })
    expect(differentEncoding.status).toBe(200)
    expect(differentEncoding.headers.get("content-encoding")).toBe("gzip")
    expect(differentEncoding.headers.get("etag")).not.toBe(etag)
  })

  it("keeps SPA fallback to index.html working with precompressed sidecars and 304", async () => {
    const spa = await get("/podcasts/show-123/episodes", { "accept-encoding": "br, gzip" })
    expect(spa.status).toBe(200)
    expect(spa.headers.get("content-type")).toBe("text/html; charset=utf-8")
    expect(spa.headers.get("content-encoding")).toBe("br")
    expect(spa.headers.get("cache-control")).toBe("no-cache")
    expect(spa.headers.get("vary")).toBe("Accept-Encoding")
    const etag = spa.headers.get("etag")!
    expect(brotliDecompressSync(Buffer.from(await spa.arrayBuffer())).toString("utf8")).toBe(
      indexHtml
    )

    // Conditional GET on root "/" with the ETag from SPA fallback returns 304.
    const notMod = await get("/", {
      "accept-encoding": "br, gzip",
      "if-none-match": etag
    })
    expect(notMod.status).toBe(304)
    expect(notMod.headers.get("etag")).toBe(etag)
    expect(notMod.headers.get("cache-control")).toBe("no-cache")
    expect(notMod.headers.get("vary")).toBe("Accept-Encoding")
  })

  it("invalidates cached ETag when a file is updated on disk", async () => {
    const file = join(root, "manifest.webmanifest")
    writeFileSync(file, JSON.stringify({ name: "v1" }))
    const r1 = await get("/manifest.webmanifest")
    const etag1 = r1.headers.get("etag")!
    expect(r1.status).toBe(200)

    writeFileSync(file, JSON.stringify({ name: "v2-updated" }))
    const r2 = await get("/manifest.webmanifest", { "if-none-match": etag1 })
    expect(r2.status).toBe(200)
    expect(r2.headers.get("etag")).not.toBe(etag1)
    expect(await r2.json()).toEqual({ name: "v2-updated" })
  })

  it("returns 404 for /api/* and path traversal attempts", async () => {
    expect((await get("/api/health")).status).toBe(404)
    expect((await get("/%2e%2e%2fetc%2fpasswd")).status).toBe(404)
  })
})

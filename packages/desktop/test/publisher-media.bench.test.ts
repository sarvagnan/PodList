import { mkdtemp, rm, writeFile } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { describe, expect, it } from "vitest"
import { createArtworkCache, publisherMedia } from "../src/publisher-media.ts"

describe("PR #13 Performance Benchmarks (Desktop publisher-media)", () => {
  it("artwork delivery latency with disk cache + 512-file pruneDisk", async () => {
    const dir = await mkdtemp(join(tmpdir(), "podlist-artwork-bench-"))
    try {
      // Pre-populate 520 .art files on disk to trigger pruneDisk over 500+ files
      const dummy = Buffer.alloc(1024, 1)
      await Promise.all(
        Array.from({ length: 520 }, (_, i) =>
          writeFile(join(dir, `${String(i).padStart(64, "0")}.art`), dummy)
        )
      )

      const cache = createArtworkCache({
        cacheDir: dir,
        maxEntries: 64,
        maxDiskEntries: 512
      })
      const payload = new Uint8Array(8192).fill(42)
      const fetcher = async () =>
        new Response(payload, { headers: { "content-type": "image/jpeg" } })

      // Measure 32 artwork deliveries (every 16th triggers pruneDisk over 520+ files!)
      const t0 = performance.now()
      for (let i = 0; i < 32; i++) {
        const url = new URL("app://podlist/publisher/artwork")
        url.searchParams.set("url", `https://publisher.example/cover-${i}.jpg`)
        const res = await publisherMedia(new Request(url), url, "artwork", fetcher, {
          artworkCache: cache
        })
        expect(res.status).toBe(200)
      }
      const deliveryMs = performance.now() - t0
      const flush = (cache as { flush?: () => Promise<void> }).flush
      const tFlush0 = performance.now()
      if (flush) await flush()
      const flushMs = performance.now() - tFlush0

      console.log(
        `[BENCH] publisher-media 32x artwork delivery (with 520-file disk cache): ${deliveryMs.toFixed(2)} ms (bg flush: ${flushMs.toFixed(2)} ms)`
      )
    } finally {
      await rm(dir, { recursive: true, force: true })
    }
  }, 60_000)

  it("cache.set critical-path latency vs parallelized 520-file pruneDisk flush", async () => {
    const dir = await mkdtemp(join(tmpdir(), "podlist-artwork-set-bench-"))
    try {
      const dummy = Buffer.alloc(1024, 1)
      await Promise.all(
        Array.from({ length: 520 }, (_, i) =>
          writeFile(join(dir, `${String(i).padStart(64, "0")}.art`), dummy)
        )
      )
      const cache = createArtworkCache({
        cacheDir: dir,
        maxEntries: 64,
        maxDiskEntries: 512
      })
      const payload = new Uint8Array(8192).fill(7)

      const t0 = performance.now()
      for (let i = 0; i < 32; i++) {
        await cache.set(`https://publisher.example/art-${i}.jpg#256`, {
          bytes: payload,
          contentType: "image/jpeg",
          etag: `"etag${i}"`,
          cacheControl: "public, max-age=604800"
        })
      }
      const setMs = performance.now() - t0
      const tFlush0 = performance.now()
      await cache.flush?.()
      const flushMs = performance.now() - tFlush0

      console.log(
        `[BENCH] publisher-media 32x cache.set critical path (520-file disk cache): ${setMs.toFixed(2)} ms (parallel prune+flush: ${flushMs.toFixed(2)} ms)`
      )
      expect(setMs).toBeLessThan(50)
    } finally {
      await rm(dir, { recursive: true, force: true })
    }
  }, 60_000)
})

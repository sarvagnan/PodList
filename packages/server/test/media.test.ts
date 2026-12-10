import { afterAll, describe, expect, it } from "@effect/vitest"
import { Effect, Layer } from "effect"
import { HttpRouter, HttpServer } from "effect/http"
import { SqlClient } from "effect/sql"
import * as Database from "../src/Database.ts"
import { AudioRoute, Upstream } from "../src/Media.ts"

const seen: Array<Request> = []
const upstream = (request: Request) => {
  seen.push(request)
  return Promise.resolve(
    new Response("ID3audio-bytes", {
      status: request.headers.has("range") ? 206 : 200,
      headers: {
        "content-type": "audio/mpeg",
        "content-range": "bytes 0-4/14",
        "set-cookie": "tracker=1"
      }
    })
  )
}

const seeded = Layer.effectDiscard(
  Effect.gen(function* () {
    const sql = yield* SqlClient.SqlClient
    yield* sql`INSERT INTO subscription ${sql.insert({ id: "s", feed_url: "f", title: "t", subscribed_at: 0 })}`
    yield* sql`INSERT INTO episode ${sql.insert({
      id: "ep1",
      subscription_id: "s",
      guid: "g",
      title: "t",
      description: "",
      published: 0,
      audio_url: "https://cdn.example.test/ep1.mp3"
    })}`
  })
)

const { handler, dispose } = HttpRouter.toWebHandler(
  Layer.mergeAll(AudioRoute, seeded).pipe(
    Layer.provide(Database.layer(":memory:")),
    Layer.provide(HttpServer.layerServices),
    Layer.provide(Layer.succeed(Upstream, upstream))
  ),
  { disableLogger: true }
)
afterAll(() => dispose())

describe("audio proxy", () => {
  it("streams a catalogue Episode's audio, forwarding Range and dropping cookies", async () => {
    const response = await handler(
      new Request("http://podlist.test/api/episodes/ep1/audio", { headers: { range: "bytes=0-4" } })
    )
    expect(response.status).toBe(206)
    expect(await response.text()).toBe("ID3audio-bytes")
    expect(response.headers.get("content-type")).toBe("audio/mpeg")
    expect(response.headers.get("set-cookie")).toBeNull()
    expect(seen.at(-1)?.url).toBe("https://cdn.example.test/ep1.mp3")
    expect(seen.at(-1)?.method).toBe("GET")
    expect(seen.at(-1)?.headers.get("range")).toBe("bytes=0-4")
  })

  it("forwards HEAD requests upstream without downloading an audio body", async () => {
    const headSeen: Array<Request> = []
    const headApp = HttpRouter.toWebHandler(
      Layer.mergeAll(AudioRoute, seeded).pipe(
        Layer.provide(Database.layer(":memory:")),
        Layer.provide(HttpServer.layerServices),
        Layer.provide(
          Layer.succeed(Upstream, (request) => {
            headSeen.push(request)
            return Promise.resolve(
              new Response(null, {
                status: 200,
                headers: {
                  "content-type": "audio/mpeg",
                  "content-length": "12345678",
                  "accept-ranges": "bytes",
                  "set-cookie": "tracker=1"
                }
              })
            )
          })
        )
      ),
      { disableLogger: true }
    )
    try {
      const response = await headApp.handler(
        new Request("http://podlist.test/api/episodes/ep1/audio", { method: "HEAD" })
      )
      expect(response.status).toBe(200)
      expect(response.headers.get("content-type")).toBe("audio/mpeg")
      expect(response.headers.get("content-length")).toBe("12345678")
      expect(response.headers.get("accept-ranges")).toBe("bytes")
      expect(response.headers.get("set-cookie")).toBeNull()
      expect(await response.text()).toBe("")
      expect(headSeen).toHaveLength(1)
      expect(headSeen[0]?.method).toBe("HEAD")
    } finally {
      await headApp.dispose()
    }
  })

  it("aborts the upstream request when the client cancels before response headers arrive", async () => {
    let upstreamSignal: AbortSignal | undefined
    let releaseUpstream!: () => void
    const started = new Promise<void>((resolve) => {
      releaseUpstream = resolve
    })
    const abortApp = HttpRouter.toWebHandler(
      Layer.mergeAll(AudioRoute, seeded).pipe(
        Layer.provide(Database.layer(":memory:")),
        Layer.provide(HttpServer.layerServices),
        Layer.provide(
          Layer.succeed(Upstream, (request) => {
            upstreamSignal = request.signal
            releaseUpstream()
            return new Promise<Response>((_resolve, reject) => {
              request.signal.addEventListener("abort", () =>
                reject(new DOMException("Aborted", "AbortError"))
              )
            })
          })
        )
      ),
      { disableLogger: true }
    )
    try {
      const client = new AbortController()
      const pending = abortApp
        .handler(
          new Request("http://podlist.test/api/episodes/ep1/audio", { signal: client.signal })
        )
        .catch(() => undefined)
      await started
      expect(upstreamSignal?.aborted).toBe(false)
      client.abort()
      await new Promise((resolve) => setTimeout(resolve, 20))
      expect(upstreamSignal?.aborted).toBe(true)
      await pending
    } finally {
      await abortApp.dispose()
    }
  })

  it("aborts the upstream request and cancels the body when the client cancels mid-stream", async () => {
    let upstreamSignal: AbortSignal | undefined
    let bodyCancelled = false
    const streamApp = HttpRouter.toWebHandler(
      Layer.mergeAll(AudioRoute, seeded).pipe(
        Layer.provide(Database.layer(":memory:")),
        Layer.provide(HttpServer.layerServices),
        Layer.provide(
          Layer.succeed(Upstream, (request) => {
            upstreamSignal = request.signal
            const body = new ReadableStream<Uint8Array>({
              pull(controller) {
                controller.enqueue(new Uint8Array(16 * 1024))
              },
              cancel() {
                bodyCancelled = true
              }
            })
            return Promise.resolve(
              new Response(body, { status: 200, headers: { "content-type": "audio/mpeg" } })
            )
          })
        )
      ),
      { disableLogger: true }
    )
    try {
      const response = await streamApp.handler(
        new Request("http://podlist.test/api/episodes/ep1/audio")
      )
      const reader = response.body!.getReader()
      const first = await reader.read()
      expect(first.done).toBe(false)
      expect(upstreamSignal?.aborted).toBe(false)
      await reader.cancel()
      await new Promise((resolve) => setTimeout(resolve, 20))
      expect(bodyCancelled).toBe(true)
      expect(upstreamSignal?.aborted).toBe(true)
    } finally {
      await streamApp.dispose()
    }
  })

  it("refuses Episodes that are not in the catalogue", async () => {
    const response = await handler(new Request("http://podlist.test/api/episodes/nope/audio"))
    expect(response.status).toBe(404)
  })
})

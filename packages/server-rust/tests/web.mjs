// Run the actual PWA HTTP layers in Node without a browser, Vite or a built
// WASM binary. Transport's normal pre-WASM protocol fallback stays active.
import { registerHooks } from "node:module"
import assert from "node:assert/strict"

const server = new URL("../../server/package.json", import.meta.url).href
const loader = registerHooks({
  resolve(name, context, next) {
    if (name === "./core.wasm?url&no-inline")
      return { shortCircuit: true, url: "data:text/javascript,export default '/core.wasm'" }
    if (name.startsWith("@podlist/") || name === "effect" || name.startsWith("effect/"))
      return next(name, { ...context, parentURL: server })
    return next(name, context)
  }
})
const { Effect, Schema, Layer } = await import("effect")
const { Device, Operation, Protocol } = await import("@podlist/domain")
const { Transport } = await import("../../web/src/sync/Transport.ts")
const { LibraryClient } = await import("../../web/src/library/LibraryClient.ts")
loader.deregister()

async function webSession(base, cookie, feedUrl) {
  const original = globalThis.fetch
  let compressed = false
  // Supply the cookie jar and browser Origin, limited to this test server.
  globalThis.fetch = (input, options) => {
    const req = new Request(input, options)
    assert.equal(new URL(req.url).origin, base)
    req.headers.set("cookie", cookie)
    if (req.method !== "GET" && req.method !== "HEAD") req.headers.set("origin", base)
    if (req.headers.get("content-encoding") === "gzip") compressed = true
    return original(req)
  }
  try {
    await Effect.runPromise(
      Effect.gen(function* () {
        const sync = yield* Transport
        const library = yield* LibraryClient
        assert.equal(yield* sync.serverVersion, Protocol.version)
        yield* sync.registerDevice(
          Schema.decodeUnknownSync(Device.Device)({
            id: "browser",
            name: "Browser",
            kind: "pwa",
            registeredAt: 1
          })
        )
        assert.equal((yield* library.search("fixture"))[0].feedUrl, feedUrl)
        const sub = yield* library.subscribe(feedUrl)
        // Apps with their own database read the catalogue; the web client asks for its screens.
        const catalogue = yield* Effect.promise(() =>
          fetch(base + "/api/library/changes?since=0", {
            headers: { [Protocol.versionHeader]: String(Protocol.version) }
          }).then((response) => response.json())
        )
        assert.equal(catalogue.episodes[0].subscriptionId, sub.id)
        const edits = Array.from({ length: 24 }, (_, i) =>
          Schema.decodeUnknownSync(Operation.Operation)({
            deviceId: "browser",
            sequence: i + 1,
            recordedAt: 1800000000000 + i,
            id: "web-" + i,
            change: { _tag: "SetStar", episodeId: catalogue.episodes[0].id, starred: i % 2 === 1 }
          })
        )
        const ack = yield* sync.push(edits)
        assert.equal(ack.accepted, 24)
        assert.equal((yield* sync.push(edits)).accepted, 0)
        assert.equal((yield* sync.pull(1)).operations.length, 23)
        const state = (yield* sync.pull(0)).snapshot
        assert.equal(state.episodeStates[catalogue.episodes[0].id].starred, true)
        assert.equal((yield* sync.chapters(catalogue.episodes[0].id))[0].title, "Start")
        assert.equal((yield* library.refreshSubscription(sub.id))._tag, "NotDue")
        yield* library.unsubscribe(sub.id)
      }).pipe(Effect.provide(Layer.merge(Transport.layerHttp(base), LibraryClient.layerHttp(base))))
    )
    assert(compressed)
  } finally {
    globalThis.fetch = original
  }
}

let input = ""
for await (const chunk of process.stdin) input += chunk
const { base, cookie, feedUrl } = JSON.parse(input)
await webSession(base, cookie, feedUrl)

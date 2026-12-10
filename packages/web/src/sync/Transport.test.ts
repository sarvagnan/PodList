import { expect, it } from "@effect/vitest"
import { Operation, Protocol } from "@podlist/domain"
import { Effect, Schema } from "effect"
import { FetchHttpClient } from "effect/http"
import { vi } from "vitest"
import { Offline, SyncBlocked, Transport } from "./Transport.ts"

const operation = Schema.decodeUnknownSync(Operation.Operation)({
  id: "pending",
  deviceId: "web",
  sequence: 1,
  recordedAt: 1,
  change: { _tag: "SetStar", episodeId: "e", starred: true }
})

for (const scenario of [
  {
    status: 426,
    body: { _tag: "UpdateRequired", minimumProtocolVersion: 8, unsupportedOperations: ["Future"] },
    reason: "UpdateRequired",
    version: 8
  },
  {
    status: 422,
    body: {
      _tag: "UnsupportedOperation",
      serverProtocolVersion: 4,
      unsupportedOperations: ["Future"]
    },
    reason: "UnsupportedOperation",
    version: 4
  },
  {
    status: 200,
    body: { cursor: 9, snapshot: null, operations: [{ ...operation, change: { _tag: "Future" } }] },
    reason: "UpdateRequired",
    version: Protocol.version + 1
  }
] as const) {
  it.effect(
    `declares v8 and preserves ${scenario.status} ${scenario.reason} at the HTTP boundary`,
    () => {
      const fetch = vi.spyOn(globalThis, "fetch").mockImplementation(async (_input, init) => {
        expect(new Headers(init?.headers).get(Protocol.versionHeader)).toBe("8")
        return Response.json(scenario.body, { status: scenario.status })
      })
      return Effect.gen(function* () {
        const transport = yield* Transport
        const error = yield* (
          scenario.status === 422
            ? transport.push([operation]).pipe(Effect.asVoid)
            : transport.pull(8).pipe(Effect.asVoid)
        ).pipe(Effect.flip)
        expect(error).toBeInstanceOf(SyncBlocked)
        expect(error).toMatchObject({ reason: scenario.reason, protocolVersion: scenario.version })
      }).pipe(
        Effect.provide(Transport.layerHttp(location.origin)),
        Effect.ensuring(Effect.sync(() => fetch.mockRestore()))
      )
    }
  )
}

it.effect("malformed known operations remain ordinary response failures", () => {
  const fetch = vi.spyOn(globalThis, "fetch").mockResolvedValue(
    Response.json({
      cursor: 9,
      snapshot: null,
      operations: [{ ...operation, change: { _tag: "SetStar" } }]
    })
  )
  return Effect.gen(function* () {
    const transport = yield* Transport
    const error = yield* transport.pull(8).pipe(Effect.flip)
    expect(error).toBeInstanceOf(Offline)
    expect(error).not.toBeInstanceOf(SyncBlocked)
  }).pipe(
    Effect.provide(Transport.layerHttp(location.origin)),
    Effect.ensuring(Effect.sync(() => fetch.mockRestore()))
  )
})

it.effect("blocks a v5 emission before contacting an older server's push endpoint", () => {
  const requests: string[] = []
  const fetch = vi.spyOn(globalThis, "fetch").mockImplementation(async (input) => {
    requests.push(String(input))
    return Response.json({
      status: "ok",
      protocolVersion: 4,
      supportedOperations: ["PurgePlaylist"]
    })
  })
  return Effect.gen(function* () {
    const transport = yield* Transport
    const purge = Schema.decodeUnknownSync(Operation.Operation)({
      ...operation,
      change: { _tag: "PurgePlaylist", playlistId: "p" }
    })
    const error = yield* transport.push([purge]).pipe(Effect.flip)
    expect(error).toMatchObject({ reason: "UnsupportedOperation", protocolVersion: 4 })
    expect(requests).toHaveLength(1)
    expect(requests[0]).toContain("/api/health")
  }).pipe(
    Effect.provide(Transport.layerHttp(location.origin)),
    Effect.provideService(FetchHttpClient.Fetch, globalThis.fetch),
    Effect.ensuring(Effect.sync(() => fetch.mockRestore()))
  )
})

it.effect("caches serverVersion per session and invalidates on request or 422/426", () => {
  let healthCalls = 0
  let version = 8
  const mockFetch: typeof globalThis.fetch = async (input) => {
    const url = input instanceof Request ? input.url : String(input)
    if (url.includes("/api/health")) {
      healthCalls++
      return Response.json({ status: "ok", protocolVersion: version })
    }
    return Response.json(
      { _tag: "UnsupportedOperation", serverProtocolVersion: 7, unsupportedOperations: ["X"] },
      { status: 422 }
    )
  }
  const fetch = vi.spyOn(globalThis, "fetch").mockImplementation(mockFetch)
  return Effect.gen(function* () {
    const transport = yield* Transport
    expect(yield* transport.serverVersion!).toBe(8)
    expect(yield* transport.serverVersion!).toBe(8)
    expect(healthCalls).toBe(1)

    yield* transport.invalidateServerVersion!
    version = 8
    expect(yield* transport.serverVersion!).toBe(8)
    expect(healthCalls).toBe(2)

    // 422 invalidates the cached version too.
    yield* transport.push([operation]).pipe(Effect.flip)
    version = 7
    expect(yield* transport.serverVersion!).toBe(7)
    expect(healthCalls).toBe(3)

    // Outdated server versions (< current protocol) are not cached so upgrades take effect immediately.
    version = 8
    expect(yield* transport.serverVersion!).toBe(8)
    expect(healthCalls).toBe(4)
  }).pipe(
    Effect.provide(Transport.layerHttp(location.origin)),
    Effect.provideService(FetchHttpClient.Fetch, mockFetch),
    Effect.ensuring(Effect.sync(() => fetch.mockRestore()))
  )
})

it.effect(
  "gzip-compresses large POST bodies only after the server advertises Accept-Encoding: gzip",
  () => {
    const seen: Array<{ encoding: string | null; body: BodyInit | null | undefined }> = []
    let advertiseGzip = false
    const fetch = vi.spyOn(globalThis, "fetch").mockImplementation(async (input, init) => {
      const url = input instanceof Request ? input.url : String(input)
      if (url.includes("/api/sync/pull")) {
        return Response.json(
          { cursor: 1, snapshot: null, operations: [] },
          { headers: advertiseGzip ? { "accept-encoding": "gzip" } : {} }
        )
      }
      seen.push({
        encoding: new Headers(init?.headers).get("content-encoding"),
        body: init?.body
      })
      return Response.json({ cursor: 2, accepted: 1, acknowledged: [] })
    })
    const largeOps = Array.from({ length: 12 }, (_, i) =>
      Schema.decodeUnknownSync(Operation.Operation)({
        id: `op-${i}-${"x".repeat(60)}`,
        deviceId: "web",
        sequence: i,
        recordedAt: 1,
        change: { _tag: "SetStar", episodeId: `ep-${i}`, starred: true }
      })
    )
    return Effect.gen(function* () {
      const transport = yield* Transport
      // Before server advertises gzip, even large POSTs stay uncompressed.
      yield* transport.pull(0)
      yield* transport.push(largeOps)
      expect(seen[0]?.encoding).toBeNull()
      expect(typeof seen[0]?.body).toBe("string")

      // After server advertises gzip: small POST stays uncompressed, large POST is gzipped.
      advertiseGzip = true
      yield* transport.pull(1)
      yield* transport.push([operation])
      expect(seen[1]?.encoding).toBeNull()
      expect(typeof seen[1]?.body).toBe("string")

      yield* transport.push(largeOps)
      expect(seen[2]?.encoding).toBe("gzip")
      expect(seen[2]?.body).toBeInstanceOf(Uint8Array)
      const bytes = seen[2]?.body as Uint8Array
      const decompressed = yield* Effect.promise(() =>
        new Response(
          new Blob([bytes as BlobPart]).stream().pipeThrough(new DecompressionStream("gzip"))
        ).text()
      )
      const parsed = JSON.parse(decompressed) as { operations: Array<{ id: string }> }
      expect(parsed.operations).toHaveLength(largeOps.length)
      expect(bytes.byteLength).toBeLessThan(decompressed.length)
    }).pipe(
      Effect.provide(Transport.layerHttp(location.origin)),
      Effect.ensuring(Effect.sync(() => fetch.mockRestore()))
    )
  }
)

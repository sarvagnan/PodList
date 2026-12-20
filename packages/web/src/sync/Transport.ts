import { type Library as LibraryApi, PodListApi, type Subscriptions, Sync } from "@podlist/api"
import { type Device, type Library, Operation, Protocol } from "@podlist/domain"
import { Context, Effect, Layer, Schema } from "effect"
import { FetchHttpClient, HttpClient, HttpClientRequest, HttpClientResponse } from "effect/http"
import { HttpApiClient } from "effect/http-api"
import { getCoreWasm } from "../platform/CoreWasm.ts"

// How the sync engine reaches the server. The web build talks to the same origin
// (the server also serves the app); tests substitute an in-memory server.

export class Offline extends Error {
  override readonly name = "Offline"
}

export class SyncBlocked extends Offline {
  readonly reason: "UpdateRequired" | "UnsupportedOperation"
  readonly protocolVersion: number
  constructor(reason: "UpdateRequired" | "UnsupportedOperation", protocolVersion: number) {
    super(
      reason === "UpdateRequired"
        ? "Update PodList to keep syncing"
        : "Update the PodList server to keep syncing"
    )
    this.reason = reason
    this.protocolVersion = protocolVersion
  }
}

export class Transport extends Context.Service<
  Transport,
  {
    readonly serverVersion?: Effect.Effect<number, Offline>
    readonly invalidateServerVersion?: Effect.Effect<void>
    readonly bringOverCatalogue?: (
      payload: Subscriptions.BringOverRequest
    ) => Effect.Effect<void, Offline>
    readonly registerDevice: (device: Device.Device) => Effect.Effect<void, Offline>
    readonly push: (
      operations: ReadonlyArray<Operation.Operation>
    ) => Effect.Effect<Sync.PushResponse, Offline>
    readonly pull: (since: number) => Effect.Effect<Sync.PullResponse, Offline>
    readonly catalogue: (since: number) => Effect.Effect<LibraryApi.CatalogueChanges, Offline>
    readonly catalogueText?: (since: number) => Effect.Effect<string, Offline>
    /** An Episode's Chapters; the server resolves and caches them on first request. */
    readonly chapters: (episodeId: string) => Effect.Effect<ReadonlyArray<Library.Chapter>, Offline>
  }
>()("@podlist/web/Transport") {
  static readonly layerStandalone = Layer.succeed(
    Transport,
    Transport.of({
      registerDevice: () => Effect.fail(new Offline("This is a Standalone Device.")),
      push: () => Effect.fail(new Offline("This is a Standalone Device.")),
      pull: () => Effect.fail(new Offline("This is a Standalone Device.")),
      catalogue: () => Effect.fail(new Offline("This is a Standalone Device.")),
      chapters: () => Effect.succeed([])
    })
  )

  static readonly layerHttp = (baseUrl: string) =>
    Layer.effect(
      Transport,
      Effect.gen(function* () {
        let cachedServerVersion: number | undefined
        let serverAcceptsGzip = false
        const trackAcceptEncoding = (value: string | null | undefined) => {
          if (typeof value !== "string") return
          serverAcceptsGzip = value
            .toLowerCase()
            .split(",")
            .some((part) => part.trim().split(";")[0]?.trim() === "gzip")
        }
        const gzipString = async (encoded: string): Promise<Uint8Array<ArrayBuffer>> => {
          const stream = new Blob([encoded]).stream().pipeThrough(new CompressionStream("gzip"))
          return new Uint8Array(await new Response(stream).arrayBuffer())
        }
        const client = yield* HttpApiClient.make(PodListApi, {
          transformClient: (httpClient) =>
            httpClient.pipe(
              HttpClient.mapRequest(HttpClientRequest.prependUrl(baseUrl)),
              HttpClient.tap((response) =>
                Effect.sync(() => {
                  trackAcceptEncoding(response.headers["accept-encoding"])
                })
              )
            )
        })
        const offline = (e: unknown) => new Offline(e instanceof Error ? e.message : String(e))
        const invalidateServerVersion = Effect.sync(() => {
          cachedServerVersion = undefined
          serverAcceptsGzip = false
        })
        const json = (path: string, body?: unknown) =>
          Effect.tryPromise({
            try: async (signal) => {
              const headers: Record<string, string> = {
                "content-type": "application/json",
                [Protocol.versionHeader]: String(Protocol.version)
              }
              let requestBody: BodyInit | undefined
              if (body !== undefined) {
                const encoded = JSON.stringify(body)
                if (
                  serverAcceptsGzip &&
                  typeof CompressionStream !== "undefined" &&
                  new TextEncoder().encode(encoded).byteLength >= 1024
                ) {
                  requestBody = await gzipString(encoded)
                  headers["content-encoding"] = "gzip"
                } else {
                  requestBody = encoded
                }
              }
              const response = await fetch(`${baseUrl}/api/${path}`, {
                method: body === undefined ? "GET" : "POST",
                signal,
                headers,
                ...(requestBody === undefined ? {} : { body: requestBody })
              })
              trackAcceptEncoding(response.headers.get("accept-encoding"))
              if (response.status === 426 || response.status === 422) {
                cachedServerVersion = undefined
                const error = (await response.json()) as {
                  _tag?: string
                  minimumProtocolVersion?: number
                  serverProtocolVersion?: number
                }
                if (error._tag === "UpdateRequired")
                  throw new SyncBlocked(
                    "UpdateRequired",
                    error.minimumProtocolVersion ?? Protocol.version + 1
                  )
                if (error._tag === "UnsupportedOperation")
                  throw new SyncBlocked(
                    "UnsupportedOperation",
                    error.serverProtocolVersion ?? Protocol.legacyVersion
                  )
              }
              if (!response.ok) throw new Offline(`HTTP ${response.status}`)
              return (await response.json()) as unknown
            },
            catch: (error) => (error instanceof Offline ? error : offline(error))
          })
        const serverVersion = Effect.suspend(() => {
          if (cachedServerVersion !== undefined) return Effect.succeed(cachedServerVersion)
          return client.system.health().pipe(
            Effect.map((health) => {
              if (health.protocolVersion >= Protocol.version) {
                cachedServerVersion = health.protocolVersion
              }
              return health.protocolVersion
            }),
            Effect.mapError(offline)
          )
        })
        return Transport.of({
          serverVersion,
          invalidateServerVersion,
          bringOverCatalogue: (payload) =>
            client.subscriptions.bringOver({ payload }).pipe(
              Effect.asVoid,
              Effect.mapError(
                () =>
                  new Offline(
                    "Could not bring over the catalogue. Check that your PodList server is up to date and try again."
                  )
              )
            ),
          registerDevice: (device) =>
            client.sync
              .registerDevice({ payload: device })
              .pipe(Effect.asVoid, Effect.mapError(offline)),
          push: (operations) =>
            Effect.gen(function* () {
              const tags = operations.map((o) => o.change._tag)
              const required =
                getCoreWasm()?.requiredProtocolVersion(tags) ?? Protocol.requiredVersion(tags)
              if (required > Protocol.legacyVersion) {
                const version = yield* serverVersion
                if (version < required) {
                  cachedServerVersion = undefined
                  return yield* Effect.fail(new SyncBlocked("UnsupportedOperation", version))
                }
              }
              const raw = yield* json("sync/push", {
                operations: operations.map((operation) =>
                  Schema.encodeSync(Operation.Operation)(operation)
                )
              })
              return yield* Schema.decodeUnknownEffect(Sync.PushResponse)(raw).pipe(
                Effect.mapError(offline)
              )
            }),
          pull: (since) =>
            Effect.gen(function* () {
              const raw = yield* json(`sync/pull?since=${since}`)
              const unknown =
                typeof raw === "object" &&
                raw !== null &&
                "operations" in raw &&
                Array.isArray(raw.operations)
                  ? (getCoreWasm()?.unknownOperations(raw.operations) ??
                    Protocol.unknownOperations(raw.operations))
                  : []
              if (unknown.length)
                return yield* Effect.fail(new SyncBlocked("UpdateRequired", Protocol.version + 1))
              return yield* Schema.decodeUnknownEffect(Sync.PullResponse)(raw).pipe(
                Effect.mapError(offline)
              )
            }),
          catalogue: (since) =>
            client.library
              .changes({
                query: { since },
                headers: { [Protocol.versionHeader]: String(Protocol.version) }
              })
              .pipe(Effect.mapError(offline)),
          catalogueText: (since) =>
            client.library
              .changes({
                query: { since },
                headers: { [Protocol.versionHeader]: String(Protocol.version) },
                responseMode: "response-only"
              })
              .pipe(
                Effect.flatMap(HttpClientResponse.filterStatus((status) => status === 200)),
                Effect.flatMap((response) => response.text),
                Effect.mapError(offline)
              ),
          chapters: (id) =>
            client.library.chapters({ params: { id } }).pipe(Effect.mapError(offline))
        })
      })
    ).pipe(Layer.provide(FetchHttpClient.layer))
}

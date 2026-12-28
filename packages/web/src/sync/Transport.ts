import { PodListApi, Sync } from "@podlist/api"
import { type Device, type Library, Operation, Protocol } from "@podlist/domain"
import { Context, Effect, Layer, Schema } from "effect"
import { FetchHttpClient, HttpClient, HttpClientRequest } from "effect/http"
import { HttpApiClient } from "effect/http-api"
import { getCoreWasm } from "../platform/CoreWasm.ts"

// How the client reaches the server's sync API: the same origin, as the server also serves
// the app. Tests substitute an in-memory server.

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
    /** For staging disconnected playback reports only. A push still checks serverVersion. */
    readonly lastKnownServerVersion?: () => number | undefined
    readonly invalidateServerVersion?: Effect.Effect<void>
    readonly registerDevice: (device: Device.Device) => Effect.Effect<void, Offline>
    readonly push: (
      operations: ReadonlyArray<Operation.Operation>
    ) => Effect.Effect<Sync.PushResponse, Offline>
    readonly pull: (since: number) => Effect.Effect<Sync.PullResponse, Offline>
    /** An Episode's Chapters; the server resolves and caches them on first request. */
    readonly chapters: (episodeId: string) => Effect.Effect<ReadonlyArray<Library.Chapter>, Offline>
  }
>()("@podlist/web/Transport") {
  static readonly layerHttp = (baseUrl: string) =>
    Layer.effect(
      Transport,
      Effect.gen(function* () {
        let lastKnownServerVersion: number | undefined
        let versionCurrent = false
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
          versionCurrent = false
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
                versionCurrent = false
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
                if (error._tag === "UnsupportedOperation") {
                  lastKnownServerVersion = error.serverProtocolVersion ?? Protocol.legacyVersion
                  throw new SyncBlocked("UnsupportedOperation", lastKnownServerVersion)
                }
              }
              if (!response.ok) throw new Offline(`HTTP ${response.status}`)
              return (await response.json()) as unknown
            },
            catch: (error) => (error instanceof Offline ? error : offline(error))
          })
        const serverVersion = Effect.suspend(() => {
          if (versionCurrent && lastKnownServerVersion !== undefined)
            return Effect.succeed(lastKnownServerVersion)
          return client.system.health().pipe(
            Effect.map((health) => {
              lastKnownServerVersion = health.protocolVersion
              versionCurrent = health.protocolVersion >= Protocol.version
              return health.protocolVersion
            }),
            Effect.mapError(offline)
          )
        })
        return Transport.of({
          serverVersion,
          lastKnownServerVersion: () => lastKnownServerVersion,
          invalidateServerVersion,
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
                  versionCurrent = false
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
          chapters: (id) =>
            client.library.chapters({ params: { id } }).pipe(Effect.mapError(offline))
        })
      })
    ).pipe(Layer.provide(FetchHttpClient.layer))
}

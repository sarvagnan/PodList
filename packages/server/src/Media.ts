import { Media as MediaContract } from "@podlist/api"
import { Context, Effect } from "effect"
import { HttpRouter, HttpServerRequest, HttpServerResponse } from "effect/http"
import { SqlClient } from "effect/sql"

// Streams an Episode's audio through the server so the browser can store it for
// offline listening: same-origin, so no CORS. Only audio URLs from the catalogue are
// fetched, so this is not an open proxy. Range requests pass through for seeking.

/** How the server reaches podcast hosts; replaced in tests. */
export const Upstream = Context.Reference<(request: Request) => Promise<Response>>(
  "@podlist/server/Media/Upstream",
  { defaultValue: () => (request) => fetch(request) }
)

export const AudioRoute = HttpRouter.use((router) =>
  Effect.gen(function* () {
    const sql = yield* SqlClient.SqlClient
    const upstream = yield* Upstream
    // HttpRouter automatically dispatches HEAD requests to GET routes with request.method === "HEAD".
    yield* router.add("GET", MediaContract.audioPath, serveAudio(sql, upstream))
  })
)

const serveAudio = (sql: SqlClient.SqlClient, upstream: (request: Request) => Promise<Response>) =>
  Effect.gen(function* () {
    const { id } = yield* HttpRouter.params
    const request = yield* HttpServerRequest.HttpServerRequest
    const [episode] = yield* sql<{ audio_url: string }>`
      SELECT audio_url FROM episode WHERE id = ${id ?? ""}`.pipe(Effect.orDie)
    if (episode === undefined) return HttpServerResponse.text("No such Episode", { status: 404 })

    const headers = new Headers()
    for (const name of MediaContract.forwardedRequestHeaders) {
      const value = request.headers[name]
      if (value !== undefined) headers.set(name, value)
    }
    const method = request.method === "HEAD" ? "HEAD" : "GET"
    const controller = new AbortController()
    const response = yield* Effect.tryPromise((signal) =>
      upstream(
        new Request(episode.audio_url, {
          method,
          headers,
          redirect: "follow",
          signal: AbortSignal.any([controller.signal, signal])
        })
      )
    ).pipe(Effect.orElseSucceed(() => new Response("Upstream unreachable", { status: 502 })))

    const outHeaders = new Headers()
    for (const name of MediaContract.forwardedResponseHeaders) {
      const value = response.headers.get(name)
      if (value !== null) outHeaders.set(name, value)
    }
    if (method === "HEAD") {
      controller.abort()
      void response.body?.cancel().catch(() => undefined)
      return HttpServerResponse.fromWeb(
        new Response(null, { status: response.status, headers: outHeaders })
      )
    }
    const upstreamBody = response.body
    if (upstreamBody === null) {
      return HttpServerResponse.fromWeb(
        new Response(null, { status: response.status, headers: outHeaders })
      )
    }
    const reader = upstreamBody.getReader()
    const body = new ReadableStream<Uint8Array>({
      async pull(streamController) {
        try {
          const { done, value } = await reader.read()
          if (done) {
            streamController.close()
          } else {
            streamController.enqueue(value)
          }
        } catch (error) {
          controller.abort()
          streamController.error(error)
        }
      },
      async cancel(reason) {
        controller.abort()
        await reader.cancel(reason).catch(() => undefined)
      }
    })
    return HttpServerResponse.fromWeb(
      new Response(body, { status: response.status, headers: outHeaders })
    )
  })

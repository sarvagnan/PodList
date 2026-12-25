import { Protocol } from "@podlist/domain"
import { Schema } from "effect"
import { HttpApiEndpoint, HttpApiGroup, HttpApiSchema, OpenApi } from "effect/http-api"
import { PodListApi } from "./index.ts"
import {
  artworkPath,
  audioPath,
  forwardedRequestHeaders,
  forwardedResponseHeaders
} from "./Media.ts"
import { PlayingMessage } from "./Playing.ts"
import { livePath, Notification } from "./Reads.ts"

// Raw streaming and WebSocket routes use HttpRouter, rather than JSON handlers. Keep their
// contract alongside the typed API; no streaming body is buffered by an API codec.
const text = (status: number) =>
  Schema.String.pipe(HttpApiSchema.asText(), HttpApiSchema.status(status))
const bytes = (status: number, contentType: string) =>
  Schema.Uint8Array.pipe(HttpApiSchema.asUint8Array({ contentType }), HttpApiSchema.status(status))
const media = HttpApiGroup.make("media")
  .add(
    HttpApiEndpoint.get("audio", audioPath, {
      params: { id: Schema.String },
      success: [bytes(200, "*/*"), bytes(206, "*/*"), Schema.Void.pipe(HttpApiSchema.status(304))],
      error: [text(404), text(416), text(502)]
    }).annotate(OpenApi.Transform, (operation) => ({
      ...operation,
      description:
        "Streams only the Episode audio URL in the Library. Follows upstream redirects; upstream status/body pass through, including errors beyond those listed. No transcoding. Range, If-Range, If-None-Match and If-Modified-Since are forwarded. Response Content-Type, Content-Length, Content-Range, Accept-Ranges, ETag, Last-Modified and Cache-Control pass through.",
      parameters: [
        ...(operation.parameters ?? []),
        ...forwardedRequestHeaders.map((name) => ({
          name,
          in: "header",
          required: false,
          schema: { type: "string" }
        }))
      ],
      responses: {
        default: {
          description: "Other upstream status; body and Content-Type pass through unchanged.",
          content: { "*/*": { schema: { type: "string", format: "binary" } } }
        },
        ...Object.fromEntries(
          Object.entries(operation.responses as Record<string, object>).map(
            ([status, response]) => [
              status,
              {
                ...response,
                headers: Object.fromEntries(
                  forwardedResponseHeaders
                    .filter((name) => name !== "content-type")
                    .map((name) => [name, { schema: { type: "string" } }])
                )
              }
            ]
          )
        )
      }
    }))
  )
  .add(
    HttpApiEndpoint.get("artwork", artworkPath, {
      query: { url: Schema.String, size: Schema.optionalKey(Schema.String) },
      success: bytes(200, "image/webp"),
      error: [text(400), text(404), text(502)]
    }).annotate(
      OpenApi.Description,
      "HTTP(S) Artwork named in the Library only (or already cached). Size defaults to 512 and rounds up to 64, 128, 256 or 512; values above 512 use 512. Returns square WebP, Cache-Control: public, max-age=604800."
    )
  )

const live = HttpApiGroup.make("live").add(
  HttpApiEndpoint.get("notifications", livePath, {
    query: {
      state: Schema.optionalKey(
        Schema.NumberFromString.pipe(Schema.check(Schema.isInt(), Schema.isGreaterThanOrEqualTo(0)))
      ),
      library: Schema.optionalKey(
        Schema.NumberFromString.pipe(Schema.check(Schema.isInt(), Schema.isGreaterThanOrEqualTo(0)))
      ),
      deviceId: Schema.optionalKey(
        Schema.NonEmptyString.pipe(Schema.check(Schema.isMaxLength(128)))
      ),
      instance: Schema.optionalKey(
        Schema.NonEmptyString.pipe(Schema.check(Schema.isMaxLength(64)))
      ),
      protocol: Schema.optionalKey(Schema.NumberFromString.pipe(Schema.check(Schema.isInt())))
    },
    success: Schema.Void.pipe(HttpApiSchema.status(101)),
    error: [400, 403, 426, 429].map((status) => Schema.Void.pipe(HttpApiSchema.status(status)))
  }).annotate(OpenApi.Transform, (operation) => ({
    ...operation,
    description:
      'WebSocket. An Origin header must equal the request origin (the HTTPS proxy preserves Host and sets X-Forwarded-Proto). It is required, except from an app that authorizes with its device bearer token and sends none (v13). A connection with protocol=13, deviceId and instance also gets {"_tag":"Playing", ...} messages about the Playing Device: one after connecting, then at each change. They describe the connected Device, so `here`, `offer` and `commands` are its own. A server that can\'t offer this never sends one. Requests go to POST /api/playing; nothing is accepted on the socket. State and Library query cursors are nonnegative safe integers, default 0. On connect, sends current cursors immediately, coalescing all changes since the client\'s last cursors. Sends changed cursors within 500ms and a heartbeat every 15s. Notifications invalidate reads; pull State and refetch reads, rather than replaying messages. reset=true means a cursor moved backwards: pull since=0. Always refresh on reconnect and tab return. If the socket cannot connect, poll GET /api/live/cursors and compare both cursors. Limits: 64 concurrent sockets total, 8 per profile (optional deviceId, 1-128 characters; absent ids share a peer bucket), 32 per direct peer IP regardless of deviceId. Device ids are self-reported; forwarded IP headers are ignored. Admission exhaustion returns 429 before upgrade. Transport inbound messages, including fragmented messages, are limited to 1024 bytes (close 1009); any application message closes with 1008 and a 1s forced-close grace. Outbound queued bytes plus each frame are bounded to 16384 bytes; overflow or a write outstanding for 5s terminates the socket. Notifications coalesce at each cursor check without an application queue. Transport ping every 15s requires pong by the next tick (at most 30s). Browsers answer control frames automatically. Always recover through durable cursor catch-up or polling after a disconnect. Requires a paired device (ADR 0016).',
    parameters: [
      ...(operation.parameters ?? []),
      { name: "Origin", in: "header", required: false, schema: { type: "string" } }
    ],
    "x-websocket-message": Schema.toJsonSchemaDocument(Schema.Union([Notification, PlayingMessage]))
      .schema
  }))
)

/** Generated from the API definitions plus the raw streaming route contracts. */
export const openApiDocument = () => {
  const spec = OpenApi.fromApi(
    PodListApi.add(media)
      .add(live)
      .annotate(OpenApi.Title, "PodList HTTP API")
      .annotate(OpenApi.Version, String(Protocol.version))
  )

  for (const path of Object.values(spec.paths)) {
    for (const method of [
      "get",
      "post",
      "put",
      "patch",
      "delete",
      "head",
      "options",
      "trace"
    ] as const) {
      const operation = path[method]
      if (operation === undefined) continue
      if (path !== spec.paths["/api/health"]) {
        operation.security = [{ device: [] }, { browser: [] }, { localBrowser: [] }]
        operation.responses["401"] = { description: "Pair this device at /devices." }
      }
      if (operation.tags?.includes("media") || operation.tags?.includes("live")) continue
      if (operation.tags?.includes("reads") && operation.requestBody) {
        operation.responses["413"] = {
          description:
            "Read JSON request body exceeds 65536 bytes (64 KiB), before parsing; empty response body."
        }
      }
      if (operation.requestBody || operation.parameters?.length) {
        const declared = operation.responses["400"]
        operation.responses["400"] = {
          ...declared,
          description: `${declared ? "Declared error as JSON, or " : ""}Malformed request (HttpApiSchemaError); empty response body.`
        }
      }
    }
  }
  return {
    ...spec,
    info: {
      title: "PodList HTTP API",
      version: String(Protocol.version),
      description:
        "Single-user API. Pair at /devices. Library routes require a device bearer token or a same-origin session cookie (ADR 0016). Keep the server private to the tailnet. Protocol version is also returned by GET /api/health. Paths include /api; use the server origin as the base URL. JSON endpoints return an empty 400 response for malformed input (HttpApiSchemaError); infrastructure failures may return 5xx. The media streams and WebSocket endpoint use raw HttpRouter handlers. Online read pages default to 100 rows, maximum 200. Continuations are opaque, bound to query, page size and State/Library cursors, and freeze relative dates. A 409 ReadChanged requires restarting from the first page; malformed or expired tokens return 400 InvalidContinuation. Server restart invalidates tokens. View limits apply across the entire result, including counts. Search q and filter.text are limited to 1024 characters and 32 whitespace-separated words (400 for excess input). Podcast filters allow 200 ids of up to 256 characters. Read POST JSON bodies are limited to 65536 bytes before parsing (413). Saved Views and direct query compilation enforce the same limits and fail with 400 InvalidReadQuery, including counts. Library deletions, including failed Subscribe cleanup, advance the Library cursor and invalidate pages and live reads. Listening metadata includes removed Subscriptions and stored Episodes; combine it with State using Listening.stats on the viewing Device."
    },
    components: {
      ...spec.components,
      securitySchemes: {
        device: { type: "http", scheme: "bearer" },
        browser: { type: "apiKey", in: "cookie", name: "__Host-podlist" },
        localBrowser: { type: "apiKey", in: "cookie", name: "podlist-local" }
      }
    },
    security: [{ device: [] }, { browser: [] }, { localBrowser: [] }]
  }
}

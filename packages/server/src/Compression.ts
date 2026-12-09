import { ByteSize, Effect } from "effect"
import {
  HttpEffect,
  HttpIncomingMessage,
  HttpMiddleware,
  type HttpPlatform,
  HttpServerRequest,
  HttpServerResponse
} from "effect/http"

/**
 * Response compression preference order. Node 26 supports all four natively via `node:zlib`.
 * `HttpMiddleware.compression` skips 1xx/204/206/304, already-encoded responses, `no-transform`,
 * bodies under `minSize`, and non-compressible types (`image/*` except SVG, `audio/*`, `font/woff2`),
 * sets `Vary: Accept-Encoding`, and weakens strong ETags.
 */
export const responseCompressionAlgorithms = ["br", "zstd", "gzip", "deflate"] as const

/** Skip compression for tiny responses where framing overhead outweighs savings. */
export const responseCompressionMinSize = 512

/**
 * Upper bound on decompressed request bodies (covers 8 MiB OPML imports and bring-over transfers
 * while still rejecting zip bombs with 413). Route-specific limits like `ReadBodyLimit` override
 * `HttpIncomingMessage.MaxBodySize` to a tighter cap (64 KiB for `/api/reads/*`).
 */
export const maxDecompressedRequestBytes = ByteSize.mebibytes(16)

/** RFC 9110 Accept-Encoding response header advertising supported request body encodings. */
export const acceptedRequestEncodings = "gzip, deflate"

const decompressRequest = HttpMiddleware.decompression()
const compressResponse = HttpMiddleware.compression({
  algorithms: responseCompressionAlgorithms,
  minSize: responseCompressionMinSize
})

const advertiseRequestDecompression = <E, R>(
  httpApp: Effect.Effect<HttpServerResponse.HttpServerResponse, E, R>
) =>
  HttpEffect.withPreResponseHandler(httpApp, (request, response) =>
    Effect.succeed(
      request.url.startsWith("/api/") &&
        response.status !== 101 &&
        response.headers["accept-encoding"] === undefined
        ? HttpServerResponse.setHeader(response, "accept-encoding", acceptedRequestEncodings)
        : response
    )
  )

/**
 * Server-level HTTP response compression and request decompression middleware.
 *
 * Wrap the router with `HttpRouter.serve(routes, { middleware: wireCompressionMiddleware })` so
 * request decompression runs outside route-scoped body limits like `ReadBodyLimit`.
 */
export const wireCompressionMiddleware = <E, R>(
  httpApp: Effect.Effect<HttpServerResponse.HttpServerResponse, E, R>
): Effect.Effect<
  HttpServerResponse.HttpServerResponse,
  E,
  R | HttpServerRequest.HttpServerRequest | HttpPlatform.HttpPlatform
> =>
  Effect.gen(function* () {
    const request = yield* HttpServerRequest.HttpServerRequest
    const currentMax = yield* HttpIncomingMessage.MaxBodySize
    const withDecompression = decompressRequest(httpApp)
    const withLimit =
      request.headers["content-encoding"] !== undefined && currentMax === undefined
        ? Effect.provideService(
            withDecompression,
            HttpIncomingMessage.MaxBodySize,
            maxDecompressedRequestBytes
          )
        : withDecompression
    return yield* advertiseRequestDecompression(compressResponse(withLimit))
  })

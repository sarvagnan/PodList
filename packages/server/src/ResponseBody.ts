import { Effect, Option, Pull, Stream } from "effect"
import { HttpClientResponse } from "effect/http"

export const cancelBody = (response: HttpClientResponse.HttpClientResponse) => {
  const web = HttpClientResponse.toWeb(response)
  if (Option.isSome(web)) void web.value.body?.cancel().catch(() => undefined)
}

const readWebBoundedText = async (
  body: ReadableStream<Uint8Array>,
  limit: number,
  expected: number | undefined,
  tooLarge: string,
  signal: AbortSignal
): Promise<string> => {
  const reader = body.getReader()
  const onAbort = () => {
    void reader.cancel().catch(() => undefined)
  }
  signal.addEventListener("abort", onAbort, { once: true })
  const decoder = new TextDecoder("utf-8")
  const chunks: Array<string> = []
  let size = 0
  let complete = false
  try {
    for (;;) {
      const { done, value } = await reader.read()
      if (done) break
      size += value.byteLength
      if (size > limit) throw new Error(tooLarge)
      chunks.push(decoder.decode(value, { stream: true }))
    }
    if (expected !== undefined && size !== expected) throw new Error("Incomplete feed response")
    chunks.push(decoder.decode())
    complete = true
    return chunks.join("")
  } finally {
    signal.removeEventListener("abort", onAbort)
    if (!complete) await reader.cancel().catch(() => undefined)
    reader.releaseLock()
  }
}

export const readBoundedText = (
  response: HttpClientResponse.HttpClientResponse,
  limit: number,
  expected?: number,
  tooLarge = "Response is too large"
): Effect.Effect<string, Error> => {
  const contentLength = Number(response.headers["content-length"])
  if (Number.isFinite(contentLength) && contentLength > limit) {
    cancelBody(response)
    return Effect.fail(new Error(tooLarge))
  }
  const web = HttpClientResponse.toWeb(response)
  if (Option.isSome(web)) {
    const body = web.value.body
    if (body === null) return Effect.succeed("")
    return Effect.tryPromise({
      try: (signal) => readWebBoundedText(body, limit, expected, tooLarge, signal),
      catch: (e) => (e instanceof Error ? e : new Error(String(e)))
    })
  }
  return Effect.scoped(
    Effect.gen(function* () {
      const pull = yield* Stream.toPull(response.stream)
      const decoder = new TextDecoder("utf-8")
      const chunks: Array<string> = []
      let size = 0
      for (;;) {
        const batch = yield* Pull.catchDone(pull, () => Effect.succeed(undefined)).pipe(
          Effect.catch((e) =>
            e.reason._tag === "EmptyBodyError" ? Effect.succeed(undefined) : Effect.fail(e)
          )
        )
        if (batch === undefined) break
        for (const chunk of batch) {
          size += chunk.byteLength
          if (size > limit) return yield* Effect.fail(new Error(tooLarge))
          chunks.push(decoder.decode(chunk, { stream: true }))
        }
      }
      if (expected !== undefined && size !== expected)
        return yield* Effect.fail(new Error("Incomplete feed response"))
      chunks.push(decoder.decode())
      return chunks.join("")
    })
  )
}

import { Operation, State } from "@podlist/domain"
import { Effect, Fiber, Layer, Schema, SubscriptionRef } from "effect"
import * as Reactivity from "effect/reactivity/Reactivity"
import { SqlClient } from "effect/sql"
import { expect, it, vi } from "vitest"
import fixture from "../../../domain/protocol/sync-engine.json"
import { layerMemory } from "../platform/LocalDb.ts"
import { readConfirmedState, SyncEngine } from "./SyncEngine.ts"
import { Transport } from "./Transport.ts"

interface Exchange {
  path: string
  nativeOnly?: boolean
  sent?: unknown
  during?: unknown
  failure?: string
  response?: unknown
}

it("replays the offline client's sync exchanges and durable checkpoints", async () => {
  const db = layerMemory.pipe(Layer.provideMerge(Reactivity.layer))
  const initial = Schema.decodeUnknownSync(State.State)(fixture.steps[0]?.expected.confirmed)
  await Effect.runPromise(
    Effect.scoped(
      Effect.gen(function* () {
        const sql = yield* SqlClient.SqlClient
        yield* sql`INSERT INTO sync_meta VALUES ('deviceId','device'), ('registered','1')`
        const layer = SyncEngine.layer({
          defaults: initial.playbackSettings,
          deviceName: "test"
        }).pipe(Layer.provide(Transport.layerHttp(location.origin)))
        yield* Effect.gen(function* () {
          const engine = yield* SyncEngine
          const record = (input: unknown) =>
            Effect.gen(function* () {
              const op = Schema.decodeUnknownSync(Operation.Operation)(input)
              const clock = vi.spyOn(Date, "now").mockReturnValue(op.recordedAt)
              const id = vi
                .spyOn(crypto, "randomUUID")
                .mockReturnValue(op.id as ReturnType<Crypto["randomUUID"]>)
              try {
                yield* engine.record(op.change)
              } finally {
                clock.mockRestore()
                id.mockRestore()
              }
            })
          let requests: Exchange[] = []
          const paths: string[] = []
          const fetch = vi.spyOn(globalThis, "fetch").mockImplementation(async (input, init) => {
            const url = new URL(input instanceof Request ? input.url : String(input))
            paths.push(url.pathname + url.search)
            const req = requests.shift()
            if (!req) throw new Error("Unexpected request")
            if (req.sent)
              expect(
                JSON.parse(typeof init?.body === "string" ? init.body : "").operations
              ).toEqual(req.sent)
            if (req.during) await Effect.runPromise(record(req.during))
            if (req.failure === "offline") throw new Error("response lost")
            if (req.failure)
              return Response.json(
                { _tag: req.failure, minimumProtocolVersion: 8 },
                { status: 426 }
              )
            return Response.json(req.response)
          })
          try {
            for (const step of fixture.steps) {
              paths.length = 0
              if (step.operation) {
                requests =
                  step.operation.change._tag === "PurgePlaylist"
                    ? [
                        {
                          path: "/api/health",
                          response: { status: "ok", protocolVersion: step.version }
                        }
                      ]
                    : []
                const exit = yield* Effect.exit(record(step.operation))
                expect(exit._tag).toBe(step.refused ? "Failure" : "Success")
                expect(requests).toHaveLength(0)
              } else {
                const exchanges: Exchange[] = step.requests ?? []
                requests = exchanges.filter((req) => !req.nativeOnly)
                const expectedPaths = requests.map((req) => req.path)
                if (!requests.length && step.action === "sync") {
                  const fiber = yield* Effect.forkScoped(engine.runInBackground)
                  yield* Effect.sleep("10 millis")
                  yield* Fiber.interrupt(fiber)
                } else {
                  const result = yield* Effect.result(engine.sync)
                  if (step.failure) {
                    expect(result._tag).toBe("Failure")
                    if (result._tag === "Failure" && step.failure !== "offline")
                      expect(result.failure).toMatchObject({ reason: step.failure })
                  } else expect(result._tag).toBe("Success")
                }
                expect(paths).toEqual(expectedPaths)
              }
              const meta = Object.fromEntries(
                (yield* sql<{ key: string; value: string }>`SELECT * FROM sync_meta`).map((r) => [
                  r.key,
                  r.value
                ])
              )
              const durableConfirmed = (yield* readConfirmedState(initial.playbackSettings))
                .confirmed
              expect(JSON.parse(JSON.stringify(durableConfirmed))).toEqual(step.expected.confirmed)
              expect(yield* SubscriptionRef.get(engine.state)).toEqual(step.expected.local)
              expect(
                (yield* sql<{ operation: string }>`SELECT operation FROM outbox ORDER BY seq`).map(
                  (row) => JSON.parse(row.operation)
                )
              ).toEqual(step.expected.outbox)
              expect(Number(meta.userCursor ?? 0)).toBe(step.expected.user)
              expect(Number(meta.catalogueCursor ?? 0)).toBe(step.expected.library)
            }
          } finally {
            fetch.mockRestore()
          }
        }).pipe(Effect.provide(layer))
      }).pipe(Effect.provide(db))
    )
  )
})

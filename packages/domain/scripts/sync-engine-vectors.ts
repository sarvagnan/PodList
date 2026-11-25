import { Schema } from "effect"
import { Operation, Protocol, State, SyncRules } from "../src/index.ts"
import { initialState } from "./protocol.ts"

export function buildSyncEngineVectors() {
  const op = (sequence: number, change: unknown) =>
    Schema.decodeUnknownSync(Operation.Operation)({
      id: `00000000-0000-4000-8000-00000000000${sequence}`,
      sequence,
      change,
      deviceId: "device",
      recordedAt: 100 + sequence
    })
  const a = op(0, { _tag: "SetStar", episodeId: "a", starred: true })
  const b = op(1, { _tag: "SetStar", episodeId: "b", starred: true })
  const purge = op(2, { _tag: "PurgePlaylist", playlistId: "p" })
  const initial = initialState()
  let replica: SyncRules.Replica = {
    confirmed: initial,
    local: initial,
    outbox: [],
    user: 0,
    library: 0
  }
  const encode = Schema.encodeSync(State.State)
  const checkpoint = () => ({
    confirmed: encode(replica.confirmed),
    local: encode(replica.local),
    outbox: replica.outbox.map((op) => Schema.encodeSync(Operation.Operation)(op)),
    user: replica.user,
    library: replica.library
  })
  const edit = (operation: Operation.Operation, version: number) => {
    const before = replica
    replica = SyncRules.commit(replica, { kind: "edit", operation, serverVersion: version })
    return {
      action: "edit",
      operation,
      version,
      refused: replica === before,
      expected: checkpoint()
    }
  }
  type Exchange = {
    path: string
    response?: unknown
    failure?: string
    during?: Operation.Operation
    nativeOnly?: boolean
    sent?: Operation.Operation[]
  }
  const push = (failure?: string): Exchange => ({
    path: "/api/sync/push",
    sent: [...replica.outbox],
    ...(failure ? { failure } : { response: { cursor: 999, accepted: 0 } })
  })
  const page = (cursor: number, more = false): Exchange => {
    const path = `/api/library/changes?since=${replica.library}`
    replica = SyncRules.commit(replica, { kind: "library", cursor })
    return { path, response: { cursor, subscriptions: [], episodes: [], more } }
  }
  const pullPath = () => `/api/sync/pull?since=${replica.user}`
  const failed = (path: string, failure = "offline"): Exchange => ({ path, failure })
  const pull = (cursor: number, during?: Operation.Operation): Exchange => {
    const path = pullPath()
    const sent = replica.outbox
    const snapshot =
      replica.user === 0 ? State.applyOperations(replica.confirmed, sent).state : null
    const response = { cursor, snapshot, operations: snapshot ? [] : sent }
    if (during)
      replica = SyncRules.commit(replica, {
        kind: "edit",
        operation: during,
        serverVersion: Protocol.version
      })
    replica = SyncRules.commit(replica, { kind: "pull", ...response, sent })
    return { path, response, ...(during ? { during } : {}) }
  }
  const sync = (action: "sync" | "retry", requests: Exchange[], failure: string | null = null) => ({
    action,
    requests,
    failure,
    expected: checkpoint()
  })
  const independent = (): Exchange => ({ ...page(replica.library), nativeOnly: true })
  return {
    protocolVersion: Protocol.version,
    steps: [
      edit(a, 4),
      sync("sync", [push("offline"), independent()], "offline"),
      sync("sync", [push(), failed(pullPath()), independent()], "offline"),
      sync(
        "sync",
        [push(), pull(8, b), page(17, true), failed("/api/library/changes?since=17")],
        "offline"
      ),
      sync("sync", [push(), pull(10), page(24)]),
      edit(purge, 4),
      edit(purge, 5),
      edit(op(3, { _tag: "SetStar", episodeId: "c", starred: true }), 4),
      sync(
        "sync",
        [{ path: "/api/health", response: { status: "ok", protocolVersion: 4 } }, independent()],
        "UnsupportedOperation"
      ),
      sync("sync", [], "UnsupportedOperation"),
      sync(
        "retry",
        [
          { path: "/api/health", response: { status: "ok", protocolVersion: 5 } },
          push(),
          failed(pullPath(), "UpdateRequired"),
          independent()
        ],
        "UpdateRequired"
      ),
      sync("sync", [], "UpdateRequired"),
      sync("retry", [
        { path: "/api/health", response: { status: "ok", protocolVersion: 5 } },
        push(),
        pull(13),
        page(27)
      ])
    ]
  }
}

import type { Operation } from "./Operation.ts"
import * as Protocol from "./Protocol.ts"
import * as State from "./State.ts"

/** Commit the server's pull, then replay only edits still in the local outbox. */
export function rebuild(
  previous: State.State,
  pull: { readonly snapshot: State.State | null; readonly operations: ReadonlyArray<Operation> },
  pending: ReadonlyArray<Operation>
) {
  const confirmed = pull.snapshot ?? State.applyOperations(previous, pull.operations).state
  return { confirmed, local: State.applyOperations(confirmed, pending).state }
}

export interface Replica {
  confirmed: State.State
  local: State.State
  outbox: readonly Operation[]
  user: number
  library: number
}

type Commit =
  | { kind: "edit"; operation: Operation; serverVersion: number }
  | {
      kind: "pull"
      cursor: number
      snapshot: State.State | null
      operations: readonly Operation[]
      sent: readonly Operation[]
    }
  | { kind: "library"; cursor: number }

/** Only successful commits change durable state. A push on its own acknowledges nothing. */
export function commit(replica: Replica, event: Commit): Replica {
  switch (event.kind) {
    case "edit": {
      if (Protocol.requiredVersion([event.operation.change._tag]) > event.serverVersion)
        return replica
      const local = State.apply(replica.local, event.operation.change, {
        at: event.operation.recordedAt
      })
      return { ...replica, local, outbox: [...replica.outbox, event.operation] }
    }
    case "pull": {
      const sent = new Set(event.sent.map((op) => op.id))
      const outbox = replica.outbox.filter((op) => !sent.has(op.id))
      return {
        ...replica,
        ...rebuild(replica.confirmed, event, outbox),
        outbox,
        user: event.cursor
      }
    }
    case "library":
      return { ...replica, library: event.cursor }
  }
}

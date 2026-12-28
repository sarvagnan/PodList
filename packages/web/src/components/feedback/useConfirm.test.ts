import { Toast } from "@base-ui/react/toast"
import { RegistryContext } from "@effect/atom-react"
import { Operation } from "@podlist/domain"
import { Schema } from "effect"
import { AtomRegistry } from "effect/reactivity"
import { act, createElement } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"

const harness = vi.hoisted(() => ({
  undoError: false,
  undoneChanges: [] as Array<ReadonlyArray<unknown>>
}))

vi.mock("@tanstack/react-router", () => ({
  useRouter: () => ({ state: { location: { href: "/views/default" } } })
}))

vi.mock("../../app/episodeActions.ts", async () => {
  const { Effect } = await import("effect")
  const { Atom } = await import("effect/reactivity")
  const undoStackAtom = Atom.make<ReadonlyArray<unknown>>([]).pipe(Atom.keepAlive)
  const redoStackAtom = Atom.make<ReadonlyArray<unknown>>([]).pipe(Atom.keepAlive)
  const undoAtom = Atom.fn((changes: ReadonlyArray<unknown>) =>
    Effect.suspend(() => {
      if (harness.undoError) return Effect.fail(new Error("offline"))
      harness.undoneChanges.push(changes)
      return Effect.succeed([] as ReadonlyArray<unknown>)
    })
  )
  return { undoStackAtom, redoStackAtom, undoAtom }
})

import { redoStackAtom, undoStackAtom } from "../../app/episodeActions.ts"
import { confirmToastTimeout, useConfirm, useUndoRedo } from "./useConfirm.ts"

const sampleChange = Schema.decodeUnknownSync(Operation.Change)({
  _tag: "MoveEntry",
  playlistId: "p1",
  episodeId: "e1",
  after: null
})

let registry: AtomRegistry.AtomRegistry
let root: Root
let host: HTMLDivElement
let confirmFn: ReturnType<typeof useConfirm>
let undoRedoFn: ReturnType<typeof useUndoRedo>
let latestToasts: ReturnType<typeof Toast.useToastManager>["toasts"] = []
let manager: ReturnType<typeof Toast.useToastManager>

function Probe() {
  confirmFn = useConfirm()
  undoRedoFn = useUndoRedo()
  manager = Toast.useToastManager()
  latestToasts = manager.toasts
  return createElement(
    Toast.Viewport,
    null,
    manager.toasts
      .filter((t) => !t.limited)
      .map((toast) =>
        createElement(
          Toast.Root,
          { key: toast.id, toast },
          createElement(Toast.Description),
          createElement(Toast.Action),
          createElement(Toast.Close, { "aria-label": "Dismiss" }, "x")
        )
      )
  )
}

beforeEach(async () => {
  harness.undoError = false
  harness.undoneChanges = []
  latestToasts = []
  registry = AtomRegistry.make()
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
  await act(async () => {
    root.render(
      createElement(
        RegistryContext.Provider,
        { value: registry },
        createElement(Toast.Provider, { limit: 1 }, createElement(Probe))
      )
    )
  })
})

afterEach(async () => {
  await act(async () => {
    manager.close()
  })
  await act(async () => root.unmount())
  host.remove()
  registry.dispose()
})

it("sets auto-dismiss timeout on undoable confirmations while keeping retry toasts persistent", async () => {
  const step = { message: "Removed “Alpha” from Queue", undo: [sampleChange] }
  await act(async () => {
    confirmFn(step, async () => step)
  })
  expect(latestToasts).toHaveLength(1)
  expect(latestToasts[0]?.description).toBe("Removed “Alpha” from Queue")
  expect(latestToasts[0]?.timeout).toBe(confirmToastTimeout)

  harness.undoError = true
  await act(async () => {
    await undoRedoFn()
  })
  const retry = latestToasts.find((t) => t.transitionStatus !== "ending")
  expect(retry?.timeout).toBe(0)
  expect(retry?.actionProps?.children).toBe("Undo")
})

it("closes the previous confirmation toast when adding a new one so old toasts never resurface", async () => {
  const first = { message: "Removed “First”", undo: [sampleChange] }
  const second = { message: "Removed “Second”", undo: [sampleChange] }
  const third = { message: "Removed “Third”", undo: [sampleChange] }
  await act(async () => {
    confirmFn(first, async () => first)
  })
  await act(async () => {
    confirmFn(second, async () => second)
  })
  await act(async () => {
    confirmFn(third, async () => third)
  })

  const active = latestToasts.filter((t) => t.transitionStatus !== "ending")
  expect(active.map((t) => t.description)).toEqual(["Removed “Third”"])
  expect(latestToasts.some((t) => t.limited)).toBe(false)

  await act(async () => {
    manager.close(active[0]!.id)
  })
  expect(latestToasts.filter((t) => t.transitionStatus !== "ending")).toEqual([])
})

it("suppresses toast when toast: false is passed while still recording undo for Cmd/Ctrl-Z", async () => {
  const step = { message: "Moved “Beta”", undo: [sampleChange] }
  await act(async () => {
    confirmFn(step, async () => step, undefined, { toast: false })
  })

  expect(latestToasts.filter((t) => t.transitionStatus !== "ending")).toEqual([])
  expect(registry.get(undoStackAtom)).toHaveLength(1)

  await act(async () => {
    await undoRedoFn()
  })
  expect(harness.undoneChanges).toHaveLength(1)
  expect(registry.get(undoStackAtom)).toHaveLength(0)
  const undone = latestToasts.find((t) => t.transitionStatus !== "ending")
  expect(undone?.description).toBe("Undone: Moved “Beta”")
})

it("leaves a cancelled Redo available without announcing success", async () => {
  const step = { message: "Rewound Queue", undo: [sampleChange] }
  await act(async () => {
    confirmFn(step, async () => null)
    await undoRedoFn()
    await undoRedoFn(undefined, true)
  })
  expect(registry.get(redoStackAtom)).toHaveLength(1)
  expect(registry.get(undoStackAtom)).toHaveLength(0)
  expect(latestToasts.some((t) => t.description === "Redone: Rewound Queue")).toBe(false)
})

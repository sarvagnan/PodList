import { RegistryProvider } from "@effect/atom-react"
import { AsyncResult } from "effect/reactivity"
import { createElement } from "react"
import { renderToStaticMarkup } from "react-dom/server"
import { expect, it } from "vitest"
import type { DataStatus } from "../data/DataLayer.ts"
import { useCanEdit } from "./hooks.ts"
import { syncStatusAtom } from "./runtime.ts"

function EditButton() {
  return createElement("button", { disabled: !useCanEdit() }, "Edit")
}

it("keeps edits disabled from the first render until sync allows them", () => {
  const render = (status: AsyncResult.AsyncResult<DataStatus>) =>
    renderToStaticMarkup(
      createElement(
        RegistryProvider,
        { initialValues: [[syncStatusAtom, status, { skipInitialRun: true }]] },
        createElement(EditButton)
      )
    )
  const syncing = { ready: false, writable: true, pending: 0, lastSyncedAt: null, error: null }
  const ready = { ...syncing, ready: true }
  const offline = { ...ready, writable: false }
  expect(render(AsyncResult.initial())).toContain("disabled")
  expect(render(AsyncResult.success(syncing))).toContain("disabled")
  expect(render(AsyncResult.success(ready))).not.toContain("disabled")
  expect(render(AsyncResult.success(offline))).toContain("disabled")
})

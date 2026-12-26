import { Toast } from "@base-ui/react/toast"
import { RegistryContext, useAtomSet } from "@effect/atom-react"
import { useRouter } from "@tanstack/react-router"
import { useCallback, useContext } from "react"
import { redoStackAtom, type Undoable, undoAtom, undoStackAtom } from "../../app/episodeActions.ts"
import { restoredEntriesAtom } from "../../app/restoredEntries.ts"
import { redoUnavailable, undoUnavailable } from "../../lib/connectionMessage.ts"
import type { Outcome } from "../../lib/episodeActions.ts"

let nextId = 0
/** Each step's Undo toast, so ⌘Z can close the toast of the step it takes back. */
export const toastOfStep = new Map<number, string>()
/** What each step's Undo brings back, so ⌘Z can put focus on it too. */
export const focusOfStep = new Map<number, () => HTMLElement | null>()
/** The currently active confirmation toast, closed before replacing so old toasts never backlog. */
let activeToast: string | null = null
/** Auto-dismiss delay for undoable confirmation toasts (Cmd/Ctrl-Z remains available afterwards). */
export const confirmToastTimeout = 5000

export interface ConfirmOptions {
  /** Joins this step to the last one with the same key, if that was moments ago. */
  readonly merge?: string
  /** Set false to record the undo step without showing a toast (e.g. direct reordering). */
  readonly toast?: boolean
}

const replaceToast = (
  toasts: ReturnType<typeof Toast.useToastManager>,
  options: Parameters<ReturnType<typeof Toast.useToastManager>["add"]>[0]
): string => {
  if (activeToast !== null) toasts.close(activeToast)
  const id = toasts.add({
    ...options,
    onClose: () => {
      if (activeToast === id) activeToast = null
      options.onClose?.()
    }
  })
  activeToast = id
  return id
}
/** Says something once, briefly. */
export function useNotice() {
  const toasts = Toast.useToastManager()
  return useCallback(
    (description: string) => {
      replaceToast(toasts, { description, timeout: 5000 })
    },
    [toasts]
  )
}

/** Edits in quick succession to one thing (a View's conditions) are one step: Undo goes
 * back to before the first of them. */
let burst: { key: string; id: number; at: number; undo: Outcome["undo"] } | null = null
const burstMillis = 2000

/** How many steps Cmd/Ctrl-Z can take back. */
const depth = 30

/** After Undo, where focus goes: the given element once it is back (a restored row
 * arrives a moment later), else what had focus when the step was taken, else the screen's
 * heading. The toast's Undo button is going away, and focus must not fall to the page. */
export const refocus = (find: (() => HTMLElement | null) | undefined, origin: Element | null) => {
  let frames = 60
  const attempt = () => {
    const target = find?.()
    if (target) return target.focus()
    if (--frames > 0 && find) return requestAnimationFrame(attempt)
    if (origin instanceof HTMLElement && origin.isConnected) return origin.focus()
    document.querySelector<HTMLElement>("main h1")?.focus({ preventScroll: true })
  }
  requestAnimationFrame(attempt)
}

// Serialize server and local steps without dropping quick successive keyboard commands.
let pending = Promise.resolve()

export function useUndoRedo() {
  const toasts = Toast.useToastManager()
  const registry = useContext(RegistryContext)
  const undo = useAtomSet(undoAtom, { mode: "promise" })
  const router = useRouter()
  const offerRestored = useAtomSet(restoredEntriesAtom)
  const setStack = useAtomSet(undoStackAtom)
  const setRedo = useAtomSet(redoStackAtom)
  return useCallback(
    function run(given?: Undoable, redo = false, origin: Element | null = null): Promise<void> {
      pending = pending.then(async () => {
        const stack = registry.get(redo ? redoStackAtom : undoStackAtom)
        const step = given ?? stack.at(-1)
        if (step === undefined) {
          replaceToast(toasts, {
            description: redo ? "Nothing to redo" : "Nothing to undo",
            timeout: 3000
          })
          return
        }
        // A toast double-click may have queued its already-consumed step.
        if (!stack.some((s) => s.id === step.id)) return
        const originHref = router.state.location.href
        try {
          if (redo) {
            const outcome = await step.again()
            if (outcome.restored?.length)
              offerRestored({ entries: outcome.restored, origin: originHref })
            setRedo((stack) => stack.filter((s) => s.id !== step.id))
            setStack((stack) => [...stack, { id: step.id, again: step.again, ...outcome }])
          } else {
            await step.undoAsync?.()
            const entries = await undo(step.undo)
            if (entries.length) offerRestored({ entries, origin: originHref })
            setStack((stack) => stack.filter((s) => s.id !== step.id))
            setRedo((stack) => [...stack, step])
            burst = null
            const find = focusOfStep.get(step.id)
            const active = document.activeElement
            if (
              find ||
              origin ||
              active === null ||
              active === document.body ||
              !active.isConnected
            )
              refocus(entries.length === 0 ? find : undefined, origin)
          }
          const own = toastOfStep.get(step.id)
          if (own !== undefined) {
            toasts.close(own)
            toastOfStep.delete(step.id)
          }
          replaceToast(toasts, {
            description: `${redo ? "Redone" : "Undone"}: ${step.message}`,
            timeout: 4000
          })
        } catch {
          // Keep the step and a persistent retry button, including on touch-only Devices.
          const own = toastOfStep.get(step.id)
          if (own !== undefined) {
            toasts.close(own)
            toastOfStep.delete(step.id)
          }
          const retry = replaceToast(toasts, {
            description: redo ? redoUnavailable : undoUnavailable,
            timeout: 0,
            actionProps: {
              children: redo ? "Redo" : "Undo",
              onClick: () => void run(step, redo, origin)
            }
          })
          toastOfStep.set(step.id, retry)
        }
      })
      return pending
    },
    [registry, toasts, undo, setStack, setRedo, router, offerRestored]
  )
}

/**
 * Confirms a step with a toast. A step that can be taken back goes on the undo stack,
 * and its toast offers Undo; Cmd/Ctrl-Z (UndoShortcut) reaches it after the toast is gone.
 */
export function useConfirm() {
  const toasts = Toast.useToastManager()
  const takeBack = useUndoRedo()
  const setStack = useAtomSet(undoStackAtom)
  const setRedo = useAtomSet(redoStackAtom)
  return useCallback(
    (
      given: Outcome,
      again: () => Promise<Outcome>,
      /** Finds what Undo brings back, to put focus on it (WKEY-03). */
      focus?: () => HTMLElement | null,
      /** Merge key (string) or confirmation options (e.g. `{ toast: false }` for reorders). */
      mergeOrOptions?: string | ConfirmOptions
    ) => {
      const merge = typeof mergeOrOptions === "string" ? mergeOrOptions : mergeOrOptions?.merge
      const showToast = typeof mergeOrOptions === "string" ? true : (mergeOrOptions?.toast ?? true)
      const origin = document.activeElement
      if (given.undo.length === 0 && given.undoAsync === undefined) {
        if (showToast) replaceToast(toasts, { description: given.message, timeout: 4000 })
        return
      }
      const now = Date.now()
      const joined =
        merge !== undefined && burst !== null && burst.key === merge && now - burst.at < burstMillis
          ? burst
          : null
      if (joined !== null) {
        // The earlier step gives way to this one, which undoes the whole burst.
        setStack((stack) => stack.filter((step) => step.id !== joined.id))
        const earlier = toastOfStep.get(joined.id)
        if (earlier !== undefined) toasts.close(earlier)
        toastOfStep.delete(joined.id)
        focusOfStep.delete(joined.id)
      }
      const outcome = joined === null ? given : { ...given, undo: joined.undo }
      const id = ++nextId
      burst = merge === undefined ? null : { key: merge, id, at: now, undo: outcome.undo }
      const step = { id, ...outcome, again }
      setStack((stack) => [...stack.slice(1 - depth), step])
      setRedo([])
      if (showToast) {
        const toast: string = replaceToast(toasts, {
          description: outcome.message,
          // Auto-dismisses (Base UI pauses the timer on hover/focus); Cmd/Ctrl-Z remains available.
          timeout: confirmToastTimeout,
          actionProps: {
            children: "Undo",
            onClick: () => void takeBack(step, false, origin)
          },
          onClose: () => {
            if (toastOfStep.get(id) === toast) toastOfStep.delete(id)
          }
        })
        toastOfStep.set(id, toast)
      }
      if (focus) focusOfStep.set(id, focus)
    },
    [toasts, takeBack, setStack, setRedo]
  )
}

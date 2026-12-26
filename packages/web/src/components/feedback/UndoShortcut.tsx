import { useEffect } from "react"
import { useUndoRedo } from "./useConfirm.ts"

const editing = (el: Element | null) =>
  el instanceof HTMLElement &&
  (el.isContentEditable ||
    el instanceof HTMLTextAreaElement ||
    (el instanceof HTMLInputElement && !["checkbox", "radio", "range", "button"].includes(el.type)))

/**
 * Cmd/Ctrl-Z takes back the latest step and Cmd/Ctrl-Shift-Z (or Ctrl-Y) does it again,
 * outside text fields, which keep their own undo.
 */
export function UndoShortcut() {
  const run = useUndoRedo()

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (!(event.metaKey || event.ctrlKey) || event.altKey) return
      const key = event.key.toLowerCase()
      const isRedo =
        (key === "z" && event.shiftKey) || (key === "y" && event.ctrlKey && !event.shiftKey)
      const isUndo = key === "z" && !event.shiftKey
      if ((!isUndo && !isRedo) || editing(document.activeElement)) return
      event.preventDefault()
      void run(undefined, isRedo)
    }
    document.addEventListener("keydown", onKey)
    return () => document.removeEventListener("keydown", onKey)
  }, [run])
  return null
}

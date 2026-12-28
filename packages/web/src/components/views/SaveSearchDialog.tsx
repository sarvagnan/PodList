import { useAtomSet } from "@effect/atom-react"
import { useNavigate } from "@tanstack/react-router"
import { recordAtom } from "../../app/runtime.ts"
import { useDialogDraft } from "../../lib/dialogDraft.ts"
import { saveViewChange, type ViewData } from "../../lib/viewEdit.ts"
import { NameDialog } from "../feedback/NameDialog.tsx"

/** Saves a Search, its words and any conditions, as a View, which needs a name
 * (CONTEXT.md › Search). */
export function SaveSearchDialog({
  view: draft,
  open,
  onOpenChange
}: {
  readonly view: ViewData
  readonly open: boolean
  readonly onOpenChange: (open: boolean) => void
}) {
  const saved = useDialogDraft({ kind: "view", name: "", view: draft })
  const record = useAtomSet(recordAtom, { mode: "promise" })
  const navigate = useNavigate()
  return (
    <NameDialog
      open={open}
      onOpenChange={onOpenChange}
      title="Save as a View"
      description="Keeps this search, with its conditions, and shows its latest matches whenever you open it. You can change it later with Edit View."
      submitLabel="Save View"
      draft={saved}
      validate={(name) => (name ? null : "A View needs a name.")}
      onSave={async (name, close) => {
        const view: ViewData = { ...draft, id: crypto.randomUUID(), name }
        await record(saveViewChange(view))
        close()
        await navigate({ to: "/views/$viewId", params: { viewId: view.id } })
      }}
    />
  )
}

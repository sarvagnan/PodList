import type { Dialog } from "@base-ui/react/dialog"
import { useAppState } from "../../app/hooks.ts"
import { useDialogDraft } from "../../lib/dialogDraft.ts"
import { NameDialog } from "../feedback/NameDialog.tsx"
import { usePlaylistActions } from "./usePlaylistActions.ts"

/** Names a new Playlist; a Playlist needs a name. */
export function NewPlaylistDialog({
  open,
  onOpenChange,
  onOpenChangeComplete,
  finalFocus
}: {
  readonly open: boolean
  readonly onOpenChange: (open: boolean) => void
  readonly onOpenChangeComplete?: (open: boolean) => void
  readonly finalFocus?: Dialog.Popup.Props["finalFocus"]
}) {
  const draft = useDialogDraft({ kind: "playlist", name: "", clearOnPlayed: false })
  const { clearOnPlayed } = draft.draft
  const { create } = usePlaylistActions()
  const state = useAppState()
  return (
    <NameDialog
      open={open}
      onOpenChange={onOpenChange}
      onOpenChangeComplete={onOpenChangeComplete}
      finalFocus={finalFocus}
      title="New Playlist"
      submitLabel="Create"
      draft={draft}
      validate={(name) => {
        if (!name) return "A Playlist needs a name."
        if (state?.playlists.some((p) => p.name.toLowerCase() === name.toLowerCase()))
          return `There’s already a Playlist called “${name}”.`
        return null
      }}
      onSave={async (name, close) => {
        await create(name, clearOnPlayed)
        close()
      }}
    >
      <label className="mt-4 flex items-start gap-3">
        <input
          type="checkbox"
          checked={clearOnPlayed}
          onChange={(event) => draft.update({ clearOnPlayed: event.target.checked })}
          className="mt-1 size-4 shrink-0 accent-primary"
        />
        <span>
          <span className="block text-row font-medium">Clear on Played</span>
          <span className="block text-small text-muted-foreground">
            An Entry leaves once its Episode is Played, wherever you heard it.
          </span>
        </span>
      </label>
    </NameDialog>
  )
}

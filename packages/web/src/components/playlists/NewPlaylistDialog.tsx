import { Dialog } from "@base-ui/react/dialog"
import { X } from "lucide-react"
import { useId, useRef, useState } from "react"
import { useAppState, useCanEdit } from "../../app/hooks.ts"
import { useBackLayers } from "../../lib/backLayers.ts"
import { useDialogDraft } from "../../lib/dialogDraft.ts"
import { wrapTab } from "../../lib/focusTrap.ts"
import { DraftNotice } from "../feedback/DraftNotice.tsx"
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
  const canEdit = useCanEdit()
  const id = useId()
  const {
    draft: saved,
    update,
    clear,
    unsaved,
    retry
  } = useDialogDraft({ kind: "playlist", name: "", clearOnPlayed: false })
  const { name } = saved
  const close = (next: boolean) => {
    if (!next) clear()
    onOpenChange(next)
  }
  const nameField = useRef<HTMLInputElement>(null)
  const { clearOnPlayed } = saved
  const [error, setError] = useState<string | null>(null)
  const { create } = usePlaylistActions()
  const state = useAppState()
  useBackLayers(open ? 1 : 0, () => close(false))
  const save = async () => {
    if (!canEdit) return
    const trimmed = name.trim()
    if (trimmed === "") {
      setError("A Playlist needs a name.")
      return
    }
    // Two of the same name couldn't be told apart in the sidebar or the Next/Last picker.
    if (state?.playlists.some((p) => p.name.toLowerCase() === trimmed.toLowerCase())) {
      setError(`There’s already a Playlist called “${trimmed}”.`)
      return
    }
    await create(name.trim(), clearOnPlayed)
    close(false)
  }
  return (
    <Dialog.Root
      open={open}
      onOpenChange={close}
      {...(onOpenChangeComplete === undefined ? {} : { onOpenChangeComplete })}
    >
      <Dialog.Portal>
        <Dialog.Backdrop className="fixed inset-0 z-40 bg-black/40 transition-opacity data-[ending-style]:opacity-0 data-[starting-style]:opacity-0" />
        <Dialog.Popup
          data-sheet="dialog"
          onKeyDown={wrapTab}
          initialFocus={nameField}
          {...(finalFocus === undefined ? {} : { finalFocus })}
          className="fixed inset-x-0 bottom-0 z-50 max-h-[90dvh] overflow-y-auto rounded-t-2xl bg-card px-5 pt-5 pb-[max(env(safe-area-inset-bottom),20px)] shadow-xl transition-transform data-[ending-style]:translate-y-full data-[starting-style]:translate-y-full md:inset-auto md:top-1/2 md:left-1/2 md:w-[min(26rem,calc(100vw-32px))] md:-translate-x-1/2 md:-translate-y-1/2 md:rounded-2xl md:data-[ending-style]:translate-y-[-45%] md:data-[ending-style]:opacity-0 md:data-[starting-style]:translate-y-[-45%] md:data-[starting-style]:opacity-0"
        >
          <div className="flex items-start justify-between gap-4">
            <Dialog.Title className="font-heading text-xl font-semibold">New Playlist</Dialog.Title>
            <Dialog.Close
              aria-label="Close"
              className="-mt-1 -mr-2 grid size-10 shrink-0 place-items-center rounded-full text-muted-foreground hover:bg-secondary active:bg-input"
            >
              <X aria-hidden="true" className="size-5" />
            </Dialog.Close>
          </div>
          <label htmlFor={`${id}-name`} className="mt-4 block text-row font-medium">
            Name
          </label>
          <input
            ref={nameField}
            id={`${id}-name`}
            type="text"
            value={name}
            required
            aria-invalid={error !== null}
            aria-describedby={error ? `${id}-error` : undefined}
            onChange={(event) => {
              update({ name: event.target.value })
              setError(null)
            }}
            onKeyDown={(event) => {
              if (event.key === "Enter") void save()
            }}
            className="mt-1.5 min-h-11 w-full rounded-lg border border-field bg-card px-3 py-2 text-row"
          />
          {error && (
            <p id={`${id}-error`} className="mt-1 text-small text-destructive">
              {error}
            </p>
          )}
          <label className="mt-4 flex items-start gap-3">
            <input
              type="checkbox"
              checked={clearOnPlayed}
              onChange={(event) => update({ clearOnPlayed: event.target.checked })}
              className="mt-1 size-4 shrink-0 accent-primary"
            />
            <span>
              <span className="block text-row font-medium">Clear on Played</span>
              <span className="block text-small text-muted-foreground">
                An Entry leaves once its Episode is Played, wherever you heard it.
              </span>
            </span>
          </label>
          <DraftNotice unsaved={unsaved} retry={retry} />
          <div className="mt-5 grid grid-cols-2 gap-3">
            <Dialog.Close className="h-11 rounded-full bg-secondary font-semibold text-secondary-foreground hover:bg-input active:bg-input/70">
              Cancel
            </Dialog.Close>
            <button
              type="button"
              disabled={!canEdit}
              onClick={() => void save()}
              className="h-11 rounded-full bg-primary font-semibold text-primary-foreground hover:bg-primary/90 active:bg-primary/80"
            >
              Create
            </button>
          </div>
        </Dialog.Popup>
      </Dialog.Portal>
    </Dialog.Root>
  )
}

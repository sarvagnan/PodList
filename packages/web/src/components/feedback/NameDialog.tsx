import { Dialog } from "@base-ui/react/dialog"
import { X } from "lucide-react"
import { type ReactNode, useId, useRef, useState } from "react"
import { useCanEdit } from "../../app/hooks.ts"
import { useBackLayers } from "../../lib/backLayers.ts"
import { wrapTab } from "../../lib/focusTrap.ts"
import { DraftNotice } from "./DraftNotice.tsx"

export function NameDialog({
  open,
  onOpenChange,
  onOpenChangeComplete,
  finalFocus,
  title,
  description,
  submitLabel,
  draft: {
    draft: { name },
    update,
    clear,
    unsaved,
    retry
  },
  validate,
  onSave,
  children
}: {
  readonly open: boolean
  readonly onOpenChange: (open: boolean) => void
  readonly onOpenChangeComplete?: ((open: boolean) => void) | undefined
  readonly finalFocus?: Dialog.Popup.Props["finalFocus"]
  readonly title: string
  readonly description?: string
  readonly submitLabel: string
  readonly draft: {
    readonly draft: { readonly name: string }
    readonly update: (patch: { name: string }) => void
    readonly clear: () => void
    readonly unsaved: boolean
    readonly retry: () => void
  }
  readonly validate: (trimmed: string) => string | null
  readonly onSave: (trimmed: string, close: () => void) => Promise<void>
  readonly children?: ReactNode
}) {
  const canEdit = useCanEdit()
  const id = useId()
  const nameField = useRef<HTMLInputElement>(null)
  const [error, setError] = useState<string | null>(null)
  const close = (next: boolean) => {
    if (!next) clear()
    onOpenChange(next)
  }
  useBackLayers(open ? 1 : 0, () => close(false))
  const save = async () => {
    if (!canEdit) return
    const trimmed = name.trim()
    const problem = validate(trimmed)
    if (problem) {
      setError(problem)
      return
    }
    await onSave(trimmed, () => close(false))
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
            <Dialog.Title className="font-heading text-xl font-semibold">{title}</Dialog.Title>
            <Dialog.Close
              aria-label="Close"
              className="-mt-1 -mr-2 grid size-10 shrink-0 place-items-center rounded-full text-muted-foreground hover:bg-secondary active:bg-input"
            >
              <X aria-hidden="true" className="size-5" />
            </Dialog.Close>
          </div>
          {description && (
            <Dialog.Description className="mt-1 text-row text-muted-foreground">
              {description}
            </Dialog.Description>
          )}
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
          {children}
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
              {submitLabel}
            </button>
          </div>
        </Dialog.Popup>
      </Dialog.Portal>
    </Dialog.Root>
  )
}

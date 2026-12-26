import { useAtomSet, useAtomValue } from "@effect/atom-react"
import { AsyncResult } from "effect/reactivity"
import { CloudOff } from "lucide-react"
import { retrySyncAtom, syncStatusAtom } from "../../app/runtime.ts"
import { serverUnavailable } from "../../lib/connectionMessage.ts"
import { useOnline } from "../../lib/useOnline.ts"

export function SyncIndicator({ variant }: { readonly variant: "phone" | "desktop" }) {
  const status = AsyncResult.getOrElse(useAtomValue(syncStatusAtom), () => null)
  const retry = useAtomSet(retrySyncAtom)
  const online = useOnline()
  const unreachable = !online || (status?.error ?? null) !== null
  const pending = status?.pending ?? 0
  const showing = unreachable || pending > 0
  const title = status?.syncBlocked
    ? status.error
    : unreachable
      ? online
        ? serverUnavailable
        : "Offline"
      : "Saving changes…"
  const detail = status?.syncBlocked
    ? "Pending edits stay in this tab. Keep it open until they sync. Sync is paused. Update, then retry."
    : `${pending ? `${pending} ${pending === 1 ? "change is" : "changes are"} pending in this tab. Closing it drops unsent changes. ` : ""}${unreachable ? "New edits need a connection to your server." : ""}`
  // Web writes briefly show a status. Reserve its row while idle, and keep the
  // changing pending count off the visual line so wrapping cannot move the player/toast.
  return (
    <div
      // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- Keep the live region on its existing layout wrapper.
      role="status"
      data-sync-feedback={variant}
      className={`${showing ? "" : "invisible "}${
        variant === "desktop"
          ? "flex min-h-10 shrink-0 items-start gap-2 px-2.5 py-2 text-small text-muted-foreground"
          : "mx-2.5 mb-1.5 flex min-h-10 shrink-0 items-center gap-2 rounded-lg bg-secondary px-3 py-1.5 text-small text-muted-foreground"
      }`}
    >
      <CloudOff aria-hidden="true" className="mt-px size-4 shrink-0" />
      <div className={unreachable ? undefined : "flex flex-1 items-center justify-between gap-2"}>
        <span className="block font-semibold text-foreground">{title}</span>
        <span className={unreachable ? undefined : "sr-only"}>{detail}</span>
        <button
          type="button"
          onClick={() => retry()}
          className="ml-2 rounded px-2 py-1 font-semibold text-primary underline"
        >
          Retry
        </button>
      </div>
    </div>
  )
}

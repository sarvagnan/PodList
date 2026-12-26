import { Toast } from "@base-ui/react/toast"
import { useAtomValue } from "@effect/atom-react"
import { X } from "lucide-react"
import { useEffect, useState } from "react"
import { drawerAtom } from "../../app/drawer.ts"
import { feedRefreshAtom } from "../../app/feedRefresh.ts"
import { FeedRefreshStatus } from "../library/DesktopFeedRefresh.tsx"
import { desktopBuild } from "../shell/DesktopPanes.tsx"

/**
 * Confirmations with Undo, just above the player: where the eye already is after acting
 * on a row, and clear of the bottom tabs (FLOW-04). Announced politely. With the Now
 * Playing drawer open they show inside it, in a strip it keeps free at its foot: within
 * its focus trap (WKEY-03), over none of its controls (WKEY-04), and lighter than its
 * dark sheet so they don't read as one of its buttons (APPEAR-10).
 */
export function Toasts() {
  const { toasts } = Toast.useToastManager()
  const drawerOpen = useAtomValue(drawerAtom).open
  const [drawer, setDrawer] = useState<HTMLElement | null>(null)
  useEffect(() => {
    if (!drawerOpen) return setDrawer(null)
    // The drawer's sheet mounts a moment after it opens.
    let frame = 0
    const find = () => {
      const sheet = document.querySelector<HTMLElement>('[data-sheet="drawer"]')
      if (sheet) setDrawer(sheet)
      else frame = requestAnimationFrame(find)
    }
    find()
    return () => cancelAnimationFrame(frame)
  }, [drawerOpen])
  const inDrawer = drawer !== null
  // A sheet or dialog open over the page (Add to a Playlist, Add podcasts, a confirmation):
  // toasts wait behind it rather than cover its controls (WKEY-04), and return when it
  // closes. The modal says its own outcome inside itself.
  const [modal, setModal] = useState(false)
  useEffect(() => {
    const check = () => setModal(document.querySelector('[data-sheet="dialog"]') !== null)
    check()
    const observer = new MutationObserver(check)
    observer.observe(document.body, { childList: true, subtree: true })
    return () => observer.disconnect()
  }, [])
  // While a toast shows, focused rows scroll clear of it too, not just of the player.
  const showing = !modal && toasts.some((toast) => !toast.limited)
  const refreshing = useAtomValue(
    feedRefreshAtom,
    (status) => !desktopBuild && status.kind !== "idle"
  )
  const feedbackSpace = (showing ? 5 : 0) + (!modal && refreshing ? 5 : 0)
  useEffect(() => {
    document.documentElement.style.setProperty("--toast-space", `${feedbackSpace}rem`)
  }, [feedbackSpace])
  return (
    // Only a real container: null would put the toasts nowhere, not on the page.
    <Toast.Portal {...(drawer ? { container: drawer } : {})}>
      <Toast.Viewport
        data-feedback-region=""
        hidden={modal}
        className={
          inDrawer
            ? "absolute inset-x-3 bottom-[max(env(safe-area-inset-bottom),0.75rem)] z-10 mx-auto h-0 max-w-md"
            : "fixed inset-x-3 bottom-[calc(var(--bottom-stack,10.5rem)+0.5rem)] z-[60] mx-auto h-0 max-w-md md:right-auto md:bottom-[max(112px,calc(var(--desktop-player,0px)+8px))] md:left-[256px] md:mx-0 md:w-[min(26rem,calc(100vw-288px))]"
        }
      >
        {!desktopBuild && (
          <FeedRefreshStatus
            className={`surface-dark absolute inset-x-0 flex items-center gap-2 rounded-xl py-1.5 pr-1.5 pl-4 text-row text-player-foreground shadow-lg ${showing ? "bottom-20" : "bottom-0"} ${inDrawer ? "border border-white/25 bg-player-track" : "bg-player"}`}
          />
        )}
        {/* Replacements clear the previous toast immediately so two Undo buttons never coexist. */}
        {(() => {
          const visible = toasts.filter((toast) => !toast.limited)
          const shown = visible.some((toast) => toast.transitionStatus !== "ending")
            ? visible.filter((toast) => toast.transitionStatus !== "ending")
            : visible
          return shown
        })().map((toast) => (
          <Toast.Root
            key={toast.id}
            toast={toast}
            // A toast is announced as a dialog, so it is named by what it says (AX-01).
            aria-label={typeof toast.description === "string" ? toast.description : "Notice"}
            className={`surface-dark absolute inset-x-0 bottom-0 flex items-center gap-2 rounded-xl py-1.5 pr-1.5 pl-4 text-row text-player-foreground shadow-lg transition-opacity data-[ending-style]:opacity-0 data-[starting-style]:opacity-0 ${inDrawer ? "border border-white/25 bg-player-track" : "bg-player"}`}
          >
            <Toast.Description className="line-clamp-3 min-w-0 flex-1" />
            <Toast.Action className="h-10 rounded-lg px-3 font-semibold text-[#9db4ff] hover:bg-white/10" />
            <Toast.Close
              aria-label="Dismiss"
              className="grid size-10 place-items-center rounded-lg text-player-muted hover:bg-white/10"
            >
              <X aria-hidden="true" className="size-4" />
            </Toast.Close>
          </Toast.Root>
        ))}
      </Toast.Viewport>
    </Toast.Portal>
  )
}

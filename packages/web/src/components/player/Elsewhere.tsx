import { AlertDialog } from "@base-ui/react/alert-dialog"
import { useAtomSet, useAtomValue } from "@effect/atom-react"
import { AsyncResult } from "effect/reactivity"
import { Laptop, Smartphone, Tablet, X } from "lucide-react"
import { type ReactNode, useEffect, useRef } from "react"
import { useShownValue } from "../../app/hooks.ts"
import { playingViewAtom, toldAtom } from "../../app/playing.ts"
import { playbackAtom, replacedChoicesAtom } from "../../app/runtime.ts"
import { useBackLayers } from "../../lib/backLayers.ts"
import { wrapTab } from "../../lib/focusTrap.ts"
import { replacedMessage } from "../../lib/playChoices.ts"
import { formatTime } from "../../lib/time.ts"
import type { PlayingChoice, PlayingOther } from "../../platform/Playing.ts"
import { episodeSummarySeed, type Told } from "../../playback/Playback.ts"
import { useNotice } from "../feedback/useConfirm.ts"

// Playing across Devices (docs/design/playing-across-devices.md): what another Device plays, how
// to control it or move it here, the question on Play, and what to say once.

const useChoose = () => {
  const control = useAtomSet(playbackAtom)
  return (choice: PlayingChoice) => control({ _tag: "choose", choice })
}

const clock = (at: number) =>
  new Date(at).toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" })

/** "Played on Pixel 2 minutes ago", for a Device whose app is too old to say more. */
export function useRecentlyPlayed() {
  const { bar } = useAtomValue(playingViewAtom)
  if (bar._tag !== "RecentlyPlayed") return null
  const minutes = Math.floor((Date.now() - bar.at) / 60_000)
  const ago = minutes < 1 ? "just now" : minutes === 1 ? "1 minute ago" : `${minutes} minutes ago`
  return `Played on ${bar.name} ${ago}`
}

function Choice({
  children,
  onClick,
  disabled = false,
  main = false
}: {
  readonly children: ReactNode
  readonly onClick: () => void
  readonly disabled?: boolean
  readonly main?: boolean
}) {
  return (
    <button
      type="button"
      disabled={disabled}
      onClick={onClick}
      className={`h-9 shrink-0 rounded-full px-3.5 text-small font-semibold whitespace-nowrap pointer-coarse:h-11 disabled:opacity-50 ${main ? "border border-transparent bg-player-foreground text-player hover:bg-player-foreground/90 active:bg-player-foreground/75" : "bg-player-track text-player-foreground hover:bg-player-track/80 active:bg-player-track/60 disabled:hover:bg-player-track"}`}
    >
      {children}
    </button>
  )
}

// The iPhone and iPad apps are of the kind `desktop` too, so their names tell, as in the Apple apps.
const DeviceIcon = ({ kind, name }: Pick<PlayingOther, "kind" | "name">) => {
  const Icon =
    kind === "android" || /iphone/i.test(name) ? Smartphone : /ipad/i.test(name) ? Tablet : Laptop
  return <Icon aria-hidden="true" className="size-4 shrink-0" />
}

/** The line about the other Device, with what can be done. Nothing while this one plays alone. */
export function ElsewhereLine({ className = "" }: { readonly className?: string }) {
  const { bar, moving, offer } = useAtomValue(playingViewAtom)
  const choose = useChoose()
  const line = () => {
    if (moving)
      return {
        icon: null,
        text: "Moving playback here…",
        actions: <Choice onClick={() => choose("cancel")}>Cancel</Choice>
      }
    if (bar._tag === "PlayingOn") {
      const { device, controlling, canControl, waiting } = bar
      return {
        icon: <DeviceIcon {...device} />,
        text: controlling
          ? waiting
            ? `Asking ${device.name}…`
            : `Controlling ${device.name}`
          : `Playing on ${device.name}`,
        actions: (
          <>
            {controlling ? (
              <Choice onClick={() => choose("releaseControl")}>Stop controlling</Choice>
            ) : (
              <Choice disabled={!canControl} onClick={() => choose("control")}>
                Control
              </Choice>
            )}
            <Choice main={!controlling} onClick={() => choose("moveHere")}>
              Move here
            </Choice>
          </>
        )
      }
    }
    if (bar._tag === "Lost")
      return {
        icon: <DeviceIcon {...bar.device} />,
        text: `${bar.device.name} stopped answering at ${clock(bar.device.heardAt)}`,
        actions: (
          <Choice main onClick={() => choose("continueHere")}>
            Continue here
          </Choice>
        )
      }
    if (offer)
      return {
        icon: null,
        text: `${offer.name} was at ${formatTime(offer.position)}`,
        actions: (
          <>
            <Choice onClick={() => choose("jump")}>Jump to {formatTime(offer.position)}</Choice>
            <button
              type="button"
              aria-label="Dismiss"
              onClick={() => choose("dismissJump")}
              className="grid size-9 shrink-0 place-items-center rounded-full text-player-muted hover:bg-player-track pointer-coarse:size-11"
            >
              <X aria-hidden="true" className="size-4" />
            </button>
          </>
        )
      }
    return null
  }
  const shown = line()
  // The button that was pressed is often gone in the next state: focus stays in this line, or
  // goes to what the player shows then, and doesn't fall to the page.
  const root = useRef<HTMLDivElement>(null)
  const held = useRef(false)
  useEffect(() => {
    if (!held.current || document.activeElement !== document.body) return
    const near = root.current?.closest("section, [data-sheet]")
    const next =
      root.current?.querySelector<HTMLElement>("button:not(:disabled)") ??
      near?.querySelector<HTMLElement>("[data-play]")
    next?.focus()
  })
  return (
    <div
      ref={root}
      onFocus={() => {
        held.current = true
      }}
      onBlur={(event) => {
        // A button that goes away has nowhere to give its focus.
        if (event.relatedTarget !== null) held.current = false
      }}
      className={
        shown ? `flex flex-wrap items-center justify-end gap-x-3 gap-y-1.5 ${className}` : "hidden"
      }
    >
      <p
        // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- Keep the live region styled as a paragraph.
        role="status"
        className="flex min-w-0 grow basis-[9rem] items-center gap-2 text-small font-medium"
      >
        {shown?.icon}
        <span className="line-clamp-2 min-w-0 break-words">{shown?.text}</span>
      </p>
      {shown && <span className="flex shrink-0 items-center gap-2">{shown.actions}</span>}
    </div>
  )
}

/** Asked only when Play is pressed here while another Device plays. */
export function PlayQuestion() {
  const { bar, question } = useAtomValue(playingViewAtom)
  const choose = useChoose()
  const there = useShownValue((shown) => (shown?.other ? shown.title : ""))
  const first = useRef<HTMLButtonElement>(null)
  // Its words stay while it fades out.
  const asked = useRef(question)
  const open = question !== null
  const wasOpen = useRef(false)
  const from = useRef<HTMLElement | null>(null)
  if (open && !wasOpen.current) from.current = document.activeElement as HTMLElement | null
  wasOpen.current = open
  if (question !== null) asked.current = question
  useBackLayers(open ? 1 : 0, () => choose("cancel"))
  const last = asked.current
  if (last === null) return null
  const { name, sameEpisode } = last
  const canControl = bar._tag === "PlayingOn" && bar.canControl
  const here = episodeSummarySeed.get(last.here.episodeId)?.title
  const button =
    "min-h-11 w-full rounded-full px-5 py-2 font-semibold break-words disabled:opacity-50"
  return (
    <AlertDialog.Root
      open={open}
      onOpenChange={(next) => {
        if (!next) choose("cancel")
      }}
    >
      <AlertDialog.Portal>
        <AlertDialog.Backdrop className="fixed inset-0 z-[70] bg-black/40 transition-opacity data-[ending-style]:opacity-0 data-[starting-style]:opacity-0" />
        <AlertDialog.Popup
          data-sheet="dialog"
          initialFocus={first}
          // Space also asks with the focus on the page itself. Base UI would go to the first link
          // in it, where the next Space does nothing.
          finalFocus={() => {
            const to = from.current
            if (to === null || to.tabIndex >= 0) return to
            to.focus({ preventScroll: true })
            return false
          }}
          onKeyDown={wrapTab}
          className="fixed top-1/2 left-1/2 z-[80] w-[min(22rem,calc(100vw-32px))] -translate-x-1/2 -translate-y-1/2 rounded-2xl bg-card p-5 shadow-xl transition-opacity data-[ending-style]:opacity-0 data-[starting-style]:opacity-0"
        >
          <AlertDialog.Title className="font-heading text-xl font-semibold break-words">
            {sameEpisode ? `Playing on ${name}` : `${name} is playing`}
          </AlertDialog.Title>
          <AlertDialog.Description className="mt-2 line-clamp-4 text-row text-muted-foreground">
            {sameEpisode
              ? there
              : here
                ? `Where should “${here}” play?`
                : "Where should this Episode play?"}
          </AlertDialog.Description>
          <div className="mt-5 grid gap-2.5">
            <button
              ref={first}
              type="button"
              onClick={() => choose(sameEpisode ? "moveHere" : "playHere")}
              className={`${button} bg-primary text-primary-foreground hover:bg-primary/90 active:bg-primary/80`}
            >
              {sameEpisode ? "Move here" : "Play here"}
            </button>
            <button
              type="button"
              disabled={!canControl}
              onClick={() => choose(sameEpisode ? "control" : "playThere")}
              className={`${button} bg-secondary text-secondary-foreground hover:bg-input active:bg-input/70`}
            >
              {sameEpisode ? "Control" : `Play on ${name}`}
            </button>
            <AlertDialog.Close
              className={`${button} text-muted-foreground hover:bg-secondary active:bg-input`}
            >
              Cancel
            </AlertDialog.Close>
          </div>
        </AlertDialog.Popup>
      </AlertDialog.Portal>
    </AlertDialog.Root>
  )
}

const words = (message: Told["message"]) => {
  switch (message._tag) {
    case "Moved":
      return `Now playing on ${message.name}`
    case "NotSaved":
      return "This Episode doesn’t play, because the Playlist couldn’t be changed. Check the connection to your server."
    case "CannotPlayHere":
      return "This Episode can’t be played here"
    case "CannotPlayThere":
      return `${message.name} can’t play this Episode`
    case "NeedsClick":
      return `Click Play on ${message.name} first`
    case "Changed":
      return `${message.name} is playing something else now`
    case "NoAnswer":
      return `${message.name} didn’t answer`
  }
}

/** Says each of these once. */
export function PlayingNotices() {
  const notice = useNotice()
  // It changes with every toast, which is no reason to say these again.
  const say = useRef(notice)
  useEffect(() => {
    say.current = notice
  })
  const told = AsyncResult.getOrElse(useAtomValue(toldAtom), () => null)
  const replaced = AsyncResult.getOrElse(useAtomValue(replacedChoicesAtom), () => null)
  useEffect(() => {
    if (told) say.current(words(told.message))
  }, [told])
  useEffect(() => {
    if (replaced) say.current(replacedMessage(replaced))
  }, [replaced])
  return null
}

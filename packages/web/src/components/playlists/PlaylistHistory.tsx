import { useAtomSet, useAtomValue } from "@effect/atom-react"
import { Playlist } from "@podlist/domain"
import { Link } from "@tanstack/react-router"
import { AsyncResult } from "effect/reactivity"
import {
  ArrowUpDown,
  Check,
  History as HistoryIcon,
  Minus,
  Play,
  Plus,
  RotateCcw
} from "lucide-react"
import { type ReactNode, useState } from "react"
import { entryEpisodesAtom } from "../../app/data.ts"
import { useAppState } from "../../app/hooks.ts"
import { beforeRewindAtom, recordAtom } from "../../app/runtime.ts"
import { formatTime } from "../../lib/time.ts"
import {
  momentOf,
  previewRewind,
  rewindChange,
  type TimelineEvent,
  timelineEvents,
  undoRewind
} from "../../lib/timeline.ts"
import { initCoreWasm } from "../../platform/CoreWasm.ts"
import { ConfirmDialog } from "../feedback/ConfirmDialog.tsx"
import { useConfirm, useNotice } from "../feedback/useConfirm.ts"
import { EmptyState } from "../lists/ListRow.tsx"

// A Playlist's History (Entries it finished) and Listening Timeline (what it was playing
// and when), under date headings, newest first. Each Timeline moment can be rewound to
// (CONTEXT.md › Rewind; docs/design/ui-layout.md › Playlist settings and Rewind).

// Share formatters across rows, but pick up changes to the local time zone on each render.
const makeClock = () => {
  const time = new Intl.DateTimeFormat("en-GB", { hour: "2-digit", minute: "2-digit" })
  return (millis: number) => {
    const date = new Date(millis)
    return Number.isNaN(date.getTime()) ? date.toString() : time.format(date)
  }
}

const makeDayOf = () => {
  const heading = new Intl.DateTimeFormat("en-GB", {
    weekday: "short",
    day: "numeric",
    month: "short"
  })
  const start = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime()
  const today = start(new Date())
  return (millis: number) => {
    const date = new Date(millis)
    if (Number.isNaN(date.getTime())) return date.toString()
    // Neighbouring local midnights can be 23 or 25 hours apart.
    const days = Math.round((today - start(date)) / 86_400_000)
    if (days === 0) return "Today"
    if (days === 1) return "Yesterday"
    return heading.format(date)
  }
}

function ByDay<T>({
  items,
  at,
  children
}: {
  readonly items: ReadonlyArray<T>
  readonly at: (item: T) => number
  readonly children: (item: T) => ReactNode
}) {
  const dayOf = makeDayOf()
  const days: Array<{ day: string; items: Array<T> }> = []
  for (const item of items) {
    const day = dayOf(at(item))
    const last = days.at(-1)
    if (last?.day === day) last.items.push(item)
    else days.push({ day, items: [item] })
  }
  return (
    // Plain rows under day headings, like the Library's groups.
    <div className="px-3 pb-8 md:px-6">
      {days.map(({ day, items }) => (
        <section key={day} aria-label={day} className="mt-4 first:mt-0">
          <h2 className="px-2 pb-1.5 text-xs font-semibold tracking-[0.08em] text-muted-foreground uppercase">
            {day}
          </h2>
          <ol>{items.map(children)}</ol>
        </section>
      ))}
    </div>
  )
}

export function PlaylistHistory({ playlist }: { readonly playlist: Playlist.Playlist }) {
  const episodes = AsyncResult.getOrElse(useAtomValue(entryEpisodesAtom), () => new Map())
  if (playlist.history.length === 0) {
    return (
      <EmptyState title="Nothing finished yet">
        Episodes this Playlist plays to the end appear here.
      </EmptyState>
    )
  }
  const clock = makeClock()
  return (
    <ByDay items={playlist.history.slice(0, Playlist.historyLimit)} at={(h) => h.finishedAt}>
      {(h) => (
        <li
          key={`${h.episodeId}-${h.finishedAt}`}
          className="flex min-h-14 items-center gap-3 border-b px-2 py-2 last:border-b-0"
        >
          <span className="w-12 shrink-0 text-small text-muted-foreground tabular-nums">
            {clock(h.finishedAt)}
          </span>
          <Link
            to="/episodes/$episodeId"
            params={{ episodeId: h.episodeId }}
            className="min-w-0 flex-1 truncate text-row font-medium hover:underline"
          >
            {episodes.get(h.episodeId)?.title ?? "Episode unavailable"}
          </Link>
        </li>
      )}
    </ByDay>
  )
}

const editIconClass = "size-4 shrink-0 text-muted-foreground"
const editIcon = {
  added: <Plus aria-hidden="true" className={editIconClass} />,
  moved: <ArrowUpDown aria-hidden="true" className={editIconClass} />,
  removed: <Minus aria-hidden="true" className={editIconClass} />,
  markedPlayed: <Check aria-hidden="true" className={editIconClass} />
} as const
const editWords = {
  added: ["You added ", ""],
  moved: ["You moved ", ""],
  removed: ["You removed ", ""],
  markedPlayed: ["You marked ", " Played"]
} as const

export function PlaylistTimeline({ playlist }: { readonly playlist: Playlist.Playlist }) {
  const state = useAppState()
  const episodes = AsyncResult.getOrElse(useAtomValue(entryEpisodesAtom), () => new Map())
  const record = useAtomSet(recordAtom, { mode: "promise" })
  const stopElsewhere = useAtomSet(beforeRewindAtom, { mode: "promise" })
  const confirm = useConfirm()
  const notice = useNotice()
  const [asking, setAsking] = useState<TimelineEvent | null>(null)
  const events = timelineEvents(playlist)
  const title = (id: string) => episodes.get(id)?.title ?? "Episode unavailable"
  if (state === null) return null
  if (events.length === 0) {
    return (
      <EmptyState title="Nothing played yet">
        What this Playlist plays is kept here for 30 days, so you can go back to any moment.
      </EmptyState>
    )
  }
  const clock = makeClock()
  const preview = asking ? previewRewind(state, playlist.id, momentOf(asking), Date.now()) : null
  const rewind = async (event: TimelineEvent) => {
    const to = momentOf(event)
    // Another Device may have started playing since Undo. Wait for its last report on Redo too.
    const apply = async () => {
      const before = await stopElsewhere(playlist.id)
      if (before === null) return null
      const done = previewRewind(before, playlist.id, to, Date.now())
      if (done === null) return null
      // A Rewind must have a complete inverse before changing the queue.
      await initCoreWasm().catch(() => undefined)
      const undo = undoRewind(before, done.after, playlist.id, Date.now())
      if (undo.length === 0) {
        notice("Couldn’t prepare Undo. The Playlist hasn’t changed. Try again.")
        return null
      }
      await record(rewindChange(playlist.id, to))
      return { message: `Rewound ${playlist.name} to ${clock(to)}`, undo }
    }
    const step = await apply()
    if (step !== null) confirm(step, apply)
  }
  return (
    <>
      <p className="max-w-[70ch] px-5 pb-6 text-small text-muted-foreground md:px-8">
        What {playlist.name} played, and your own changes to it, kept for 30 days. Rewind takes
        playback back to a moment; Entries you added or moved since, and Episodes you marked Played
        yourself, stay as they are.
      </p>
      <ByDay items={events} at={momentOf}>
        {(event) => {
          const moment = momentOf(event)
          const time = clock(moment)
          return (
            <li
              key={`${event._tag}-${event._tag === "Edited" ? event.kind : ""}-${event.episodeId}-${moment}`}
              className="group flex min-h-14 flex-wrap items-center gap-x-3 gap-y-1 border-b px-2 py-2 last:border-b-0"
            >
              <span className="w-12 shrink-0 text-small text-muted-foreground tabular-nums">
                {time}
              </span>
              {event._tag === "Finished" ? (
                <HistoryIcon aria-hidden="true" className="size-4 shrink-0 text-positive" />
              ) : event._tag === "Edited" ? (
                editIcon[event.kind]
              ) : (
                <Play aria-hidden="true" className="size-4 shrink-0 text-muted-foreground" />
              )}
              <span className="min-w-0 grow basis-[12rem]">
                <span className="block text-row">
                  {event._tag === "Edited" ? (
                    // Your own edits: kept by a Rewind, and said as yours.
                    <>
                      {editWords[event.kind][0]}
                      <span className="font-medium">{title(event.episodeId)}</span>
                      {editWords[event.kind][1]}
                    </>
                  ) : (
                    <>
                      {event._tag === "Finished" ? "Finished " : "Listened to "}
                      <span className="font-medium">{title(event.episodeId)}</span>
                    </>
                  )}
                </span>
                {event._tag === "Listened" && (
                  <span className="block text-small text-muted-foreground tabular-nums">
                    {/* A place in the Episode, said as one, so it doesn't read as a second clock
                        beside the time of day; a listen that didn't move gives one place. */}
                    {Math.round(event.to) === Math.round(event.from)
                      ? `At ${formatTime(event.from)} in the Episode`
                      : `${formatTime(event.from)} to ${formatTime(event.to)} in the Episode`}
                    {event.end > event.start ? ` · until ${clock(event.end)}` : ""}
                  </span>
                )}
              </span>
              <button
                type="button"
                onClick={() => setAsking(event)}
                // The visible words first (label in name), then which moment.
                aria-label={`Rewind to here: ${time}, ${title(event.episodeId)}`}
                // Keep its space and Tab stop; touch has no hover to reveal it.
                className="ml-auto inline-flex h-9 shrink-0 items-center gap-1.5 rounded-full px-3 text-small font-medium text-muted-foreground hover:bg-secondary hover:text-foreground active:bg-input group-hover:opacity-100 group-focus-within:opacity-100 [@media(hover:hover)]:opacity-0"
              >
                <RotateCcw aria-hidden="true" className="size-4" />
                Rewind to here
              </button>
            </li>
          )
        }}
      </ByDay>
      <ConfirmDialog
        open={asking !== null}
        onOpenChange={(open) => !open && setAsking(null)}
        title={asking ? `Rewind ${playlist.name} to ${clock(momentOf(asking))}?` : "Rewind"}
        confirm="Rewind"
        onConfirm={() => {
          if (asking) void rewind(asking)
          setAsking(null)
        }}
      >
        {preview === null ? (
          "Nothing would change."
        ) : (
          <span className="block space-y-2">
            <span className="block">
              Back to <b className="text-foreground">{title(preview.cursor ?? "")}</b> at{" "}
              {formatTime(preview.position)}.
            </span>
            {preview.unplayed.length > 0 && (
              <span className="block">
                Unplayed again: {preview.unplayed.map(title).join(", ")}.
              </span>
            )}
            {preview.restored.length > 0 && (
              <span className="block">
                Back in the Playlist where they were: {preview.restored.map(title).join(", ")}.
              </span>
            )}
            <span className="block">
              Kept: Entries you added or moved since, and Episodes you marked Played yourself. You
              can undo the Rewind afterwards.
            </span>
          </span>
        )}
      </ConfirmDialog>
    </>
  )
}

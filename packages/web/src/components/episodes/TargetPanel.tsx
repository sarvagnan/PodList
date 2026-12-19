import { useAtomSet, useAtomValue } from "@effect/atom-react"
import { Operation, type Playlist } from "@podlist/domain"
import { Link } from "@tanstack/react-router"
import { Schema } from "effect"
import { AsyncResult } from "effect/reactivity"
import { GripVertical, Pause, Play, X } from "lucide-react"
import { type ReactNode, useMemo } from "react"
import { entryEpisodesAtom } from "../../app/data.ts"
import { moveUpcomingEntryAtom } from "../../app/episodeActions.ts"
import { useAppState, useCanEdit, useNextLastTarget, useNowPlayingValue } from "../../app/hooks.ts"
import { playbackAtom, recordAtom } from "../../app/runtime.ts"
import { focusAfterRemoval } from "../../lib/focusAfterRemoval.ts"
import { formatLength, formatTime } from "../../lib/time.ts"
import { Tip } from "../feedback/Tip.tsx"
import { useConfirm } from "../feedback/useConfirm.ts"
import { EmptyState } from "../lists/ListRow.tsx"
import { SortableList, SortableRow } from "../lists/SortableRow.tsx"
import { Artwork } from "../shell/Artwork.tsx"
import { useEpisodeActions } from "./useEpisodeActions.ts"

const decodeChange = Schema.decodeUnknownSync(Operation.Change)

/**
 * Desktop, beside a View with no Episode open (docs/design/ui-layout.md): the upcoming
 * Entries of the Playlist that Next and Last add to, so each add shows where it went and
 * Entries can be played, reordered, or removed directly.
 */
export function TargetPanel({ onOpen }: { readonly onOpen: (episodeId: string) => void }) {
  const state = useAppState()
  const target = useNextLastTarget()
  const canEdit = useCanEdit()
  const control = useAtomSet(playbackAtom)
  const record = useAtomSet(recordAtom)
  const moveUpcoming = useAtomSet(moveUpcomingEntryAtom, { mode: "promise" })
  const confirm = useConfirm()
  const act = useEpisodeActions()
  const episodes = AsyncResult.getOrElse(useAtomValue(entryEpisodesAtom), () => new Map())
  const targetId = target?.id
  const playingEntryId = useNowPlayingValue((now) =>
    now !== null && now.playing && now.playlistId === targetId ? now.episodeId : null
  )
  const { nowEntry, after, afterIds } = useMemo(() => {
    const entries = target?.entries ?? []
    const cursorIndex =
      target?.cursor == null ? -1 : entries.findIndex((e) => e.episodeId === target.cursor)
    const current = cursorIndex >= 0 ? entries[cursorIndex] : undefined
    const upcoming = cursorIndex >= 0 ? entries.slice(cursorIndex + 1) : entries
    return {
      nowEntry: current,
      after: upcoming,
      afterIds: upcoming.map((e) => e.episodeId)
    }
  }, [target?.entries, target?.cursor])

  if (state === null || target === undefined) return null

  const active = target.id === state.activePlaylistId
  const titleOf = (id: string) => episodes.get(id)?.title ?? "Entry"

  const moveEntry = (episodeId: string, to: string | null) => {
    if (!canEdit) return
    const entries = target.entries
    const index = entries.findIndex((e) => e.episodeId === episodeId)
    if (index < 0) return
    const before = index > 0 ? (entries[index - 1]?.episodeId ?? null) : null
    const move = (afterId: string | null) =>
      decodeChange({
        _tag: "MoveEntry",
        playlistId: target.id,
        episodeId,
        after: afterId
      })
    const step = { message: `Moved “${titleOf(episodeId)}”`, undo: [move(before)] }
    const anchor = to ?? nowEntry?.episodeId ?? null
    record(move(anchor))
    confirm(
      step,
      async () => {
        record(move(anchor))
        return step
      },
      undefined,
      { toast: false }
    )
  }

  const renderRow = (entry: Playlist.Entry, isCurrent: boolean, handle?: ReactNode) => {
    const episode = episodes.get(entry.episodeId)
    const title = episode?.title ?? "Episode unavailable"
    const labelTitle = episode?.title ?? "Entry"
    const livePlaying = playingEntryId === entry.episodeId
    const time =
      entry.position > 0 && episode?.duration
        ? `${formatTime(episode.duration - entry.position)} left`
        : episode?.duration
          ? formatLength(episode.duration)
          : ""
    return (
      <>
        {handle}
        <Link
          to="/episodes/$episodeId"
          params={{ episodeId: entry.episodeId }}
          data-episode-title={entry.episodeId}
          aria-current={isCurrent ? "true" : undefined}
          onClick={(event) => {
            // A plain click opens it beside the View; modified clicks stay links.
            if (
              event.button === 0 &&
              !event.metaKey &&
              !event.ctrlKey &&
              !event.shiftKey &&
              !event.altKey
            ) {
              event.preventDefault()
              onOpen(entry.episodeId)
            }
          }}
          className="flex min-h-12 min-w-0 flex-1 items-center gap-2.5 rounded-lg px-1 py-1 text-left hover:underline"
        >
          <Artwork url={episode?.artworkUrl ?? null} name={episode?.podcast ?? "?"} size={36} />
          <span className="min-w-0 flex-1">
            {isCurrent && (
              <span className="block text-xs font-semibold tracking-wider text-primary">
                {active ? "NOW" : "RESUME"}
              </span>
            )}
            <span className="line-clamp-2 text-row font-medium">{title}</span>
            {time && (
              <span className="block text-small whitespace-nowrap text-muted-foreground tabular-nums">
                {time}
              </span>
            )}
          </span>
        </Link>
        <span className="flex shrink-0 items-center gap-0.5">
          <Tip label={livePlaying ? "Pause" : "Play from here"}>
            <button
              type="button"
              aria-label={livePlaying ? `Pause ${labelTitle}` : `Play ${labelTitle} from here`}
              onClick={() =>
                control(
                  livePlaying
                    ? { _tag: "toggle" }
                    : { _tag: "playEntry", playlistId: target.id, episodeId: entry.episodeId }
                )
              }
              className="grid size-9 shrink-0 place-items-center rounded-full text-muted-foreground hover:bg-input hover:text-foreground active:bg-input/70"
            >
              {livePlaying ? (
                <Pause aria-hidden="true" className="size-4 fill-current" />
              ) : (
                <Play aria-hidden="true" className="size-4 translate-x-px fill-current" />
              )}
            </button>
          </Tip>
          {!isCurrent && (
            <Tip label={`Remove from ${target.name}`}>
              <button
                type="button"
                disabled={!canEdit}
                data-target-remove=""
                aria-label={`Remove ${labelTitle} from ${target.name}`}
                onClick={async (event) => {
                  if (!canEdit) return
                  const button = event.currentTarget
                  if (after.length > 1) focusAfterRemoval(button, "[data-target-remove]")
                  await act({ _tag: "Remove", episodeId: entry.episodeId, playlistId: target.id })
                  if (after.length === 1) focusAfterRemoval(button)
                }}
                className="grid size-9 shrink-0 place-items-center rounded-full text-muted-foreground hover:bg-input hover:text-foreground active:bg-input/70 disabled:opacity-40 disabled:hover:bg-transparent disabled:hover:text-muted-foreground"
              >
                <X aria-hidden="true" className="size-4" />
              </button>
            </Tip>
          )}
        </span>
      </>
    )
  }

  return (
    <section aria-labelledby="target-heading" className="px-4 pt-4">
      <p className="px-1 text-xs font-semibold tracking-[0.08em] text-muted-foreground uppercase">
        {/* What it shows: the header's picker already says Next and Last go here. */}
        Up next in
      </p>
      <h2 id="target-heading" className="mt-1 px-1 font-heading text-xl font-semibold">
        <Link
          to="/playlists/$playlistId"
          params={{ playlistId: target.id }}
          className="hover:underline"
        >
          {target.name}
        </Link>
      </h2>
      {nowEntry === undefined && after.length === 0 ? (
        // The same dashed card as every other empty state.
        <div className="mt-3 px-1">
          <EmptyState title="Nothing up next" inPanel>
            Use Next or Last on an Episode to add it here.
          </EmptyState>
        </div>
      ) : (
        <ol aria-label={`Up next in ${target.name}`} className="mt-3 space-y-0.5">
          {nowEntry && (
            <li
              data-entry-id={nowEntry.episodeId}
              className="flex items-center gap-1 rounded-xl bg-accent px-1.5 py-1.5"
            >
              {renderRow(nowEntry, true)}
            </li>
          )}
          {after.length > 0 && (
            <SortableList ids={afterIds} label={titleOf} onMove={moveEntry}>
              {after.map((entry) => (
                <SortableRow key={entry.episodeId} id={entry.episodeId} disabled={!canEdit}>
                  {(sortable) => (
                    <li
                      ref={sortable.ref}
                      style={sortable.style}
                      data-entry-id={entry.episodeId}
                      className={`flex items-center gap-0.5 rounded-xl px-1 py-1.5 hover:bg-secondary ${sortable.dragging ? "bg-card shadow-lg" : ""}`}
                    >
                      {renderRow(
                        entry,
                        false,
                        <Tip label="Drag to reorder">
                          <button
                            type="button"
                            {...sortable.handle}
                            disabled={!canEdit}
                            aria-label={`Move ${titleOf(entry.episodeId)}`}
                            // oxlint-disable-next-line jsx-a11y/role-supports-aria-props -- aria-description is a global ARIA attribute and describes the keyboard action.
                            aria-description="Up and down arrows move it one place"
                            onKeyDown={(event) => {
                              if (!canEdit) return
                              if (event.key !== "ArrowUp" && event.key !== "ArrowDown") return
                              event.preventDefault()
                              void moveUpcoming({
                                playlistId: target.id,
                                episodeId: entry.episodeId,
                                currentEpisodeId: nowEntry?.episodeId ?? null,
                                direction: event.key === "ArrowUp" ? -1 : 1
                              })
                                .then((move) => {
                                  if (move === null) return
                                  const step = {
                                    message: `Moved “${titleOf(entry.episodeId)}”`,
                                    undo: move.undo
                                  }
                                  confirm(
                                    step,
                                    async () => {
                                      record(move.redo)
                                      return step
                                    },
                                    undefined,
                                    { toast: false }
                                  )
                                })
                                .catch(() => {
                                  const step = {
                                    message:
                                      "This move couldn’t be made. Try again when your server is reachable.",
                                    undo: []
                                  }
                                  confirm(step, async () => step)
                                })
                            }}
                            className="grid size-8 shrink-0 cursor-grab touch-none place-items-center rounded-full text-muted-foreground hover:bg-input hover:text-foreground active:cursor-grabbing disabled:cursor-default disabled:opacity-40 disabled:hover:bg-transparent disabled:hover:text-muted-foreground"
                          >
                            <GripVertical aria-hidden="true" className="size-4" />
                          </button>
                        </Tip>
                      )}
                    </li>
                  )}
                </SortableRow>
              ))}
            </SortableList>
          )}
        </ol>
      )}
    </section>
  )
}

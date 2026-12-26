import { Drawer } from "@base-ui/react/drawer"
import { useAtom, useAtomSet, useAtomValue } from "@effect/atom-react"
import { Operation, type Playlist } from "@podlist/domain"
import { useNavigate } from "@tanstack/react-router"
import { Schema } from "effect"
import { AsyncResult } from "effect/reactivity"
import {
  BookOpen,
  ChevronDown,
  ChevronLeft,
  GripVertical,
  ListMusic,
  ListOrdered,
  Pause,
  Play,
  SkipBack,
  SkipForward,
  X
} from "lucide-react"
import {
  memo,
  type ReactNode,
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState
} from "react"
import { entryEpisodesAtom } from "../../app/data.ts"
import { type DrawerPage, drawerAtom } from "../../app/drawer.ts"
import { moveUpcomingEntryAtom } from "../../app/episodeActions.ts"
import {
  useAppState,
  useAppStateValue,
  useCanEdit,
  useShown,
  useShownValue
} from "../../app/hooks.ts"
import { isControlled } from "../../app/playing.ts"
import { playbackAtom, recordAtom } from "../../app/runtime.ts"
import { useBackLayers } from "../../lib/backLayers.ts"
import {
  chapterAt,
  nextChapterStart,
  playingArtwork,
  previousChapterStart
} from "../../lib/chapters.ts"
import { focusAfterRemoval } from "../../lib/focusAfterRemoval.ts"
import { wrapTab } from "../../lib/focusTrap.ts"
import { useRowGrid } from "../../lib/rowGrid.ts"
import { formatLength, formatTime } from "../../lib/time.ts"
import { useMinWidth } from "../../lib/useWide.ts"
import type { NowPlaying } from "../../playback/Playback.ts"
import { backSeconds, forwardSeconds } from "../../playback/Playback.ts"
import { EpisodeDetail } from "../episodes/EpisodeDetail.tsx"
import { podcastLocation } from "../episodes/PodcastLink.tsx"
import { useEpisodeActions } from "../episodes/useEpisodeActions.ts"
import { Tip } from "../feedback/Tip.tsx"
import { useConfirm } from "../feedback/useConfirm.ts"
import { useCopyEpisodeLink } from "../feedback/useCopyLink.ts"
import { MoreMenu } from "../lists/MoreMenu.tsx"
import { SortableRow } from "../lists/SortableRow.tsx"
import { type EntryScroller, VirtualSortableList } from "../lists/VirtualSortableList.tsx"
import { Artwork } from "../shell/Artwork.tsx"
import { ElsewhereLine, useRecentlyPlayed } from "./Elsewhere.tsx"
import { PlayerMenus } from "./PlayerMenus.tsx"
import { Scrubber } from "./Scrubber.tsx"
import { SkipIcon } from "./SkipIcon.tsx"
import { usePlaybackProblem } from "./usePlaybackProblem.ts"

// The Now Playing drawer (docs/design/ui-layout.md): it slides up over the current
// screen, and everything opened from it (Up next, Episode, Chapters, Switch Playlist)
// opens inside it as a stacked page with Back, until the drawer is dismissed.

const pageTitles: Record<DrawerPage, string> = {
  queue: "Up next",
  episode: "Episode",
  chapters: "Chapters",
  playlists: "Switch Playlist"
}

const iconButton =
  "grid size-11 shrink-0 place-items-center rounded-full text-player-foreground hover:bg-player-track active:bg-player-track/70 disabled:opacity-40 disabled:hover:bg-transparent"

function useDrawer() {
  const [drawer, setDrawer] = useAtom(drawerAtom)
  return {
    drawer,
    push: (page: DrawerPage) => setDrawer({ open: true, stack: [...drawer.stack, page] }),
    back: () => setDrawer({ ...drawer, stack: drawer.stack.slice(0, -1) }),
    /** After starting playback from a page: back to the drawer's main page. */
    home: () => {
      setDrawer({ open: true, stack: [] })
      // Back at the main page's top, so what now plays is in view (not scrolled away).
      document.querySelector('[data-sheet="drawer"] .overflow-y-auto')?.scrollTo({ top: 0 })
    },
    close: () => setDrawer({ ...drawer, open: false })
  }
}

function PillButton({
  icon,
  children,
  onClick,
  opens
}: {
  readonly icon: ReactNode
  readonly children: ReactNode
  readonly onClick: () => void
  /** The drawer page it opens, so focus can come back to it. */
  readonly opens?: string
}) {
  return (
    <button
      type="button"
      data-opens-page={opens}
      onClick={onClick}
      // Three fit one row on a phone (Chapters · Episode · Up next).
      className="inline-flex h-11 items-center gap-1.5 rounded-full bg-player-track px-3 text-row font-medium whitespace-nowrap hover:bg-player-track/80 active:bg-player-track/60"
    >
      {icon}
      {children}
    </button>
  )
}

const emptyChapters: NowPlaying["chapters"] = []

const MainPage = memo(function MainPage() {
  const current = useShown()
  const recently = useRecentlyPlayed()
  const problem = usePlaybackProblem(current)
  const control = useAtomSet(playbackAtom)
  const { push } = useDrawer()
  const currentPlaylistId = current?.playlistId
  const currentEpisodeId = current?.episodeId
  const playlistName = useAppStateValue((state) =>
    currentPlaylistId === undefined
      ? ""
      : (state?.playlists.find((p) => p.id === currentPlaylistId)?.name ?? "")
  )
  const playlistEntries = useAppStateValue((state) =>
    currentPlaylistId === undefined
      ? undefined
      : state?.playlists.find((item) => item.id === currentPlaylistId)?.entries
  )
  const queued = useMemo(() => {
    if (playlistEntries === undefined || currentEpisodeId === undefined) return 0
    return (
      playlistEntries.length -
      1 -
      playlistEntries.findIndex((e) => e.episodeId === currentEpisodeId)
    )
  }, [playlistEntries, currentEpisodeId])
  if (current === null) return null
  const worked = current.other === null || isControlled(current)
  const chapter = current.chapters[chapterAt(current.chapters, current.position)]
  const seek = (seconds: number | null) => seconds !== null && control({ _tag: "seek", seconds })
  return (
    // A short window (a zoomed laptop) keeps Play in view: smaller artwork, tighter gaps.
    <div className="mx-auto flex w-full max-w-md flex-col items-center gap-5 px-6 pb-8 short:gap-2 short:pb-3">
      <Artwork
        url={playingArtwork(current.chapters, current.position, current.artworkUrl)}
        name={current.podcast}
        size={320}
        className="aspect-square h-auto w-full max-w-[min(20rem,38dvh)] rounded-2xl shadow-lg short:max-w-[min(20rem,18dvh)]"
      />
      {current.chapters.length > 0 && (
        <div className="flex w-full items-center gap-2">
          <Tip label={"Previous Chapter"}>
            <button
              type="button"
              aria-label="Previous Chapter"
              disabled={!worked}
              onClick={() => seek(previousChapterStart(current.chapters, current.position))}
              className={iconButton}
            >
              <SkipBack aria-hidden="true" className="size-5 fill-current" />
            </button>
          </Tip>
          <p className="min-w-0 flex-1 truncate text-center text-small text-player-muted">
            {chapter?.title ?? "Before the first Chapter"}
          </p>
          <Tip label={"Next Chapter"}>
            <button
              type="button"
              aria-label="Next Chapter"
              disabled={!worked || nextChapterStart(current.chapters, current.position) === null}
              onClick={() => seek(nextChapterStart(current.chapters, current.position))}
              className={iconButton}
            >
              <SkipForward aria-hidden="true" className="size-5 fill-current" />
            </button>
          </Tip>
        </div>
      )}
      <div className="w-full text-center">
        {/* The main page also receives focus when its last upcoming Entry leaves (WKEY-03). */}
        <Drawer.Title tabIndex={-1} className="line-clamp-2 font-heading text-xl font-semibold">
          {current.title || "Episode unavailable"}
        </Drawer.Title>
        <Drawer.Description className="mt-1 truncate text-small text-player-muted">
          {current.podcast} · {playlistName}
        </Drawer.Description>
      </div>
      <div className="w-full">
        <Scrubber
          position={current.position}
          duration={current.duration}
          chapters={current.chapters}
          readOnly={!worked}
          onSeek={(seconds) => control({ _tag: "seek", seconds })}
        />
      </div>
      <ElsewhereLine className="w-full rounded-2xl border border-player-track py-2 pr-2 pl-3.5" />
      {(current.note ?? recently) && (
        // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- Keep the live region styled as a paragraph.
        <p role="status" className="mt-3 text-center text-small text-player-muted">
          {current.note ?? recently}
        </p>
      )}
      {problem && (
        <p role="alert" className="text-center text-small text-player-danger">
          {problem.long}{" "}
          {problem.retry && (
            <button
              type="button"
              onClick={problem.retry}
              className="ml-1 rounded-full bg-player-track px-3 py-1 font-semibold text-player-foreground hover:bg-player-track/80 active:bg-player-track/60"
            >
              Try again
            </button>
          )}
        </p>
      )}
      {worked && (
        <div className="flex items-center gap-6">
          <Tip label={`Back ${backSeconds} seconds`}>
            <button
              type="button"
              aria-label={`Back ${backSeconds} seconds`}
              onClick={() => control({ _tag: "skip", seconds: -backSeconds })}
              className={`${iconButton} size-14`}
            >
              <SkipIcon seconds={backSeconds} direction="back" large />
            </button>
          </Tip>
          <Tip label={current.playing ? "Pause" : "Play"}>
            <button
              type="button"
              data-play=""
              aria-label={current.playing ? "Pause" : "Play"}
              onClick={() => control({ _tag: "toggle" })}
              className="grid size-18 place-items-center rounded-full border border-transparent bg-player-foreground text-player hover:bg-player-foreground/90 active:bg-player-foreground/75"
            >
              {current.playing ? (
                <Pause aria-hidden="true" className="size-8 fill-current" />
              ) : (
                <Play aria-hidden="true" className="size-8 translate-x-0.5 fill-current" />
              )}
            </button>
          </Tip>
          <Tip label={`Forward ${forwardSeconds} seconds`}>
            <button
              type="button"
              aria-label={`Forward ${forwardSeconds} seconds`}
              onClick={() => control({ _tag: "skip", seconds: forwardSeconds })}
              className={`${iconButton} size-14`}
            >
              <SkipIcon seconds={forwardSeconds} direction="forward" large />
            </button>
          </Tip>
        </div>
      )}
      {worked && <PlayerMenus current={current} />}
      <div className="flex flex-wrap justify-center gap-2">
        {current.chapters.length > 0 && (
          <span className="md:hidden">
            <PillButton
              icon={<ListOrdered aria-hidden="true" className="size-4" />}
              opens="chapters"
              onClick={() => push("chapters")}
            >
              Chapters
            </PillButton>
          </span>
        )}
        <PillButton
          icon={<BookOpen aria-hidden="true" className="size-4" />}
          opens="episode"
          onClick={() => push("episode")}
        >
          Episode
        </PillButton>
        <span className="md:hidden">
          <PillButton
            icon={<ListMusic aria-hidden="true" className="size-4" />}
            opens="queue"
            onClick={() => push("queue")}
          >
            {queued > 0 ? `Up next · ${queued}` : "Up next"}
          </PillButton>
        </span>
      </div>
    </div>
  )
})

const ChaptersList = memo(function ChaptersList({
  chapters,
  playing
}: {
  readonly chapters: NowPlaying["chapters"]
  readonly playing: number
}) {
  const control = useAtomSet(playbackAtom)
  const { home } = useDrawer()
  const worked = useShownValue((now) => now === null || now.other === null || isControlled(now))
  return (
    <ol aria-label="Chapters" className="px-3">
      {chapters.map((c, i) => (
        <li key={c.start}>
          <button
            type="button"
            disabled={!worked}
            aria-current={i === playing ? "true" : undefined}
            onClick={() => {
              control({ _tag: "seek", seconds: c.start })
              home()
            }}
            className={`flex min-h-12 w-full items-center gap-3 rounded-xl px-3 text-left hover:bg-player-track ${i === playing ? "bg-player-track" : ""}`}
          >
            <span className="min-w-14 shrink-0 text-small whitespace-nowrap text-player-muted tabular-nums">
              {formatTime(c.start)}
            </span>
            <span className={`flex-1 text-row ${i === playing ? "font-semibold" : ""}`}>
              {c.title}
            </span>
          </button>
        </li>
      ))}
    </ol>
  )
})

const decodeChange = Schema.decodeUnknownSync(Operation.Change)

const UpNext = memo(function UpNext({
  playlistId,
  episodeId
}: {
  readonly playlistId: string
  readonly episodeId: string
}) {
  const canEdit = useCanEdit()
  const wide = useMinWidth("64rem")
  const moveUpcoming = useAtomSet(moveUpcomingEntryAtom, { mode: "promise" })
  const state = useAppState()
  const control = useAtomSet(playbackAtom)
  const record = useAtomSet(recordAtom)
  const confirm = useConfirm()
  const episodes = AsyncResult.getOrElse(useAtomValue(entryEpisodesAtom), () => new Map())
  const { home, push } = useDrawer()
  const act = useEpisodeActions()
  const playlist = useMemo(
    () => state?.playlists.find((p) => p.id === playlistId),
    [state?.playlists, playlistId]
  )
  // What plays now and after it: Entries before it aren't "up next".
  const { nowEntry, after, afterIds, afterIndexById } = useMemo(() => {
    const entries = playlist?.entries ?? []
    const at = entries.findIndex((e) => e.episodeId === episodeId)
    const nowItem = at >= 0 ? entries[at] : undefined
    const upcoming = entries.slice(at + 1)
    const ids = upcoming.map((e) => e.episodeId)
    const indexById = new Map<string, number>()
    for (let i = 0; i < ids.length; i++) indexById.set(ids[i]!, i)
    return { nowEntry: nowItem, after: upcoming, afterIds: ids, afterIndexById: indexById }
  }, [playlist?.entries, episodeId])
  const afterRef = useRef(after)
  const afterIndexByIdRef = useRef(afterIndexById)
  const episodesRef = useRef(episodes)
  const moveEntryRef = useRef<(episodeId: string, to: string | null) => void>(() => {})
  const titleOf = useCallback((id: string) => episodesRef.current.get(id)?.title ?? "Entry", [])
  const onVirtualMove = useCallback(
    (id: string, to: string | null) => moveEntryRef.current(id, to),
    []
  )
  const listRef = useRef<HTMLDivElement>(null)
  const scroller = useRef<EntryScroller>(null)
  const copyLink = useCopyEpisodeLink()
  const grid = useRowGrid(listRef, {
    count: after.length,
    scrollToIndex: (index) => scroller.current?.scrollToIndex(index),
    titleAt: (index) => episodes.get(after[index]?.episodeId ?? "")?.title ?? "",
    onCopy: (index) => {
      const entry = after[index]
      if (entry) void copyLink(entry.episodeId)
    },
    onRemove: (index) => {
      if (!canEdit) return
      const entry = after[index]
      if (entry && playlist)
        void act({ _tag: "Remove", episodeId: entry.episodeId, playlistId: playlist.id })
    }
  })
  const title = (id: string) => episodes.get(id)?.title ?? "Entry"
  // The Queue reorders (docs/design/ui-layout.md): a move is one step, with Undo; what
  // plays now stays first.
  const moveEntry = (id: string, to: string | null) => {
    if (!canEdit || !playlist) return
    const entries = playlist.entries
    const index = entries.findIndex((e) => e.episodeId === id)
    const before = index > 0 ? (entries[index - 1]?.episodeId ?? null) : null
    const move = (target: string | null) =>
      decodeChange({ _tag: "MoveEntry", playlistId: playlist.id, episodeId: id, after: target })
    const step = { message: `Moved “${title(id)}”`, undo: [move(before)] }
    const target = to ?? nowEntry?.episodeId ?? null
    record(move(target))
    confirm(
      step,
      async () => {
        record(move(target))
        return step
      },
      undefined,
      { toast: false }
    )
  }
  useLayoutEffect(() => {
    afterRef.current = after
    afterIndexByIdRef.current = afterIndexById
    episodesRef.current = episodes
    moveEntryRef.current = moveEntry
  })
  if (!playlist) return null
  const row = (entry: Playlist.Entry, isCurrent: boolean, handle?: ReactNode) => {
    const episode = episodes.get(entry.episodeId)
    return (
      <>
        {handle}
        <button
          type="button"
          data-cell={isCurrent ? undefined : "title"}
          tabIndex={isCurrent ? undefined : -1}
          data-episode-title={entry.episodeId}
          aria-current={isCurrent ? "true" : undefined}
          aria-label={
            isCurrent
              ? `${episode?.title ?? "Entry"}, playing now`
              : `Play ${episode?.title ?? "Entry"} from here`
          }
          onClick={() => {
            if (!isCurrent) {
              control({ _tag: "playEntry", playlistId: playlist.id, episodeId: entry.episodeId })
            }
            home()
          }}
          className={`flex min-h-14 min-w-0 flex-1 items-center gap-3 rounded-xl px-3 py-2 text-left hover:bg-player-track ${isCurrent ? "bg-player-track" : ""}`}
        >
          <Artwork url={episode?.artworkUrl ?? null} name={episode?.podcast ?? "?"} size={40} />
          <span className="min-w-0 flex-1">
            <span className={`line-clamp-2 text-row ${isCurrent ? "font-semibold" : ""}`}>
              {episode?.title ?? "Episode unavailable"}
            </span>
            <span className="text-small text-player-muted">
              {isCurrent
                ? "Now"
                : entry.position > 0 && episode?.duration
                  ? `${formatTime(episode.duration - entry.position)} left`
                  : episode?.duration
                    ? formatLength(episode.duration)
                    : ""}
            </span>
          </span>
        </button>
        {/* Below desktop: moves (no drag needed, AX-04) and Remove, behind ⋯. */}
        {!isCurrent &&
          (wide ? (
            <Tip label={`Remove from ${playlist.name}`}>
              <button
                type="button"
                disabled={!canEdit}
                aria-label={`Remove ${episode?.title ?? "Entry"} from ${playlist.name}`}
                data-upnext-remove=""
                data-cell=""
                tabIndex={-1}
                onClick={async (event) => {
                  if (!canEdit) return
                  const control = event.currentTarget
                  // Capture a peer before it moves; wait for the last Entry to leave (WKEY-03).
                  if (after.length > 1) focusAfterRemoval(control, "[data-upnext-remove]")
                  await act({ _tag: "Remove", episodeId: entry.episodeId, playlistId: playlist.id })
                  if (after.length === 1) focusAfterRemoval(control)
                }}
                className="grid size-11 shrink-0 place-items-center rounded-full text-player-muted hover:bg-player-track hover:text-player-foreground disabled:opacity-40 disabled:hover:bg-transparent disabled:hover:text-player-muted"
              >
                <X aria-hidden="true" className="size-5" />
              </button>
            </Tip>
          ) : (
            <MoreMenu
              canEdit={canEdit}
              label={episode?.title ?? "Entry"}
              className="text-player-muted hover:bg-player-track hover:text-player-foreground"
              commands={() => {
                const latestAfter = afterRef.current
                const index = afterIndexByIdRef.current.get(entry.episodeId) ?? -1
                const last = latestAfter.at(-1)?.episodeId ?? null
                return [
                  ...(index > 0
                    ? [
                        {
                          label: "Move to top",
                          run: () => moveEntryRef.current(entry.episodeId, null)
                        },
                        {
                          label: "Move up",
                          run: () =>
                            moveEntryRef.current(
                              entry.episodeId,
                              latestAfter[index - 2]?.episodeId ?? null
                            )
                        }
                      ]
                    : []),
                  ...(index >= 0 && index < latestAfter.length - 1
                    ? [
                        {
                          label: "Move down",
                          run: () =>
                            moveEntryRef.current(
                              entry.episodeId,
                              latestAfter[index + 1]?.episodeId ?? null
                            )
                        },
                        {
                          label: "Move to bottom",
                          run: () => moveEntryRef.current(entry.episodeId, last)
                        }
                      ]
                    : []),
                  ...(latestAfter.length > 1 ? [{ separator: true as const }] : []),
                  {
                    label: `Remove from ${playlist.name}`,
                    run: async () => {
                      // Wait for the row as well as its closing menu to leave (WKEY-03).
                      const control = document.activeElement
                      const wasLast = afterRef.current.length === 1
                      await act({
                        _tag: "Remove",
                        episodeId: entry.episodeId,
                        playlistId: playlist.id
                      })
                      if (wasLast && control instanceof HTMLElement) focusAfterRemoval(control)
                    }
                  }
                ]
              }}
            />
          ))}
      </>
    )
  }
  return (
    <div ref={listRef} {...grid} className="px-3">
      <div className="flex items-center justify-between px-3 pb-2">
        <p className="text-small text-player-muted">From {playlist.name}</p>
        <button
          type="button"
          data-opens-page="playlists"
          onClick={() => push("playlists")}
          className="h-10 rounded-full bg-player-track px-4 text-row font-medium text-player-foreground hover:bg-player-track/80 active:bg-player-track/60"
        >
          Switch Playlist
        </button>
      </div>
      <ol aria-label={`Up next in ${playlist.name}`}>
        {nowEntry && <li className="flex items-center gap-1">{row(nowEntry, true)}</li>}
        {/* Dragged by pointer or touch; from the keyboard its handle takes the arrows. */}
        <VirtualSortableList
          key={playlist.id}
          scroller={scroller}
          memoryKey={playlist.id}
          rowVersion={(id, index) => [
            episodes.get(id),
            canEdit,
            wide,
            after[index]?.position,
            playlistId,
            episodeId,
            index > 0,
            index >= 0 && index < after.length - 1
          ]}
          drawer
          ids={afterIds}
          label={titleOf}
          onMove={onVirtualMove}
        >
          {(_id, index) => {
            const entry = after[index]
            if (!entry) return null
            return (
              <SortableRow key={entry.episodeId} id={entry.episodeId} disabled={!canEdit}>
                {(sortable) => (
                  <li
                    ref={sortable.ref}
                    data-row={index}
                    style={sortable.style}
                    className={`flex items-center gap-1 rounded-xl ${sortable.dragging ? "bg-player-track shadow-lg" : ""}`}
                  >
                    {row(
                      entry,
                      false,
                      <Tip label="Drag to reorder">
                        <button
                          type="button"
                          {...sortable.handle}
                          disabled={!canEdit}
                          data-cell=""
                          tabIndex={-1}
                          aria-label={`Move ${title(entry.episodeId)}`}
                          // oxlint-disable-next-line jsx-a11y/role-supports-aria-props -- aria-description is a global ARIA attribute and describes the keyboard action.
                          aria-description="Up and down arrows move it one place"
                          onKeyDown={(event) => {
                            if (!canEdit) return
                            if (event.key !== "ArrowUp" && event.key !== "ArrowDown") return
                            event.preventDefault()
                            void moveUpcoming({
                              playlistId: playlist.id,
                              episodeId: entry.episodeId,
                              currentEpisodeId: episodeId,
                              direction: event.key === "ArrowUp" ? -1 : 1
                            })
                              .then((move) => {
                                if (move === null) return
                                const step = {
                                  message: `Moved “${title(entry.episodeId)}”`,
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
                          className="-mr-1 grid size-11 shrink-0 cursor-grab touch-none place-items-center rounded-full text-player-muted hover:bg-player-track hover:text-player-foreground active:cursor-grabbing disabled:cursor-default disabled:opacity-40 disabled:hover:bg-transparent disabled:hover:text-player-muted"
                        >
                          <GripVertical aria-hidden="true" className="size-5" />
                        </button>
                      </Tip>
                    )}
                  </li>
                )}
              </SortableRow>
            )
          }}
        </VirtualSortableList>
      </ol>
      {after.length === 0 && (
        // The same dashed card as every other empty state.
        <p className="mx-3 mt-2 rounded-2xl border border-dashed border-player-track px-4 py-5 text-center text-small text-player-muted">
          Nothing after this. In a View, use Play Next or Play Last to add Episodes.
        </p>
      )}
    </div>
  )
})

function SwitchPlaylist() {
  const state = useAppState()
  const control = useAtomSet(playbackAtom)
  const episodes = AsyncResult.getOrElse(useAtomValue(entryEpisodesAtom), () => new Map())
  const { home } = useDrawer()
  return (
    <ul aria-label="Playlists" className="px-3">
      {state?.playlists.map((p) => {
        const start = p.cursor ?? p.entries[0]?.episodeId
        const active = p.id === state.activePlaylistId
        return (
          <li key={p.id}>
            <button
              type="button"
              disabled={start === undefined}
              onClick={() => {
                if (start !== undefined && !active) {
                  control({ _tag: "playEntry", playlistId: p.id, episodeId: start })
                }
                home()
              }}
              className={`flex min-h-14 w-full items-center gap-3 rounded-xl px-3 py-2 text-left hover:bg-player-track disabled:opacity-50 ${active ? "bg-player-track" : ""}`}
            >
              <span className="min-w-0 flex-1">
                <span className={`block text-row ${active ? "font-semibold" : ""}`}>{p.name}</span>
                <span className="block truncate text-small text-player-muted">
                  {active
                    ? "Playing from here"
                    : start
                      ? `${(p.entries.find((e) => e.episodeId === start)?.position ?? 0) > 0 ? "Resume at" : "Next"}: ${episodes.get(start)?.title ?? ""}`
                      : "No Entries"}
                </span>
              </span>
              <span className="text-small text-player-muted">{p.entries.length}</span>
            </button>
          </li>
        )
      })}
    </ul>
  )
}

function ChaptersPage() {
  const chapters = useShownValue((now) => now?.chapters ?? emptyChapters)
  const activeChapter = useShownValue((now) => (now ? chapterAt(now.chapters, now.position) : -1))
  return <ChaptersList chapters={chapters} playing={activeChapter} />
}

function DesktopChaptersSection() {
  const chapters = useShownValue((now) => now?.chapters ?? emptyChapters)
  const activeChapter = useShownValue((now) => (now ? chapterAt(now.chapters, now.position) : -1))
  if (chapters.length === 0) return null
  return (
    <section>
      <h3 className="px-6 pb-2 text-xs font-semibold tracking-[0.08em] text-player-muted uppercase">
        Chapters
      </h3>
      <ChaptersList chapters={chapters} playing={activeChapter} />
    </section>
  )
}

function UpNextPage() {
  const playlistId = useShownValue((now) => now?.playlistId ?? null)
  const episodeId = useShownValue((now) => now?.episodeId ?? null)
  if (playlistId === null || episodeId === null) return null
  return <UpNext playlistId={playlistId} episodeId={episodeId} />
}

/** Keeps ticking nowPlaying subscriptions isolated to live playback views so static
 * drawer pages (SwitchPlaylist, Episode, UpNext) only subscribe to identity selectors. */
function NowPlayingDrawerBody({
  currentEpisodeId,
  page,
  pinned,
  back,
  close,
  home,
  openPodcast
}: {
  readonly currentEpisodeId: string
  readonly page: DrawerPage | undefined
  readonly pinned: string | null
  readonly back: () => void
  readonly close: () => void
  readonly home: () => void
  readonly openPodcast: (subscriptionId: string) => void
}) {
  const wideDrawer = useMinWidth("44rem")
  return (
    <>
      <Drawer.Backdrop className="fixed inset-0 z-40 bg-black/50 transition-opacity duration-200 ease-out data-[ending-style]:opacity-0 data-[starting-style]:opacity-0" />
      <Drawer.Viewport className="fixed inset-0 z-50 flex items-end">
        <Drawer.Popup
          data-sheet="drawer"
          onKeyDown={wrapTab}
          // While a toast shows, its foot is kept free for it (components/feedback/Toasts).
          // Desktop: at least its usual height, and taller (to just under the window's top)
          // when the player, Chapters and Up next need it, rather than scrolling under a
          // dimmed strip.
          className="forced-colors:border forced-colors:border-[CanvasText] surface-dark relative flex h-[calc(100dvh-2.5rem)] w-full pb-[var(--toast-space,0px)] translate-y-[var(--drawer-swipe-movement-y)] flex-col rounded-t-3xl bg-player text-player-foreground shadow-2xl transition-[transform,opacity] duration-200 ease-out data-[ending-style]:translate-y-full data-[ending-style]:opacity-0 data-[starting-style]:translate-y-full data-[starting-style]:opacity-0 md:h-auto md:max-h-[calc(100dvh-1rem)] md:min-h-[min(46rem,calc(100dvh-4rem))] md:rounded-t-2xl short:md:h-[calc(100dvh-1rem)] focus-visible:outline-none"
        >
          <div className="flex h-14 shrink-0 items-center gap-2 px-3">
            {page ? (
              <button
                type="button"
                onClick={back}
                className="inline-flex h-11 items-center gap-0.5 rounded-full pr-3 pl-1 text-row font-medium hover:bg-player-track"
              >
                <ChevronLeft aria-hidden="true" className="size-5" />
                Back
              </button>
            ) : (
              <span
                aria-hidden="true"
                className="mx-auto mt-1 h-1 w-10 rounded-full bg-player-track md:hidden"
              />
            )}
            {/* The top page's heading names the dialog (AX-01), as the Episode's title does
              on the main page. */}
            {page && (
              <Drawer.Title
                tabIndex={-1}
                data-page-title=""
                className="flex-1 text-center text-row font-semibold"
              >
                {pageTitles[page]}
              </Drawer.Title>
            )}
            <Tip label={"Close"}>
              <button
                type="button"
                aria-label="Close Now Playing"
                onClick={close}
                className={`${iconButton} ${page ? "" : "absolute right-3"}`}
              >
                <ChevronDown aria-hidden="true" className="size-6" />
              </button>
            </Tip>
          </div>
          <div data-drawer-scroll="" className="min-h-0 flex-1 overflow-y-auto overscroll-contain">
            {page === undefined && (
              // Desktop: the player and Up next side by side in one centred column, not at
              // the sheet's far edges.
              <div className="md:mx-auto md:grid md:max-w-[64rem] md:grid-cols-[minmax(0,28rem)_minmax(0,28rem)] md:justify-center md:gap-12 md:px-6">
                <MainPage />
                {/* Desktop: Chapters and Up next beside the player. Avoid mounting on narrow viewports. */}
                {wideDrawer && (
                  <aside className="space-y-6">
                    <DesktopChaptersSection />
                    <section>
                      <h3 className="px-6 pb-2 text-xs font-semibold tracking-[0.08em] text-player-muted uppercase">
                        Up next
                      </h3>
                      <UpNextPage />
                    </section>
                  </aside>
                )}
              </div>
            )}
            {/* Each page centred under its centred title. */}
            {page !== undefined && (
              <div className="mx-auto w-full max-w-[44rem]">
                {page === "queue" && <UpNextPage />}
                {page === "chapters" && <ChaptersPage />}
                {page === "playlists" && <SwitchPlaylist />}
                {page === "episode" && (
                  <EpisodeDetail
                    episodeId={pinned ?? currentEpisodeId}
                    tone="dark"
                    onPlay={home}
                    onOpenPodcast={openPodcast}
                  />
                )}
              </div>
            )}
          </div>
        </Drawer.Popup>
      </Drawer.Viewport>
    </>
  )
}

export function NowPlayingDrawer() {
  const navigate = useNavigate()
  const currentEpisodeId = useShownValue((now) => now?.episodeId ?? null)
  const { drawer, back, close, home } = useDrawer()
  const setDrawer = useAtomSet(drawerAtom)
  const page = drawer.stack.at(-1)
  // The Episode page stays on the Episode it opened for, even when Played moves playback on.
  const [pinned, setPinned] = useState<string | null>(null)
  if (page === "episode" && pinned === null && currentEpisodeId !== null)
    setPinned(currentEpisodeId)
  if (page !== "episode" && pinned !== null) setPinned(null)
  // Back pops a stacked page, then closes the drawer (BROWSER-01).
  const afterClose = useBackLayers(
    drawer.open && currentEpisodeId !== null ? 1 + drawer.stack.length : 0,
    () =>
      setDrawer((d) =>
        d.stack.length > 0 ? { ...d, stack: d.stack.slice(0, -1) } : { open: false, stack: [] }
      )
  )
  const openPodcast = (subscriptionId: string) => {
    afterClose(() => void navigate(podcastLocation(subscriptionId)))
    close()
  }
  // A page's heading takes focus as the page opens, as a screen's does, so a screen reader
  // starts at the page rather than reading the whole drawer; going back returns focus to
  // the button that opened it.
  const shown = useRef<string | undefined>(undefined)
  useEffect(() => {
    const left = shown.current
    shown.current = drawer.open ? page : undefined
    if (!drawer.open || page === left) return
    const target = () =>
      page !== undefined
        ? document.querySelector<HTMLElement>("[data-sheet=drawer] [data-page-title]")
        : left !== undefined
          ? document.querySelector<HTMLElement>(`[data-sheet=drawer] [data-opens-page="${left}"]`)
          : null
    let frame = requestAnimationFrame(() => {
      frame = requestAnimationFrame(() => {
        // A fast reader may already have focused a row while the new page mounts.
        if (document.activeElement?.closest("[data-sheet=drawer] [data-cell]")) return
        target()?.focus({ preventScroll: true })
      })
    })
    return () => cancelAnimationFrame(frame)
  }, [page, drawer.open])
  if (currentEpisodeId === null) return null
  return (
    <Drawer.Root
      open={drawer.open}
      onOpenChange={(open, details) => {
        // Esc on a stacked page goes back one page, as Back does; on the main page it closes.
        if (
          !open &&
          details.reason === "escape-key" &&
          drawer.stack.length > (drawer.openedOn ?? 0)
        ) {
          details.cancel()
          setDrawer({ ...drawer, stack: drawer.stack.slice(0, -1) })
          return
        }
        // Keep the current stack while closing so the exiting sheet doesn't flash back to
        // MainPage; onOpenChangeComplete clears it once the exit transition finishes.
        setDrawer((current) => ({ ...current, open }))
      }}
      onOpenChangeComplete={(open) => {
        if (!open) setDrawer((current) => (current.open ? current : { open: false, stack: [] }))
      }}
    >
      <Drawer.Portal>
        <NowPlayingDrawerBody
          currentEpisodeId={currentEpisodeId}
          page={page}
          pinned={pinned}
          back={back}
          close={close}
          home={home}
          openPodcast={openPodcast}
        />
      </Drawer.Portal>
    </Drawer.Root>
  )
}

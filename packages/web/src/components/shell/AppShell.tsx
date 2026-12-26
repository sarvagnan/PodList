import { RegistryContext, useAtomMount, useAtomSet, useAtomValue } from "@effect/atom-react"
import { Link, Outlet, useRouter, useRouterState } from "@tanstack/react-router"
import { AsyncResult } from "effect/reactivity"
import {
  AudioLines,
  Filter,
  Library,
  ListMusic,
  Pause,
  Play,
  Plus,
  Search,
  SkipBack,
  SkipForward,
  Trash2
} from "lucide-react"
import {
  type ComponentType,
  type CSSProperties,
  lazy,
  memo,
  Suspense,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState
} from "react"
import { type DrawerPage, drawerAtom } from "../../app/drawer.ts"
import {
  useAppStateValue,
  useCanEdit,
  useLibraryReady,
  usePlayingPlaylistId,
  useShown,
  useSidebarState
} from "../../app/hooks.ts"
import { useReplayJournal } from "../../app/journal.ts"
import { isControlled } from "../../app/playing.ts"
import {
  backgroundSyncAtom,
  flushPlaybackAtom,
  nowPlayingAtom,
  playbackAtom
} from "../../app/runtime.ts"
import { useBackLayers } from "../../lib/backLayers.ts"
import { cameFrom, sectionOf } from "../../lib/cameFrom.ts"
import {
  chapterAt,
  nextChapterStart,
  playingArtwork,
  previousChapterStart
} from "../../lib/chapters.ts"
import { readDialogDraft } from "../../lib/dialogDraft.ts"
import { useListScrollKeys } from "../../lib/listScroll.ts"
import { useAnyMenuOpen } from "../../lib/menuLayer.ts"
import { singleKeyShortcuts } from "../../lib/remembered.ts"
import { leftFrom, selectorFor } from "../../lib/returnFocus.ts"
import { inMacApp } from "../../lib/share.ts"
import { useMinWidth } from "../../lib/useWide.ts"
import { backSeconds, forwardSeconds } from "../../playback/Playback.ts"
import { EpisodeSwipes } from "../episodes/EpisodeSwipes.tsx"
import { Tip } from "../feedback/Tip.tsx"
import { Toasts } from "../feedback/Toasts.tsx"
import { UndoShortcut } from "../feedback/UndoShortcut.tsx"
import { FeedRefreshStatus } from "../library/DesktopFeedRefresh.tsx"
import { PullToRefresh } from "../library/PullToRefresh.tsx"
import { PlayerMenus } from "../player/PlayerMenus.tsx"
import { Scrubber } from "../player/Scrubber.tsx"
import {
  ElsewhereLine,
  PlayingNotices,
  PlayQuestion,
  useRecentlyPlayed
} from "../player/Elsewhere.tsx"
import { SkipIcon } from "../player/SkipIcon.tsx"
import { usePlaybackProblem } from "../player/usePlaybackProblem.ts"
import { useEpisodeDrop } from "../playlists/useEpisodeDrop.ts"
import { useViewActions } from "../views/useViewActions.ts"
import { Artwork } from "./Artwork.tsx"
import {
  DesktopPanes,
  DesktopPaneToolbar,
  DesktopSidebar,
  desktopBuild,
  useDesktopPanes
} from "./DesktopPanes.tsx"
import { FirstRun, showGettingStarted } from "./FirstRun.tsx"
import { SyncIndicator } from "./SyncIndicator.tsx"
import { VersionNotice } from "./VersionNotice.tsx"

let loadedNowPlayingDrawer: ComponentType | null = null
let drawerPromise: Promise<ComponentType> | null = null
const drawerLoadedListeners = new Set<(Component: ComponentType) => void>()
const loadNowPlayingDrawer = () => {
  if (loadedNowPlayingDrawer !== null) return Promise.resolve(loadedNowPlayingDrawer)
  drawerPromise ??= import("../player/NowPlayingDrawer.tsx").then(
    (m) => {
      loadedNowPlayingDrawer = m.NowPlayingDrawer
      for (const listener of drawerLoadedListeners) listener(m.NowPlayingDrawer)
      drawerLoadedListeners.clear()
      return m.NowPlayingDrawer
    },
    (error: unknown) => {
      drawerPromise = null
      throw error
    }
  )
  return drawerPromise
}
const preloadNowPlayingDrawer = () => {
  void loadNowPlayingDrawer().catch(() => {})
}
const LazyShortcuts = lazy(() =>
  import("../feedback/Shortcuts.tsx").then((m) => ({ default: m.Shortcuts }))
)
const LazyRestoreDialog = lazy(() =>
  import("./RestoreDialog.tsx").then((m) => ({ default: m.RestoreDialog }))
)
const LazyNewPlaylistDialog = lazy(() =>
  import("../playlists/NewPlaylistDialog.tsx").then((m) => ({ default: m.NewPlaylistDialog }))
)
const LazyAutomation = lazy(() =>
  import("../../automation/Automation.tsx").then((m) => ({ default: m.Automation }))
)
const DesktopMainNotices =
  import.meta.env.MODE === "desktop"
    ? lazy(() =>
        import("./DesktopShellExtras.tsx").then((m) => ({ default: m.DesktopMainNotices }))
      )
    : null
const DesktopShellOverlays =
  import.meta.env.MODE === "desktop"
    ? lazy(() =>
        import("./DesktopShellExtras.tsx").then((m) => ({ default: m.DesktopShellOverlays }))
      )
    : null

const openShortcuts = () => document.dispatchEvent(new CustomEvent("podlist:shortcuts"))
const openNewPlaylist = () =>
  document.dispatchEvent(new CustomEvent("podlist:command", { detail: "newPlaylist" }))

const isTypingTarget = (el: Element | null) =>
  el instanceof HTMLElement &&
  (el.isContentEditable ||
    el instanceof HTMLTextAreaElement ||
    el instanceof HTMLSelectElement ||
    (el instanceof HTMLInputElement && !["checkbox", "radio", "range", "button"].includes(el.type)))

function NowPlayingDrawerSlot() {
  const { open } = useAtomValue(drawerAtom)
  const [DrawerComponent, setDrawerComponent] = useState<ComponentType | null>(
    () => loadedNowPlayingDrawer
  )
  // Mount the drawer as soon as its chunk is loaded (even while closed) so the very first
  // expand transitions from open=false -> true with data-[starting-style].
  useEffect(() => {
    if (DrawerComponent !== null) return
    if (loadedNowPlayingDrawer !== null) {
      setDrawerComponent(() => loadedNowPlayingDrawer)
      return
    }
    const onLoaded = (Component: ComponentType) => setDrawerComponent(() => Component)
    drawerLoadedListeners.add(onLoaded)
    if (!open) {
      return () => {
        drawerLoadedListeners.delete(onLoaded)
      }
    }
    let cancelled = false
    const attempt = () => {
      void loadNowPlayingDrawer().then(
        (Component) => {
          if (!cancelled) setDrawerComponent(() => Component)
        },
        () => {
          // Transient chunk failure: drawerPromise was cleared so the next open or reconnect retries.
        }
      )
    }
    attempt()
    window.addEventListener("online", attempt)
    return () => {
      cancelled = true
      drawerLoadedListeners.delete(onLoaded)
      window.removeEventListener("online", attempt)
    }
  }, [open, DrawerComponent])
  return DrawerComponent ? <DrawerComponent /> : null
}

function ShortcutsSlot() {
  const [open, setOpen] = useState(false)
  const [mounted, setMounted] = useState(false)
  useEffect(() => {
    const show = () => {
      setMounted(true)
      setOpen(true)
    }
    const onKey = (event: KeyboardEvent) => {
      if (
        event.key === "/" &&
        (event.metaKey || event.ctrlKey) &&
        !isTypingTarget(document.activeElement)
      ) {
        event.preventDefault()
        show()
      }
    }
    document.addEventListener("podlist:shortcuts", show)
    document.addEventListener("keydown", onKey)
    return () => {
      document.removeEventListener("podlist:shortcuts", show)
      document.removeEventListener("keydown", onKey)
    }
  }, [])
  if (!mounted) return null
  return (
    <Suspense fallback={null}>
      <LazyShortcuts open={open} onOpenChange={setOpen} />
    </Suspense>
  )
}

function NewPlaylistSlot() {
  const canEdit = useCanEdit()
  const { create: createView } = useViewActions()
  const router = useRouter()
  const [mounted, setMounted] = useState(false)
  const [newPlaylist, setNewPlaylist] = useState(false)
  const openedFrom = useRef<Element | null>(null)
  const returnFocus = useCallback(() => {
    const opener = openedFrom.current
    if (opener instanceof HTMLElement && opener.isConnected && opener.getClientRects().length > 0) {
      return opener
    }
    const candidates = [
      ...document.querySelectorAll<HTMLElement>(
        'button[aria-label="New Playlist"], nav[aria-label="Library and lists"] a[href], nav[aria-label="Sections"] a[href], main h1'
      )
    ]
    return candidates.find((el) => el.getClientRects().length > 0) ?? true
  }, [])
  // The Mac app's File and Help menus, plus Sidebar's New Playlist button (survives narrow resize).
  useEffect(() => {
    const onCommand = (event: Event) => {
      const command = (event as CustomEvent<string>).detail
      if (!canEdit && (command === "newPlaylist" || command === "newView")) return
      if (command === "newPlaylist") {
        openedFrom.current = document.activeElement
        setMounted(true)
        setNewPlaylist(true)
      }
      if (command === "newView") void createView()
      if (command === "gettingStarted") showGettingStarted((to) => router.navigate({ to }))
    }
    document.addEventListener("podlist:command", onCommand)
    return () => document.removeEventListener("podlist:command", onCommand)
  }, [createView, router, canEdit])
  if (!mounted) return null
  return (
    <Suspense fallback={null}>
      <LazyNewPlaylistDialog
        open={newPlaylist}
        onOpenChange={setNewPlaylist}
        onOpenChangeComplete={(stillOpen) => {
          if (!stillOpen) setMounted(false)
        }}
        finalFocus={returnFocus}
      />
    </Suspense>
  )
}

function RestoreDialogSlot() {
  const [hasDraft] = useState(() => readDialogDraft() !== null)
  if (!hasDraft) return null
  return (
    <Suspense fallback={null}>
      <LazyRestoreDialog />
    </Suspense>
  )
}

// Variant A (docs/design/ui-layout.md): phone has Views / Playlists / Library tabs with a
// mini-player above them; desktop has a sidebar of Views and Playlists and a player bar.

const tabs = [
  { to: "/views", label: "Views", icon: Filter },
  { to: "/playlists", label: "Playlists", icon: ListMusic },
  { to: "/library", label: "Library", icon: Library }
] as const

/** The playing Episode's title; a placeholder bar while its details are still syncing. */
const TrackTitle = memo(function TrackTitle({
  title,
  className
}: {
  readonly title: string
  readonly className: string
}) {
  const ready = useLibraryReady()
  // "Unavailable" only once it has had a moment to arrive: a cold start looks the Episode
  // up after the bar first draws, and mustn't flash an error meanwhile (APPEAR-11).
  const [patient, setPatient] = useState(true)
  useEffect(() => {
    const timer = setTimeout(() => setPatient(false), 2000)
    return () => clearTimeout(timer)
  }, [])
  if (title === "" && (!ready || patient)) {
    // As many lines as the title will take (two where the bar is narrow), so the bar keeps
    // its height when the title arrives (FLOW-01).
    return (
      <div className="@container min-w-0">
        {/* oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- Keep the live region on its existing layout wrapper. */}
        <span role="status" aria-label="Loading Episode" className="block">
          <span className={`flex h-[1lh] items-center font-semibold ${className}`}>
            <span className="block h-3.5 w-40 max-w-full rounded bg-player-track" />
          </span>
          <span
            className={`hidden h-[1lh] items-center font-semibold @max-[6rem]:flex ${className}`}
          >
            <span className="block h-3.5 w-20 max-w-full rounded bg-player-track" />
          </span>
        </span>
      </div>
    )
  }
  // One line, so the bar keeps its height as titles arrive; a second line only when the
  // text is large for the space (WTYPE-02), measured in rem.
  return (
    <div className="@container min-w-0">
      <p className={`line-clamp-1 font-semibold break-words @max-[6rem]:line-clamp-2 ${className}`}>
        {title || "Episode unavailable"}
      </p>
    </div>
  )
})

function NowPlaying({ variant }: { readonly variant: "phone" | "desktop" }) {
  const desktopBar = useRef<HTMLElement>(null)
  const current = useShown()
  const recently = useRecentlyPlayed()
  // The enlarged player reserves its actual height for content and focus (WTYPE-02).
  const hasCurrent = current !== null
  useEffect(() => {
    if (!hasCurrent) return
    if (typeof window.requestIdleCallback === "function") {
      const idleId = window.requestIdleCallback(
        () => {
          preloadNowPlayingDrawer()
        },
        {
          timeout: 1000
        }
      )
      return () => window.cancelIdleCallback(idleId)
    }
    const timer = setTimeout(() => {
      preloadNowPlayingDrawer()
    }, 600)
    return () => clearTimeout(timer)
  }, [hasCurrent])
  useEffect(() => {
    if (!hasCurrent || variant !== "desktop") return
    const bar = desktopBar.current
    if (bar === null) return
    let written: number | null = null
    const apply = (height: number) => {
      const rounded = Math.ceil(height) + 12 // Include the floating bar’s bottom gap.
      // All CSS consumers clamp to at least 96 px; skip :root writes at default text sizes.
      const next = rounded > 96 ? rounded : null
      if (next === written) return
      written = next
      if (next === null) document.documentElement.style.removeProperty("--desktop-player")
      else document.documentElement.style.setProperty("--desktop-player", `${next}px`)
    }
    const observer = new ResizeObserver((entries) => {
      const entry = entries[0]
      if (!entry) return
      apply(entry.borderBoxSize[0]?.blockSize ?? entry.contentRect.height)
    })
    observer.observe(bar)
    return () => {
      observer.disconnect()
      if (written !== null) document.documentElement.style.removeProperty("--desktop-player")
    }
  }, [hasCurrent, variant])
  const control = useAtomSet(playbackAtom)
  const setDrawer = useAtomSet(drawerAtom)
  const openDrawer = (stack: ReadonlyArray<DrawerPage>) =>
    setDrawer({ open: true, stack, openedOn: stack.length })
  const problem = usePlaybackProblem(current)
  const currentPlaylistId = current?.playlistId
  const currentEpisodeId = current?.episodeId
  const playlistName = useAppStateValue((state) =>
    currentPlaylistId === undefined
      ? null
      : (state?.playlists.find((p) => p.id === currentPlaylistId)?.name ?? null)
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
  // Nothing half-filled while the catalogue arrives on a new Device (APPEAR-11).
  const label = current.title ? `${current.podcast} · ${playlistName ?? ""}` : "\u00a0"
  const progress = current.duration ? Math.min(100, (current.position / current.duration) * 100) : 0
  // While another Device plays, the buttons work it once it is controlled.
  const worked = current.other === null || isControlled(current)
  const button =
    "grid size-11 shrink-0 place-items-center rounded-full text-player-foreground hover:bg-player-track active:bg-player-track/70"
  const toggle = (
    <Tip label={current.playing ? "Pause" : "Play"}>
      <button
        type="button"
        data-play=""
        aria-label={current.playing ? "Pause" : "Play"}
        onClick={() => control({ _tag: "toggle" })}
        className="grid size-11 shrink-0 place-items-center rounded-full border border-transparent bg-player-foreground text-player hover:bg-player-foreground/90 active:bg-player-foreground/75"
      >
        {current.playing ? (
          <Pause aria-hidden="true" className="size-5 fill-current" />
        ) : (
          <Play aria-hidden="true" className="size-5 translate-x-px fill-current" />
        )}
      </button>
    </Tip>
  )
  const back = (
    <Tip label={`Back ${backSeconds} seconds`}>
      <button
        type="button"
        aria-label={`Back ${backSeconds} seconds`}
        onClick={() => control({ _tag: "skip", seconds: -backSeconds })}
        className={button}
      >
        <SkipIcon seconds={backSeconds} direction="back" />
      </button>
    </Tip>
  )
  const forward = (
    <Tip label={`Forward ${forwardSeconds} seconds`}>
      <button
        type="button"
        aria-label={`Forward ${forwardSeconds} seconds`}
        onClick={() => control({ _tag: "skip", seconds: forwardSeconds })}
        className={button}
      >
        <SkipIcon seconds={forwardSeconds} direction="forward" />
      </button>
    </Tip>
  )
  const bar = (
    <span
      aria-hidden="true"
      className="progress-track absolute inset-x-0 bottom-0 h-0.5 bg-player-track"
    >
      <span className="progress-fill block h-full bg-progress" style={{ width: `${progress}%` }} />
    </span>
  )
  // Plain words and a way forward, not the media element's own text (COPY-02).
  const error = problem && (
    <p role="alert" className="flex items-center gap-2 text-small text-player-danger">
      <span className="truncate" title={problem.long}>
        {problem.short}
      </span>
      <span className="sr-only">{problem.long}</span>
      {problem.retry && (
        <button
          type="button"
          onClick={problem.retry}
          className="shrink-0 rounded-full bg-player-track px-3 py-1 font-semibold text-player-foreground hover:bg-player-track/80 active:bg-player-track/60"
        >
          Try again
        </button>
      )}
    </p>
  )

  if (variant === "phone") {
    return (
      <section
        aria-label="Now playing"
        className="@container surface-dark relative mx-2.5 overflow-hidden rounded-2xl bg-player p-2.5 text-player-foreground forced-colors:border forced-colors:border-[CanvasText]"
      >
        <ElsewhereLine className="mb-2 pl-1" />
        {/* Beside the buttons there is no room for the name of the Device. */}
        {recently && (
          <p className="mb-1.5 truncate pl-1 text-small text-player-muted">{recently}</p>
        )}
        <div className="flex items-center gap-2">
          {/* Tapping the bar outside its buttons opens Now Playing. */}
          <button
            type="button"
            aria-label={`Open Now Playing: ${current.title}`}
            onPointerEnter={() => {
              preloadNowPlayingDrawer()
            }}
            onFocus={() => {
              preloadNowPlayingDrawer()
            }}
            onClick={() => openDrawer([])}
            className="flex min-w-0 flex-1 items-center gap-3 rounded-xl text-left"
          >
            <Artwork url={current.artworkUrl} name={current.podcast} size={44} />
            <span className="min-w-0 flex-1 pl-1">
              <TrackTitle title={current.title} className="text-small" />
              {problem ? (
                // The short form fits the bar; the drawer says the rest.
                <span role="alert" className="block truncate text-small text-player-danger">
                  {problem.short}
                  <span className="sr-only">. {problem.long}</span>
                </span>
              ) : (
                <span className="block truncate text-small text-player-muted">
                  {current.note ?? label}
                </span>
              )}
            </span>
          </button>
          {!worked ? null : problem?.retry ? (
            <button
              type="button"
              onClick={problem.retry}
              className="min-h-9 shrink-0 rounded-full bg-player-track px-3 text-small font-semibold text-player-foreground active:bg-player-track/70"
            >
              Try again
            </button>
          ) : (
            // Large text on a small phone: the title keeps the room; back 15 is in Now Playing.
            // Back 15 as the design has it; only the narrowest bar gives it up for the title.
            <span className="contents @max-[20rem]:hidden">{back}</span>
          )}
          {worked && toggle}
          {worked && forward}
          {/* The queue badge (docs/design/ui-layout.md): Entries after this one; it opens
            Now Playing on Up next. */}
          {playlistName !== null && (
            <button
              type="button"
              aria-label={`Up next: ${queued} in ${playlistName}`}
              onPointerEnter={() => {
                preloadNowPlayingDrawer()
              }}
              onFocus={() => {
                preloadNowPlayingDrawer()
              }}
              onClick={() => openDrawer(["queue"])}
              className={`${button} relative @max-[17rem]:hidden`}
            >
              <ListMusic aria-hidden="true" className="size-5" />
              {queued > 0 && (
                <span
                  aria-hidden="true"
                  className="absolute top-0.5 right-0 grid h-[1.125rem] min-w-[1.125rem] place-items-center rounded-full bg-player-foreground px-1 text-xs leading-none font-bold text-player tabular-nums"
                >
                  {queued}
                </span>
              )}
            </button>
          )}
        </div>
        {bar}
      </section>
    )
  }
  const chapter = current.chapters[chapterAt(current.chapters, current.position)]
  const chapterButton = (label: string, target: number | null, Icon: typeof SkipBack) => (
    <Tip label={label}>
      <button
        type="button"
        aria-label={label}
        disabled={target === null || !worked}
        onClick={() => target !== null && control({ _tag: "seek", seconds: target })}
        className="grid size-6 shrink-0 place-items-center rounded-md hover:bg-player-track disabled:opacity-40 disabled:hover:bg-transparent"
      >
        <Icon aria-hidden="true" className="size-3.5 fill-current" />
      </button>
    </Tip>
  )
  return (
    <section
      aria-label="Now playing"
      ref={desktopBar}
      className={`surface-dark @container fixed inset-x-3.5 bottom-3 z-10 rounded-2xl border border-player-track bg-player px-3.5 py-2 text-player-foreground shadow-lg forced-colors:border-[CanvasText] ${desktopBuild ? "block" : "hidden md:block"}`}
    >
      <ElsewhereLine className="mb-1.5 pl-1" />
      <div className="grid grid-cols-[auto_minmax(0,1fr)] items-center gap-x-3 gap-y-1 @min-[44rem]:grid-cols-[14.75rem_minmax(0,1fr)_14.75rem]">
        <div className="flex items-center gap-1">
          <button
            type="button"
            aria-label={`Open Now Playing: ${current.title}`}
            onPointerEnter={() => {
              preloadNowPlayingDrawer()
            }}
            onFocus={() => {
              preloadNowPlayingDrawer()
            }}
            onClick={() => openDrawer([])}
            className="flex min-w-0 items-center gap-3 rounded-xl text-left"
          >
            <Artwork
              url={playingArtwork(current.chapters, current.position, current.artworkUrl)}
              name={current.podcast}
              size={56}
            />
          </button>
          {worked && back}
          {worked && toggle}
          {worked && forward}
        </div>
        <div className="flex min-w-0 flex-col items-stretch">
          {/* Reserve the chapter line even when absent. Only the text block recentres. */}
          <div className="flex h-[3.5rem] min-w-0 flex-col justify-center text-center">
            {current.chapters.length > 0 && (
              <div className="flex h-5 items-center justify-center gap-1 text-small font-medium text-progress">
                {chapterButton(
                  "Previous Chapter",
                  previousChapterStart(current.chapters, current.position),
                  SkipBack
                )}
                <button
                  type="button"
                  className="truncate hover:underline"
                  aria-label="Open Chapters"
                  onClick={() => openDrawer(["chapters"])}
                >
                  {chapter?.title || "Chapters"}
                </button>
                {chapterButton(
                  "Next Chapter",
                  nextChapterStart(current.chapters, current.position),
                  SkipForward
                )}
              </div>
            )}
            <button
              type="button"
              className="min-w-0 rounded-md text-center"
              onClick={() => openDrawer([])}
            >
              <TrackTitle title={current.title} className="text-row leading-tight" />
              <span className="block truncate text-small leading-tight text-player-muted">
                {current.note ?? recently ?? current.podcast}
              </span>
            </button>
          </div>
          <Scrubber
            position={current.position}
            duration={current.duration}
            chapters={current.chapters}
            readOnly={!worked}
            onSeek={(seconds) => control({ _tag: "seek", seconds })}
          />
        </div>
        <div className="col-span-2 flex min-w-0 items-center justify-end gap-2 @min-[44rem]:col-span-1">
          {worked && <PlayerMenus current={current} compact />}
          {playlistName !== null && (
            <Tip label={`Up next in ${playlistName}`}>
              <button
                type="button"
                onPointerEnter={() => {
                  preloadNowPlayingDrawer()
                }}
                onFocus={() => {
                  preloadNowPlayingDrawer()
                }}
                onClick={() => openDrawer(["queue"])}
                aria-label={`Up next: ${queued} in ${playlistName}`}
                className="flex min-h-11 min-w-0 items-center gap-1.5 rounded-lg text-left hover:bg-player-track"
              >
                <ListMusic aria-hidden="true" className="size-4 shrink-0" />
                <span className="min-w-0">
                  <span className="block truncate text-row font-semibold">{playlistName}</span>
                  <span className="block truncate text-small text-player-muted">{queued} next</span>
                </span>
              </button>
            </Tip>
          )}
        </div>
      </div>
      {error}
    </section>
  )
}

/** Mounts only the active responsive NowPlaying bar so phone and desktop never both tick. */
function ResponsiveNowPlaying({ variant }: { readonly variant: "phone" | "desktop" }) {
  const wide = useMinWidth("44rem")
  if (variant === "phone") return desktopBuild || wide ? null : <NowPlaying variant="phone" />
  return desktopBuild || wide ? <NowPlaying variant="desktop" /> : null
}

/** Placeholder rows while the Library loads, so headings never sit over nothing (FLOW-06). */
function SidebarSkeleton() {
  return (
    // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- Keep the live region on its existing layout wrapper.
    <span role="status" aria-label="Loading" className="flex flex-col gap-0.5">
      {[0.7, 0.55, 0.62].map((width) => (
        <span key={width} className="flex min-h-9 items-center px-2.5">
          <span className="h-3 rounded bg-secondary" style={{ width: `${width * 100}%` }} />
        </span>
      ))}
    </span>
  )
}

const Sidebar = memo(function Sidebar() {
  const canEdit = useCanEdit()
  const episodeDrop = useEpisodeDrop(desktopBuild && canEdit)
  const playingPlaylistId = usePlayingPlaylistId()
  const sidebar = useSidebarState()
  const { create: createView } = useViewActions()
  const ready = useLibraryReady()
  // An Episode keeps the highlight of the list it was opened from (LIST-06).
  const path = useRouterState({ select: (r) => r.location.pathname })
  const entry = useRouterState({ select: (r) => r.location.state.__TSR_key ?? "initial" })
  const from = path.startsWith("/episodes") ? cameFrom.of(entry) : null
  const held = (to: string) =>
    from !== null && (from === to || from.startsWith(`${to}/`)) ? " active" : ""
  // Rows keep their natural text height and scroll in short windows (WTYPE-02).
  const link =
    "nav-select relative flex min-h-9 shrink-0 items-center justify-between gap-2 rounded-lg px-2.5 py-1 text-row text-foreground hover:bg-secondary active:bg-input [&.active]:bg-accent [&.active]:font-semibold"
  // The section headings lead to their overviews (all Views, all Playlists), and show
  // as selected there.
  const heading =
    "mt-4 flex min-h-8 shrink-0 items-center rounded-lg px-2.5 text-xs font-semibold tracking-[0.08em] text-muted-foreground uppercase hover:text-foreground [&.active]:bg-accent [&.active]:text-foreground"
  return (
    <nav
      aria-label="Library and lists"
      className={`sticky top-0 h-[calc(100dvh-max(96px,var(--desktop-player,0px)))] shrink-0 scroll-pb-2 flex-col gap-0.5 overflow-y-auto border-r px-3 pt-5 pb-2 [@media(max-height:48rem)]:gap-0 [@media(max-height:48rem)]:pt-3 [&>*]:shrink-0 ${desktopBuild ? "flex w-full" : "hidden w-56 md:flex"}`}
    >
      <p className="px-2.5 pb-2 font-heading text-lg font-semibold">PodList</p>
      <Link
        to="/search"
        className={`mb-1 flex min-h-10 items-center gap-2 rounded-lg bg-secondary px-2.5 text-row text-muted-foreground hover:bg-input active:bg-input/70 [&.active]:bg-accent [&.active]:text-foreground${held("/search")}`}
      >
        <Search aria-hidden="true" className="size-4" />
        <span className="flex-1">Search</span>
        {/Mac/.test(navigator.platform) && (
          <kbd className="rounded border border-input px-1.5 font-sans text-xs">⌘K</kbd>
        )}
      </Link>
      <div className="flex items-center justify-between">
        <Link to="/views" activeOptions={{ exact: true }} className={heading}>
          Views
        </Link>
        <Tip label="New View">
          <button
            type="button"
            disabled={!canEdit}
            aria-label="New View"
            onClick={() => void createView()}
            className="mt-4 grid size-8 place-items-center rounded-full text-muted-foreground hover:bg-secondary hover:text-foreground active:bg-input"
          >
            <Plus aria-hidden="true" className="size-4" />
          </button>
        </Tip>
      </div>
      {sidebar === null && <SidebarSkeleton />}
      {sidebar?.views.length === 0 && ready && (
        <p className="px-2.5 py-1.5 text-small text-muted-foreground">No Views yet</p>
      )}
      {sidebar?.views.map((v) => (
        <Link
          key={v.id}
          to="/views/$viewId"
          params={{ viewId: v.id }}
          className={`${link}${held(`/views/${v.id}`)}`}
        >
          {v.name}
        </Link>
      ))}
      <div className="flex items-center justify-between">
        <Link to="/playlists" activeOptions={{ exact: true }} className={heading}>
          Playlists
        </Link>
        <Tip label="New Playlist">
          <button
            type="button"
            disabled={!canEdit}
            aria-label="New Playlist"
            onClick={openNewPlaylist}
            className="mt-4 grid size-8 place-items-center rounded-full text-muted-foreground hover:bg-secondary hover:text-foreground active:bg-input"
          >
            <Plus aria-hidden="true" className="size-4" />
          </button>
        </Tip>
      </div>
      {sidebar === null && <SidebarSkeleton />}
      {sidebar?.playlists.map((p) => {
        const active = p.id === sidebar.activePlaylistId
        return (
          <Link
            key={p.id}
            to="/playlists/$playlistId"
            params={{ playlistId: p.id }}
            {...episodeDrop(p.id)}
            className={`${link}${held(`/playlists/${p.id}`)} data-[episode-drop=over]:bg-accent data-[episode-drop=over]:outline-2 data-[episode-drop=over]:outline-primary`}
          >
            <span className="flex min-w-0 items-center gap-2">
              <span className="truncate">{p.name}</span>
              {/* A shape and a name, not only a colour (AX-02). */}
              {/* The Active Playlist: a waveform while it plays, a dot while it waits, so the
                  mark doesn't say "playing" when nothing is (a shape too, not only colour). */}
              {active &&
                (playingPlaylistId === p.id ? (
                  <AudioLines
                    aria-label="Active Playlist, playing"
                    className="size-4 shrink-0 text-primary"
                  />
                ) : (
                  // Said in words on hover and focus too, not only to screen readers.
                  <Tip label="Active Playlist">
                    <span
                      // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- The labelled icon wraps inline vector artwork.
                      role="img"
                      aria-label="Active Playlist"
                      // Forced colours drop backgrounds: it keeps the text colour (APPEAR-03).
                      className="size-2 shrink-0 rounded-full bg-primary forced-colors:bg-[CanvasText] forced-colors:forced-color-adjust-none"
                    />
                  </Tip>
                ))}
            </span>
            <span className="text-small text-muted-foreground">{p.count}</span>
          </Link>
        )
      })}
      {sidebar !== null && (sidebar.trashCount > 0 || path === "/playlists/trash") && (
        // Set apart from the Playlists above it: an icon and a little space, so it doesn't
        // read as one of them.
        <Link to="/playlists/trash" className={`${link} mt-1 text-muted-foreground`}>
          <span className="flex items-center gap-2">
            <Trash2 aria-hidden="true" className="size-4" />
            Trash
          </span>
          <span className="text-xs">{sidebar.trashCount}</span>
        </Link>
      )}
      <div className="flex-1" />
      <SyncIndicator variant="desktop" />
      <Link to="/library" className={`${link}${held("/library")}`}>
        Library
      </Link>
      <Link
        to="/settings"
        aria-current={path === "/listening-stats" ? "page" : undefined}
        className={`${link}${path === "/listening-stats" ? " active" : ""}`}
      >
        Settings
      </Link>
      <button type="button" onClick={openShortcuts} className={`${link} text-muted-foreground`}>
        {/* Smaller beside the longer "Ctrl+/", so that the row keeps to one line. */}
        <span className={/Mac/.test(navigator.platform) ? "" : "text-small"}>
          Keyboard shortcuts
        </span>
        <kbd className="rounded border border-input px-1.5 font-sans text-xs whitespace-nowrap">
          {/Mac/.test(navigator.platform) ? "⌘/" : "Ctrl+/"}
        </kbd>
      </button>
    </nav>
  )
})

/** Mounts the web Sidebar only at desktop widths so phones skip its subscriptions and links. */
function ResponsiveSidebar() {
  const wide = useMinWidth("44rem")
  return wide ? <Sidebar /> : null
}

function BottomTabs() {
  // Screens reached from a tab keep that tab selected: Episodes and Search from Views,
  // Settings from Library (LIST-06).
  const path = useRouterState({ select: (r) => r.location.pathname })
  const entry = useRouterState({ select: (r) => r.location.state.__TSR_key ?? "initial" })
  // An Episode belongs to the section it was opened from (a Playlist, a podcast, a View).
  const episodeSection = path.startsWith("/episodes") ? sectionOf(cameFrom.of(entry)) : null
  const section = (to: string) =>
    episodeSection === to ||
    (to === "/views" && path.startsWith("/search")) ||
    (to === "/library" && (path.startsWith("/settings") || path === "/listening-stats"))
  return (
    <nav
      aria-label="Sections"
      className="flex gap-1 px-2 pt-1.5 pb-[max(env(safe-area-inset-bottom),12px)]"
    >
      {tabs.map(({ to, label, icon: Icon }) => (
        <Link
          key={to}
          to={to}
          aria-current={section(to) ? "page" : undefined}
          className={`group flex min-h-14 flex-1 flex-col items-center justify-center gap-1 text-small font-medium text-muted-foreground [&.active]:font-bold [&.active]:text-primary ${section(to) ? "active" : ""}`}
        >
          {/* The selected tab gets a pill behind its icon as well as colour (AX-02). */}
          <span className="tab-indicator grid h-8 w-16 place-items-center rounded-full group-[.active]:bg-accent">
            <Icon aria-hidden="true" className="size-[1.375rem]" />
          </span>
          {label}
        </Link>
      ))}
    </nav>
  )
}

/**
 * After moving to another screen, focus its heading, as a page load would; coming back
 * (Back or Forward), focus the control that took you away, so the place is kept (WKEY-03).
 */
/**
 * An open popup menu (a row's ⋯, Speed, Sleep, a right-click menu) is a layer too: Back
 * closes it, as Esc does, rather than leaving the screen or closing the drawer under it
 * (BROWSER-01).
 */
function MenuBackLayer() {
  const open = useAnyMenuOpen()
  useBackLayers(open ? 1 : 0, () => {
    const menu = document.querySelector<HTMLElement>('[role="menu"]')
    const target = menu?.contains(document.activeElement)
      ? (document.activeElement as HTMLElement)
      : menu
    target?.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true })
    )
  })
  return null
}

/** A file dropped anywhere but a drop area must not open in place of the app (DRAG-01). */
function useStrayDropGuard() {
  useEffect(() => {
    if (desktopBuild) return
    const guard = (event: DragEvent) => {
      if (!event.dataTransfer?.types.includes("Files")) return
      const target = event.target instanceof Element ? event.target : null
      if (target?.closest('[data-file-drop], input[type="file"]')) return
      event.preventDefault()
      if (event.type === "dragover") event.dataTransfer.dropEffect = "none"
    }
    window.addEventListener("dragover", guard)
    window.addEventListener("drop", guard)
    return () => {
      window.removeEventListener("dragover", guard)
      window.removeEventListener("drop", guard)
    }
  }, [])
}

function useFocusOnNavigation() {
  const router = useRouter()
  useEffect(() => {
    const keyOf = (location: { readonly state: { readonly __TSR_key?: string } }) =>
      location.state.__TSR_key ?? "initial"
    const leaving = router.subscribe("onBeforeNavigate", (event) => {
      if (event.fromLocation === undefined || !event.pathChanged) return
      // Before the next screen renders, so its back link can name where it came from.
      cameFrom.set(event.fromLocation.pathname, keyOf(event.toLocation))
      const selector = selectorFor(document.activeElement)
      if (selector) leftFrom.set(keyOf(event.fromLocation), selector)
    })
    // Same screen, a panel opened or closed (Back and Forward over ?episode= or ?edit=):
    // if focus fell to the page with what it was on, it goes to the panel's heading, or
    // back to the row the panel showed (WKEY-03).
    const panelMoved = router.subscribe("onResolved", (event) => {
      if (event.fromLocation === undefined || event.pathChanged) return
      const before = event.fromLocation.search as { episode?: unknown; edit?: unknown }
      const after = event.toLocation.search as { episode?: unknown; edit?: unknown }
      if ((desktopBuild || before.episode === after.episode) && before.edit === after.edit) return
      let tries = 30
      const settle = () => {
        const active = document.activeElement
        const lost = active === null || active === document.body || !active.isConnected
        if (!lost) return
        const shown = typeof before.episode === "string" ? before.episode : null
        const target =
          after.edit === true
            ? document.querySelector<HTMLElement>("[data-edit-heading]")
            : typeof after.episode === "string"
              ? document.querySelector<HTMLElement>("main aside h2[tabindex]")
              : ((shown
                  ? document.querySelector<HTMLElement>(
                      `main [data-episode-title="${CSS.escape(shown)}"]`
                    )
                  : null) ?? document.querySelector<HTMLElement>("[data-edit-view], main h1"))
        if (target) target.focus({ preventScroll: true })
        else if (--tries > 0) requestAnimationFrame(settle)
      }
      requestAnimationFrame(() => requestAnimationFrame(settle))
    })
    const arrived = router.subscribe("onResolved", (event) => {
      if (event.fromLocation === undefined || !event.pathChanged) return
      const back = leftFrom.get(keyOf(event.toLocation))
      // The heading or the row may arrive a moment later, with the screen's data: try for
      // a second.
      let tries = 60
      const focusHere = () => {
        // A screen that put focus somewhere itself (Search's field) keeps it; a heading
        // focused for want of anything better gives way to the row it was left from.
        const main = document.querySelector("main")
        const active = document.activeElement
        if (
          main?.contains(active) &&
          active !== main &&
          !(back && active instanceof HTMLElement && active.matches("main h1"))
        )
          return
        // The row it left from, once its list is back; the heading if it doesn't return.
        const target =
          (back ? document.querySelector<HTMLElement>(back) : null) ??
          (back && tries > 1 ? null : document.querySelector<HTMLElement>("main h1"))
        if (target !== null) target.focus({ preventScroll: true })
        else if (--tries > 0) requestAnimationFrame(focusHere)
      }
      requestAnimationFrame(focusHere)
    })
    return () => {
      leaving()
      arrived()
      panelMoved()
    }
  }, [router])
}

/** The Mac app's Controls menu: play/pause, skips and Chapters, sent as an event. */
function DesktopMenuControls() {
  const registry = useContext(RegistryContext)
  const control = useAtomSet(playbackAtom)
  const setDrawer = useAtomSet(drawerAtom)
  useAtomMount(nowPlayingAtom)
  useEffect(() => {
    const onControl = (event: Event) => {
      if (!(event instanceof CustomEvent) || typeof event.detail !== "string") return
      const command: string = event.detail
      if (command === "toggle") return control({ _tag: "toggle" })
      if (command === "stop") {
        if (!document.querySelector('[data-sheet="dialog"], [role="alertdialog"]'))
          control({ _tag: "stop" })
        return
      }
      const playing = AsyncResult.getOrElse(registry.get(nowPlayingAtom), () => null)
      if (playing === null) return
      if (command === "nowPlaying") return setDrawer({ open: true, stack: [] })
      if (command.startsWith("speed:")) {
        const speed = Number(command.slice(6))
        if (Number.isFinite(speed) && speed >= 0.5 && speed <= 3)
          control({ _tag: "setSpeed", speed })
        return
      }
      if (command.startsWith("sleep:")) {
        const when = command.slice(6)
        if (when === "off") return control({ _tag: "setSleep", sleep: null })
        if (when === "episode")
          return control({ _tag: "setSleep", sleep: { _tag: "EndOfEpisode" } })
        if (when === "chapter")
          return control({ _tag: "setSleep", sleep: { _tag: "EndOfChapter" } })
        const minutes = Number(when)
        if (Number.isSafeInteger(minutes) && minutes >= 5 && minutes <= 120)
          control({ _tag: "setSleep", sleep: { _tag: "Minutes", minutes } })
        return
      }
      const seek = (seconds: number | null) =>
        seconds !== null && control({ _tag: "seek", seconds })
      switch (command) {
        case "back":
          return control({ _tag: "skip", seconds: -backSeconds })
        case "forward":
          return control({ _tag: "skip", seconds: forwardSeconds })
        case "previousChapter":
          return seek(previousChapterStart(playing.chapters, playing.position))
        case "nextChapter":
          return seek(nextChapterStart(playing.chapters, playing.position))
      }
    }
    document.addEventListener("podlist:control", onControl)
    // The Mac app's ⌘← ⌘→ (skips) and ⌥⌘← ⌥⌘→ (Chapters), which its menu shows but
    // leaves to the page, so text fields keep them for the caret (BROWSER-07).
    const onKey = (event: KeyboardEvent) => {
      const commandKey = /Mac/.test(navigator.platform)
        ? event.metaKey && !event.ctrlKey
        : event.ctrlKey && !event.metaKey
      if (!inMacApp || !commandKey || event.shiftKey) return
      if (event.key === "." && !event.altKey) {
        if (!document.querySelector('[data-sheet="dialog"], [role="alertdialog"]')) {
          event.preventDefault()
          control({ _tag: "stop" })
        }
        return
      }
      if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return
      const target = event.target as HTMLElement
      if (target.closest("input, textarea, select, [contenteditable]")) return
      event.preventDefault()
      const left = event.key === "ArrowLeft"
      const command = event.altKey
        ? left
          ? "previousChapter"
          : "nextChapter"
        : left
          ? "back"
          : "forward"
      document.dispatchEvent(new CustomEvent("podlist:control", { detail: command }))
    }
    document.addEventListener("keydown", onKey)
    return () => {
      document.removeEventListener("podlist:control", onControl)
      document.removeEventListener("keydown", onKey)
    }
  }, [control, registry, setDrawer])
  return null
}

/** Cmd/Ctrl-K: Search, from anywhere. Also the Mac app's Go menu ("podlist:go"). */
function useSearchKey() {
  const router = useRouter()
  useEffect(() => {
    const focusSearch = (scoped: boolean) => {
      const field = scoped
        ? document.querySelector<HTMLInputElement>("main [data-context-search]")
        : null
      if (field) field.focus()
      else if (router.state.location.pathname === "/search")
        document.querySelector<HTMLInputElement>('main input[type="search"]')?.focus()
      else void router.navigate({ to: "/search" })
    }
    const command = (event: Event) => {
      if ((event as CustomEvent<string>).detail === "find") focusSearch(true)
    }
    const go = (event: Event) => {
      const to = (event as CustomEvent<string>).detail
      if (to === "/search") focusSearch(false)
      else void router.navigate({ to })
    }
    document.addEventListener("podlist:go", go)
    document.addEventListener("podlist:command", command)
    return () => {
      document.removeEventListener("podlist:go", go)
      document.removeEventListener("podlist:command", command)
    }
  }, [router])
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      // ⌘K on a Mac; elsewhere Ctrl+K is the browser's own (BROWSER-05). "/" everywhere,
      // as on the web's search boxes, when not typing.
      const commandK =
        event.key.toLowerCase() === "k" && event.metaKey && !event.ctrlKey && !event.altKey
      const slash =
        event.key === "/" &&
        singleKeyShortcuts.get() &&
        !event.metaKey &&
        !event.ctrlKey &&
        !event.altKey &&
        !(event.target as HTMLElement).closest(
          "input, textarea, select, [contenteditable], [role=dialog]"
        )
      if (!commandK && !slash) return
      event.preventDefault()
      const field = document.querySelector<HTMLInputElement>('main input[type="search"]')
      if (router.state.location.pathname === "/search" && field) field.focus()
      else void router.navigate({ to: "/search" })
    }
    document.addEventListener("keydown", onKey)
    return () => document.removeEventListener("keydown", onKey)
  }, [router])
}

/** Space plays or pauses when no control has focus, as in other media apps. */
function usePlayPauseKey() {
  const control = useAtomSet(playbackAtom)
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (
        event.key !== " " ||
        !singleKeyShortcuts.get() ||
        event.repeat ||
        event.shiftKey ||
        event.metaKey ||
        event.ctrlKey ||
        event.altKey
      )
        return
      const target = event.target as HTMLElement
      if (
        target.closest(
          "input, textarea, select, button, a, [contenteditable], [role=menu], [role=alertdialog]"
        )
      ) {
        return
      }
      // The player drawer accepts Space on its background; form dialogs keep it (WCOPY-01).
      const dialog = target.closest("[role=dialog]")
      if (dialog && !dialog.matches('[data-sheet="drawer"]')) return
      if (event.defaultPrevented) return
      event.preventDefault()
      control({ _tag: "toggle" })
    }
    document.addEventListener("keydown", onKey)
    return () => document.removeEventListener("keydown", onKey)
  }, [control])
}

function EditRegion() {
  const canEdit = useCanEdit()
  const panes = useDesktopPanes()
  return (
    <fieldset disabled={!canEdit} className="min-w-0 border-0 p-0 m-0">
      {panes ? (
        <div
          className="grid items-start"
          style={{
            gridTemplateColumns: panes.visible
              ? `minmax(0, 1fr) min(${panes.panes.inspectorWidth}px, calc(100vw - var(--desktop-sidebar-width) - 452px))`
              : "minmax(0, 1fr)"
          }}
        >
          <div className="min-w-0">
            <Outlet />
          </div>
          <div ref={panes.setHost} className="contents" />
        </div>
      ) : (
        <Outlet />
      )}
    </fieldset>
  )
}

export function AppShell() {
  return desktopBuild ? (
    <DesktopPanes>
      <Shell />
    </DesktopPanes>
  ) : (
    <Shell />
  )
}

function Shell() {
  const panes = useDesktopPanes()
  const main = useRef<HTMLElement>(null)
  const sidebarWidth = panes?.panes.sidebar
    ? panes.visible
      ? `min(${panes.panes.sidebarWidth}px, calc(100vw - 715px))`
      : `${panes.panes.sidebarWidth}px`
    : "0px"
  useAtomMount(backgroundSyncAtom)
  const flushPlayback = useAtomSet(flushPlaybackAtom, { mode: "promise" })
  useEffect(() => {
    if (!desktopBuild) return
    window.podlistFlushPlayback = () => flushPlayback()
    return () => {
      delete window.podlistFlushPlayback
    }
  }, [flushPlayback])
  useFocusOnNavigation()
  useReplayJournal()
  useStrayDropGuard()
  useListScrollKeys(main)
  usePlayPauseKey()
  useSearchKey()
  // Toasts sit just above the phone's bottom stack, however tall it is (the Offline strip
  // comes and goes): its height is --bottom-stack.
  const bottomStack = useRef<HTMLDivElement>(null)
  useEffect(() => {
    const stack = bottomStack.current
    if (stack === null) return
    const observer = new ResizeObserver(() =>
      document.documentElement.style.setProperty("--bottom-stack", `${stack.offsetHeight}px`)
    )
    observer.observe(stack)
    return () => observer.disconnect()
  }, [])
  return (
    <div
      className="flex min-h-dvh"
      style={panes ? ({ "--desktop-sidebar-width": sidebarWidth } as CSSProperties) : undefined}
    >
      <a
        href="#main"
        className="fixed top-2 left-2 z-50 -translate-y-20 rounded-lg bg-card px-4 py-2.5 text-row font-semibold shadow focus:translate-y-0"
      >
        Skip to content
      </a>
      {panes ? (
        <DesktopSidebar>
          <Sidebar />
        </DesktopSidebar>
      ) : (
        <ResponsiveSidebar />
      )}
      <main
        ref={main}
        id="main"
        tabIndex={-1}
        className={`min-w-0 flex-1 outline-none ${panes ? "pb-[max(112px,var(--desktop-player,0px))]" : "pb-[calc(11rem+var(--toast-space,0px))] md:pb-[calc(max(112px,var(--desktop-player,0px))+var(--toast-space,0px))]"}`}
      >
        <EpisodeSwipes root={main} />
        <PullToRefresh root={main} />
        {panes && <DesktopPaneToolbar />}
        <VersionNotice />
        <FirstRun />
        {DesktopMainNotices && (
          <Suspense fallback={null}>
            <DesktopMainNotices />
          </Suspense>
        )}
        {desktopBuild && <FeedRefreshStatus />}
        <EditRegion />
      </main>
      {!panes && (
        <div ref={bottomStack} className="fixed inset-x-0 bottom-0 z-10 bg-background md:hidden">
          <SyncIndicator variant="phone" />
          <ResponsiveNowPlaying variant="phone" />
          <BottomTabs />
        </div>
      )}
      <ResponsiveNowPlaying variant="desktop" />
      <MenuBackLayer />
      {desktopBuild && <DesktopMenuControls />}
      <NowPlayingDrawerSlot />
      <PlayQuestion />
      <PlayingNotices />
      <Toasts />
      <UndoShortcut />
      {window.podlistApp?.automation && (
        <Suspense fallback={null}>
          <LazyAutomation />
        </Suspense>
      )}
      <ShortcutsSlot />
      <NewPlaylistSlot />
      <RestoreDialogSlot />
      {DesktopShellOverlays && (
        <Suspense fallback={null}>
          <DesktopShellOverlays />
        </Suspense>
      )}
    </div>
  )
}

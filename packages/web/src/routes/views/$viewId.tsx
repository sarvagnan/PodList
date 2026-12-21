import { useAtomValue } from "@effect/atom-react"
import { createFileRoute, Link } from "@tanstack/react-router"
import { AsyncResult } from "effect/reactivity"
import { SlidersHorizontal } from "lucide-react"
import { useCallback, useEffect, useMemo, useRef, useState } from "react"
import { subscriptionsAtom, viewEpisodesAtom } from "../../app/data.ts"
import { useLibraryReady } from "../../app/hooks.ts"
import { stateAtom } from "../../app/runtime.ts"
import { BulkBar } from "../../components/episodes/BulkBar.tsx"
import { DesktopEpisodeInspector } from "../../components/episodes/DesktopEpisodeInspector.tsx"
import { DetailColumn } from "../../components/episodes/DetailColumn.tsx"
import { EpisodeList } from "../../components/episodes/EpisodeList.tsx"
import {
  EpisodePanelContent,
  focusEpisodeRow
} from "../../components/episodes/EpisodePanelContent.tsx"
import { NextLastTarget } from "../../components/episodes/EpisodeRow.tsx"
import { TargetPanel } from "../../components/episodes/TargetPanel.tsx"
import { PullListContents } from "../../components/library/PullToRefresh.tsx"
import { EmptyState, LoadingRows } from "../../components/lists/ListRow.tsx"
import { ContextualSearch, useEpisodeListSearch } from "../../components/shell/ContextualSearch.tsx"
import { desktopBuild } from "../../components/shell/DesktopPanes.tsx"
import { PageHeader } from "../../components/shell/PageHeader.tsx"
import { useDesktopListSelection } from "../../components/shell/useDesktopListSelection.ts"
import { untouched, useViewActions } from "../../components/views/useViewActions.ts"
import { ViewForm } from "../../components/views/ViewForm.tsx"
import { useListScroll } from "../../lib/listScroll.ts"
import { firstRunDone } from "../../lib/remembered.ts"
import { usePagedItems } from "../../lib/usePagedItems.ts"
import { useMinWidth } from "../../lib/useWide.ts"
import { describeView } from "../../lib/viewSummary.ts"

export const Route = createFileRoute("/views/$viewId")({
  component: ViewDetail,
  // Wide screens show an Episode beside the list; the URL keeps it, and editing, across
  // reloads.
  validateSearch: (search: Record<string, unknown>): { episode?: string; edit?: boolean } => ({
    ...(typeof search.episode === "string" ? { episode: search.episode } : {}),
    ...(search.edit === true || search.edit === "true" ? { edit: true } : {})
  })
})

const emptySet: ReadonlySet<string> = new Set()

function ViewDetail() {
  const { viewId } = Route.useParams()
  const { episode: requestedSelection, edit: editing = false } = Route.useSearch()
  const navigate = Route.useNavigate()
  const wide = useMinWidth("64rem")
  const editorInColumn = wide && !desktopBuild
  const opensFirstView = useMinWidth("44rem")
  const listScroll = useListScroll()
  const { remove, discard } = useViewActions()
  // Desktop bulk selection, kept per View: another View starts with none. Escape clears it.
  const [selection, setSelection] = useState<{
    readonly viewId: string
    readonly ids: ReadonlySet<string>
  }>({ viewId, ids: emptySet })
  const result = useAtomValue(viewEpisodesAtom(viewId))
  const paging = usePagedItems(AsyncResult.getOrElse(result, () => []))
  const search = useEpisodeListSearch(viewId, !editing)
  const episodes = useMemo(
    () => (search.query ? paging.items.filter((e) => search.matches.has(e.id)) : paging.items),
    [paging.items, search.query, search.matches]
  )
  const {
    selected,
    invalid: invalidSelection,
    forget
  } = useDesktopListSelection(
    `view:${viewId}`,
    requestedSelection,
    (episode) =>
      AsyncResult.isSuccess(result) &&
      !AsyncResult.isWaiting(result) &&
      !paging.more &&
      !paging.items.some((item) => item.id === episode)
  )
  useEffect(() => {
    if (invalidSelection) void navigate({ search: {}, replace: true })
  }, [invalidSelection, navigate])
  // Only rows still in the View count: Mark Played can take them out (the bar's count).
  const checked: ReadonlySet<string> = useMemo(() => {
    if (selection.viewId !== viewId || selection.ids.size === 0) return emptySet
    const next = new Set<string>()
    for (const e of episodes) if (selection.ids.has(e.id)) next.add(e.id)
    return next.size === 0 ? emptySet : next
  }, [selection, viewId, episodes])
  const episodesRef = useRef(episodes)
  episodesRef.current = episodes
  // From the latest selection, so ticks made in one keystroke (Shift+↓) build on each other.
  const setChecked = useCallback(
    (update: (current: ReadonlySet<string>) => ReadonlySet<string>) =>
      setSelection((previous) => {
        const current =
          previous.viewId === viewId && previous.ids.size > 0
            ? new Set(episodesRef.current.filter((e) => previous.ids.has(e.id)).map((e) => e.id))
            : emptySet
        return { viewId, ids: update(current) }
      }),
    [viewId]
  )
  const selectedSummary = useMemo(
    () => (selected ? episodes.find((e) => e.id === selected) : undefined),
    [episodes, selected]
  )
  const state = AsyncResult.getOrElse(useAtomValue(stateAtom), () => null)
  const view = state?.views.find((v) => v.id === viewId)
  // A new View left as New View made it (no name, no condition) goes when it's left. Each
  // View is remembered by its id: going to another View renders that one first.
  const seen = useRef(new Map<string, NonNullable<typeof view>>())
  if (view) seen.current.set(view.id, view)
  const drop = useRef(discard)
  drop.current = discard
  useEffect(
    () => () => {
      const left = seen.current.get(viewId)
      // Only once it's really left (not React re-running effects on the same screen).
      const still = window.location.pathname === `/views/${viewId}`
      if (!still && left !== undefined && untouched(left)) void drop.current(left)
    },
    // oxlint-disable-next-line react/exhaustive-effect-dependencies -- The stable ref is read when leaving the View.
    [viewId]
  )
  const ready = useLibraryReady()
  const subscriptionsResult = useAtomValue(subscriptionsAtom)
  const noPodcasts =
    ready &&
    !AsyncResult.isWaiting(subscriptionsResult) &&
    AsyncResult.getOrElse(subscriptionsResult, () => null)?.length === 0

  const open = useCallback(
    (episodeId: string, how?: { readonly replace: boolean }) => {
      if (desktopBuild) setSelection({ viewId, ids: emptySet })
      return navigate({
        search: { episode: episodeId },
        replace: how?.replace ?? desktopBuild,
        ...(desktopBuild ? {} : { resetScroll: false })
      })
    },
    [viewId, navigate]
  )
  const clearSelection = () => {
    forget()
    if (checked.size > 0) setSelection({ viewId, ids: new Set() })
    if (selected) void navigate({ search: {}, replace: true })
  }
  // Closing the panel puts focus back on the row it showed (WKEY-03).
  const closePanel = () => {
    void navigate({ search: {}, resetScroll: false }).then(() => focusEpisodeRow(selected))
  }
  // The button goes away as the editor opens, so focus goes to the editor's heading.
  const startEditing = () => {
    if (desktopBuild) forget()
    void navigate({ search: { edit: true } }).then(() =>
      requestAnimationFrame(() =>
        document
          .querySelector<HTMLElement>(editorInColumn ? "[data-edit-heading]" : "main h1")
          ?.focus({ preventScroll: true })
      )
    )
  }
  const doneEditing = () =>
    void navigate({ search: {} }).then(() =>
      document.querySelector<HTMLElement>("[data-edit-view]")?.focus()
    )
  // Esc, wherever focus is in the View: clears the ticks, then closes the panel or editor.
  const onEscape = useRef(() => {})
  onEscape.current = () => {
    if (desktopBuild) {
      if (editing) doneEditing()
      return
    }
    if (checked.size > 0) setSelection({ viewId, ids: new Set() })
    else if (editing) doneEditing()
    else if (selected) closePanel()
  }
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || event.defaultPrevented) return
      // A dialog or menu takes its own Esc.
      if (document.querySelector('[data-sheet], [role="alertdialog"], [role="menu"]')) return
      onEscape.current()
    }
    document.addEventListener("keydown", onKey)
    return () => document.removeEventListener("keydown", onKey)
  }, [])

  if (state === null) return null
  if (view === undefined) {
    return (
      <>
        <PageHeader title="View not found" back={{ to: "/views", label: "Views" }} />
        {/* Says what's likely, without guessing which, and the way on (COPY-02). */}
        <EmptyState title="There’s no View at this address">
          It may have been deleted, here or on another Device, or the link is wrong.{" "}
          <Link to="/views" className="font-medium text-primary underline underline-offset-2">
            See your Views
          </Link>
        </EmptyState>
      </>
    )
  }
  // Until the catalogue has arrived once, an empty list is still loading, not empty.
  const loading = AsyncResult.isInitial(result) || (!ready && episodes.length === 0)
  const total = search.query ? episodes.length : paging.total
  const count = `${total} ${total === 1 ? "Episode" : "Episodes"}`
  const form = <ViewForm key={view.id} view={view} onDelete={() => void remove(view)} />

  // Phone and narrow windows: the editor is a screen of its own, with a live count.
  if (editing && !editorInColumn) {
    return (
      <>
        <PageHeader
          title="Edit View"
          subtitle={`Matches ${count} now`}
          actions={
            <button
              type="button"
              onClick={doneEditing}
              className="inline-flex h-11 items-center rounded-full bg-primary px-5 text-row font-semibold text-primary-foreground hover:bg-primary/90 active:bg-primary/80"
            >
              Done
            </button>
          }
        />
        <div className="max-w-[704px] px-5 pb-8 md:px-8">{form}</div>
      </>
    )
  }

  return (
    <div
      className={
        desktopBuild
          ? undefined
          : "h-full lg:grid lg:grid-cols-[minmax(0,1fr)_400px] lg:grid-rows-[minmax(0,1fr)] lg:[&>aside]:h-full"
      }
    >
      <div
        key={viewId}
        data-list-scroll={listScroll ? "" : undefined}
        data-pull-to-refresh={checked.size > 0 ? "blocked" : ""}
        className="min-w-0"
      >
        <PageHeader
          title={view.name}
          search={!editing && <ContextualSearch {...search} />}
          stableActions
          back={{ to: "/views", label: "Views" }}
          subtitle={loading ? describeView(view) : `${count} · ${describeView(view)}`}
          notice={false}
          actions={
            checked.size > 0 ? (
              <BulkBar selected={[...checked]} onClear={() => setChecked(() => new Set())} />
            ) : (
              <div className="flex w-max shrink-0 items-center gap-2 md:@container md:w-full md:min-w-[21rem]">
                <NextLastTarget />
                {!editing && (
                  <button
                    type="button"
                    data-edit-view=""
                    onClick={startEditing}
                    className="inline-flex min-h-10 shrink-0 items-center gap-2 rounded-full bg-secondary px-4 text-row font-medium hover:bg-input active:bg-input/70 md:@max-[23rem]:px-2"
                  >
                    <SlidersHorizontal
                      aria-hidden="true"
                      className="size-4 md:@max-[23rem]:hidden"
                    />
                    <span>
                      Edit<span className="max-md:sr-only md:@max-[26rem]:sr-only"> View</span>
                    </span>
                  </button>
                )}
              </div>
            )
          }
        />
        <div data-page-notice="" />
        <PullListContents>
          {search.waiting ? (
            <LoadingRows label="Searching this list" />
          ) : search.query && episodes.length === 0 ? (
            <EmptyState title="No Episodes match your search.">
              Try other words or clear Search.
            </EmptyState>
          ) : !loading &&
            episodes.length === 0 &&
            noPodcasts &&
            !firstRunDone.get() &&
            opensFirstView &&
            state.views[0]?.id === viewId ? (
            // The welcome card above already offers Add podcasts: no second one here.
            <div />
          ) : !loading && episodes.length === 0 && noPodcasts ? (
            // Nothing to match yet: the next step is podcasts, not the View (COPY-03).
            <EmptyState title="Add podcasts to fill your Views">
              Views find Episodes in your Library, which is empty.{" "}
              <Link
                to="/library"
                search={{ add: true }}
                className="font-medium text-primary underline underline-offset-2"
              >
                Add podcasts
              </Link>
            </EmptyState>
          ) : !loading && episodes.length === 0 ? (
            <EmptyState title="No Episodes match this View">
              {editing
                ? "Set a row back to “Any” to widen it."
                : "New Episodes appear here as your podcasts publish them."}
            </EmptyState>
          ) : (
            <EpisodeList
              {...(search.query ? {} : { paging })}
              episodes={episodes}
              label={`${view.name} Episodes`}
              ready={!loading}
              selected={selected}
              onOpen={open}
              checked={checked}
              setChecked={setChecked}
              listScroll={listScroll}
            />
          )}
        </PullListContents>
      </div>
      {/* Beside the list: the editor, the open Episode, or where Next and Last go. */}
      {desktopBuild ? (
        <DesktopEpisodeInspector
          selected={selected}
          episodes={episodes}
          checked={checked}
          clearSelection={clearSelection}
        />
      ) : (
        <DetailColumn
          label={editing ? "Edit View" : selected ? "Episode" : "Up next"}
          openOnNarrow={!!selected}
          onClose={closePanel}
        >
          {editing ? (
            <div className="px-4 pt-2">
              <div className="flex items-center justify-between pb-3">
                <h2
                  tabIndex={-1}
                  data-edit-heading=""
                  className="font-heading text-xl font-semibold outline-none"
                >
                  Edit View
                </h2>
                <button
                  type="button"
                  onClick={doneEditing}
                  className="inline-flex h-10 items-center rounded-full bg-primary px-4 text-row font-semibold text-primary-foreground hover:bg-primary/90 active:bg-primary/80"
                >
                  Done
                </button>
              </div>
              {form}
            </div>
          ) : selected ? (
            <EpisodePanelContent
              episodeId={selected}
              summary={selectedSummary}
              onClose={closePanel}
            />
          ) : (
            <TargetPanel onOpen={open} />
          )}
        </DetailColumn>
      )}
    </div>
  )
}

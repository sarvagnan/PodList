import { useAtomSet, useAtomValue } from "@effect/atom-react"
import { useNavigate } from "@tanstack/react-router"
import { useVirtualizer, useWindowVirtualizer } from "@tanstack/react-virtual"
import { AsyncResult } from "effect/reactivity"
import { useCallback, useLayoutEffect, useRef, useState } from "react"
import type { ViewEpisode } from "../../app/data.ts"
import { nextLastTargetAtom } from "../../app/episodeActions.ts"
import { nextLastPlaylist, useAppStateValue, useCanEdit } from "../../app/hooks.ts"
import { downloadAtom, downloadsAtom } from "../../app/runtime.ts"
import type { EpisodeAction } from "../../lib/episodeActions.ts"
import { listScrollSelector } from "../../lib/listScroll.ts"
import { useRowGrid } from "../../lib/rowGrid.ts"
import { useScrollMemory } from "../../lib/scrollMemory.ts"
import type { usePagedItems } from "../../lib/usePagedItems.ts"
import { useMinWidth } from "../../lib/useWide.ts"
import { useCopyEpisodeLink } from "../feedback/useCopyLink.ts"
import { ListContinuation } from "../lists/ListContinuation.tsx"
import { desktopBuild } from "../shell/DesktopPanes.tsx"
import { EpisodeRow } from "./EpisodeRow.tsx"
import { useEpisodeActions } from "./useEpisodeActions.ts"

/** A row's height at the default font size; rows are measured as they render. */
const rowHeight = 76

/**
 * The Episodes a View or Search matches, as a keyboard grid (lib/rowGrid.ts). Lists can
 * hold thousands of Episodes, so only the rows on screen are rendered. Ticks for bulk
 * actions belong to the page, which shows the bulk bar.
 */
export function EpisodeList({
  episodes,
  paging,
  label,
  ready,
  selected,
  onOpen,
  checked,
  setChecked,
  listScroll = false,
  showPodcast = true
}: {
  readonly episodes: ReadonlyArray<ViewEpisode>
  readonly paging?: ReturnType<typeof usePagedItems<ViewEpisode>>
  readonly label: string
  /** The list has loaded, so a saved scroll position can be restored. */
  readonly ready: boolean
  /** The Episode open beside the list. */
  readonly selected?: string | undefined
  /** Opens an Episode; `replace` when the keyboard moves the open one along the list. */
  readonly onOpen: (episodeId: string, how?: { readonly replace: boolean }) => void
  readonly checked: ReadonlySet<string>
  readonly setChecked: (update: (current: ReadonlySet<string>) => ReadonlySet<string>) => void
  readonly listScroll?: boolean
  /** Off on a podcast's own page, whose title already names it. */
  readonly showPodcast?: boolean
}) {
  const chosen = useAtomValue(nextLastTargetAtom)
  const episodeStates = useAppStateValue((s) => s?.episodeStates)
  const targetId = useAppStateValue((s) => nextLastPlaylist(s, chosen)?.id)
  const targetName = useAppStateValue((s) => nextLastPlaylist(s, chosen)?.name)
  const downloads = AsyncResult.getOrElse(useAtomValue(downloadsAtom), () => undefined)
  const canEdit = useCanEdit()
  const wide = useMinWidth("64rem")
  const navigate = useNavigate()
  const act = useEpisodeActions()
  const runDownload = useAtomSet(downloadAtom)

  // Row handlers use the latest committed list and callbacks. The action hook's
  // callback can change when it confirms a command with a toast.
  const currentList = useRef({ episodes, checked, onOpen, setChecked, act })
  useLayoutEffect(() => {
    currentList.current = { episodes, checked, onOpen, setChecked, act }
  }, [episodes, checked, onOpen, setChecked, act])
  const actOnEpisode = useCallback((action: EpisodeAction) => currentList.current.act(action), [])
  const openEpisode = useCallback(
    (episodeId: string) => {
      if (desktopBuild || wide) currentList.current.onOpen(episodeId)
      else void navigate({ to: "/episodes/$episodeId", params: { episodeId } })
    },
    [navigate, wide]
  )
  const dragEpisodes = useCallback((episodeId: string) => {
    const { episodes, checked } = currentList.current
    return checked.has(episodeId)
      ? episodes.filter((episode) => checked.has(episode.id)).map((episode) => episode.id)
      : [episodeId]
  }, [])

  const listRef = useRef<HTMLDivElement>(null)
  const [scroller, setScroller] = useState<HTMLElement | null>(null)
  const [scrollMargin, setScrollMargin] = useState(0)
  const browserPanel = !desktopBuild && wide
  useLayoutEffect(() => {
    const list = listRef.current
    if (!list) return
    if (desktopBuild) {
      setScrollMargin(list.offsetTop)
      return
    }
    const scroller = list.closest<HTMLElement>(listScrollSelector)
    setScroller(scroller)
    const measure = () => {
      // Layout offsets exclude the temporary translate applied during a pull.
      let top = 0
      for (
        let node: Element | null = list;
        node instanceof HTMLElement && node !== scroller;
        node = node.offsetParent
      )
        top += node.offsetTop
      setScrollMargin(top)
    }
    measure()
    const observer = new ResizeObserver(measure)
    // The title, Getting started card, and other content above the grid can change its offset.
    for (
      let node: Element | null = list;
      node && node !== scroller && node.tagName !== "MAIN";
      node = node.parentElement
    ) {
      for (let before = node.previousElementSibling; before; before = before.previousElementSibling)
        observer.observe(before)
    }
    if (scroller) observer.observe(scroller)
    window.addEventListener("resize", measure)
    return () => {
      observer.disconnect()
      window.removeEventListener("resize", measure)
    }
  }, [listScroll, browserPanel])
  const options = {
    count: episodes.length,
    estimateSize: () => rowHeight,
    overscan: 4,
    scrollMargin
  }
  const pageVirtualizer = useWindowVirtualizer({
    ...options,
    enabled: !listScroll,
    // Start where the page is, not at the top: a list that mounts after Back has restored
    // the scroll must not send it back to 0.
    initialOffset: () => (typeof window === "undefined" ? 0 : window.scrollY)
  })
  const listVirtualizer = useVirtualizer({
    ...options,
    enabled: listScroll,
    getScrollElement: () => scroller,
    initialOffset: () => scroller?.scrollTop ?? 0
  })
  const virtualizer = listScroll ? listVirtualizer : pageVirtualizer
  useScrollMemory(ready, listScroll ? scroller : window)
  const copyLink = useCopyEpisodeLink()
  const grid = useRowGrid(listRef, {
    count: episodes.length,
    scrollToIndex: (index) => virtualizer.scrollToIndex(index, { align: "auto" }),
    titleAt: (index) => episodes[index]?.title ?? "",
    onSelectAll: () => setChecked(() => new Set(episodes.map((e) => e.id))),
    onCopy: (index) => {
      const id = episodes[index]?.id
      const selection = episodes
        .filter((episode) => checked.has(episode.id))
        .map((episode) => episode.id)
      if (selection.length > 0) void copyLink(selection)
      else if (id !== undefined) void copyLink(id)
    },
    // With an Episode open beside the list, the arrows carry it along (LIST-07).
    onRowMove: (index, extending) => {
      if (desktopBuild && extending) return
      const id = episodes[index]?.id
      if ((desktopBuild || selected !== undefined) && id !== undefined && id !== selected)
        onOpen(id, { replace: true })
    }
  })
  // Shift-click ticks the range from the last row ticked or unticked.
  const lastTicked = useRef<number | null>(null)
  const tick = useCallback((episodeId: string, on: boolean, range: boolean) => {
    const { episodes, setChecked } = currentList.current
    const index = episodes.findIndex((episode) => episode.id === episodeId)
    if (index < 0) return
    const from = range && lastTicked.current !== null ? lastTicked.current : index
    lastTicked.current = index
    setChecked((current) => {
      const next = new Set(current)
      for (let i = Math.min(from, index); i <= Math.max(from, index); i++) {
        const id = episodes[i]?.id
        if (id === undefined) continue
        if (on) next.add(id)
        else next.delete(id)
      }
      return next
    })
  }, [])
  return (
    <>
      {/* oxlint-disable-next-line jsx-a11y/interactive-supports-focus -- The virtualized grid gives focus to its cells. */}
      <div
        ref={listRef}
        data-episode-swipe-disabled={checked.size > 0 ? "" : undefined}
        role="grid"
        aria-label={label}
        aria-rowcount={paging?.total ?? episodes.length}
        aria-multiselectable="true"
        onKeyDown={grid.onKeyDown}
        onFocus={grid.onFocus}
        onBlur={grid.onBlur}
        className="relative mx-3 md:mx-6"
        style={{ height: virtualizer.getTotalSize() }}
      >
        {virtualizer.getVirtualItems().map((item) => {
          const episode = episodes[item.index]
          if (episode === undefined) return null
          const episodeState = episodeStates?.[episode.id]
          const ticked = checked.has(episode.id)
          const opened = episode.id === selected
          const beforeSelected = selected !== undefined && episodes[item.index + 1]?.id === selected
          return (
            <div
              key={episode.id}
              ref={virtualizer.measureElement}
              // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- A row of the virtualized grid above.
              role="row"
              data-index={item.index}
              data-row={item.index}
              data-before-selected={beforeSelected ? "" : undefined}
              aria-rowindex={item.index + 1}
              aria-selected={ticked || (desktopBuild && checked.size === 0 && opened)}
              aria-current={opened ? "true" : undefined}
              className="absolute inset-x-0 top-0 [contain:layout_style]"
              style={{
                transform: `translateY(${item.start - virtualizer.options.scrollMargin}px)`
              }}
            >
              <EpisodeRow
                {...episode}
                starred={episodeState?.starred ?? episode.starred}
                played={episodeState ? episodeState.played != null : episode.played}
                downloadStatus={downloads?.get(episode.id)}
                targetId={targetId}
                targetName={targetName}
                canEdit={canEdit}
                wide={wide}
                act={actOnEpisode}
                runDownload={runDownload}
                dragEpisodes={dragEpisodes}
                checked={ticked}
                onCheck={tick}
                selected={opened}
                onOpen={openEpisode}
                showPodcast={showPodcast}
              />
            </div>
          )
        })}
      </div>
      {paging && <ListContinuation {...paging} root={listScroll ? scroller : null} />}
    </>
  )
}

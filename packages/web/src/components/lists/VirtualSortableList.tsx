import {
  defaultRangeExtractor,
  useVirtualizer,
  useWindowVirtualizer,
  type VirtualItem
} from "@tanstack/react-virtual"
import {
  type ComponentProps,
  memo,
  type ReactNode,
  type Ref,
  type RefObject,
  useCallback,
  useEffect,
  useImperativeHandle,
  useLayoutEffect,
  useMemo,
  useRef,
  useState
} from "react"
import { SortableList } from "./SortableRow.tsx"
import { KeyboardReorderContext, useKeyboardReorder } from "./useKeyboardReorder.ts"

export interface EntryScroller {
  readonly scrollToIndex: (index: number) => void
}

type GridProps = Pick<ComponentProps<"div">, "onKeyDown" | "onFocus" | "onBlur"> & {
  readonly ref: RefObject<HTMLDivElement | null>
  readonly role: "grid"
  readonly "aria-label": string
  readonly "aria-rowcount": number
}

// Measuring and scrolling must not rebuild every row’s menus and tooltips.
const EntryContent = memo(
  function EntryContent({
    id,
    index,
    render
  }: {
    readonly id: string
    readonly index: number
    readonly render: (id: string, index: number) => ReactNode
    readonly version: ReadonlyArray<unknown>
  }) {
    return render(id, index)
  },
  (before, after) =>
    before.id === after.id &&
    before.index === after.index &&
    before.version.length === after.version.length &&
    before.version.every((value, i) => Object.is(value, after.version[i]))
)

/** Keep dragged and focused Entries mounted as the viewport moves (pod-b90, KEY-04). */
export function VirtualSortableList({
  ids: savedIds,
  memoryKey,
  rowVersion,
  label,
  onMove,
  children,
  scroller,
  grid,
  drawer = false
}: {
  readonly ids: ReadonlyArray<string>
  readonly memoryKey: string
  /** Values read by the row and its commands: unrelated Position reports stay cheap. */
  readonly rowVersion: (id: string, index: number) => ReadonlyArray<unknown>
  readonly label: (id: string) => string
  readonly onMove: (id: string, after: string | null) => void
  readonly children: (id: string, index: number) => ReactNode
  readonly scroller?: Ref<EntryScroller>
  readonly grid?: GridProps
  readonly drawer?: boolean
}) {
  const keyboard = useKeyboardReorder({ ids: savedIds, label, onMove, enabled: !drawer })
  const ids = keyboard.ids
  const savedIndexById = useMemo(() => {
    const map = new Map<string, number>()
    for (let i = 0; i < savedIds.length; i++) map.set(savedIds[i]!, i)
    return map
  }, [savedIds])
  const indexById = useMemo(() => {
    if (ids === savedIds) return savedIndexById
    const map = new Map<string, number>()
    for (let i = 0; i < ids.length; i++) map.set(ids[i]!, i)
    return map
  }, [ids, savedIds, savedIndexById])
  const root = useRef<HTMLDivElement>(null)
  const storageKey = () =>
    `podlist:entry-sizes:${drawer ? "drawer" : "page"}:${memoryKey}:${window.innerWidth}`
  const [initialMeasurementsCache] = useState<VirtualItem[]>(() => {
    try {
      return JSON.parse(sessionStorage.getItem(storageKey()) ?? "[]")
    } catch {
      return []
    }
  })
  const [margin, setMargin] = useState(0)
  const marginRef = useRef(margin)
  marginRef.current = margin
  const measureRef = useRef<() => number>(() => marginRef.current)
  const [dragged, setDragged] = useState<string | null>(null)
  const [focused, setFocused] = useState<string | null>(null)
  const scrollElement = () => root.current?.closest<HTMLElement>("[data-drawer-scroll]") ?? null
  useLayoutEffect(() => {
    const element = root.current
    if (!element) return
    const scroll = drawer ? element.closest<HTMLElement>("[data-drawer-scroll]") : null
    const stop: HTMLElement | null = scroll ?? document.body
    const update = () => {
      const next =
        drawer && scroll
          ? element.getBoundingClientRect().top -
            scroll.getBoundingClientRect().top +
            scroll.scrollTop
          : element.getBoundingClientRect().top + window.scrollY
      if (Math.abs(marginRef.current - next) >= 0.5) {
        marginRef.current = next
        setMargin(next)
      }
      return next
    }
    measureRef.current = update
    update()
    // Virtual row measurements change parentElement's height on every scroll frame.
    // Observe the container parent's width (header reflow) and all preceding siblings
    // up to the scroll container (e.g. dynamic Chapters arriving above Up Next) plus
    // direct-child additions/removals along that ancestor chain, avoiding scroll reflows.
    const parent = element.parentElement ?? element
    let lastWidth = -1
    const siblingHeights = new Map<Element, number>()
    const resizeObserver = new ResizeObserver((entries) => {
      let shouldUpdate = false
      for (const entry of entries) {
        if (entry.target === parent) {
          const width = entry.contentRect.width
          if (lastWidth < 0) {
            lastWidth = width
            continue
          }
          if (lastWidth !== width) {
            lastWidth = width
            shouldUpdate = true
          }
          continue
        }
        const height = entry.contentRect.height
        const prevHeight = siblingHeights.get(entry.target)
        if (prevHeight === undefined) {
          siblingHeights.set(entry.target, height)
          continue
        }
        if (prevHeight !== height) {
          siblingHeights.set(entry.target, height)
          shouldUpdate = true
        }
      }
      if (shouldUpdate) update()
    })
    const observedSiblings = new Set<Element>()
    const syncPrecedingSiblings = () => {
      const currentSiblings = new Set<Element>()
      let node: HTMLElement | null = element
      while (node !== null && node !== stop) {
        let prev = node.previousElementSibling
        while (prev !== null) {
          currentSiblings.add(prev)
          prev = prev.previousElementSibling
        }
        node = node.parentElement
      }
      for (const el of observedSiblings) {
        if (!currentSiblings.has(el)) {
          resizeObserver.unobserve(el)
          observedSiblings.delete(el)
          siblingHeights.delete(el)
        }
      }
      for (const el of currentSiblings) {
        if (!observedSiblings.has(el)) {
          observedSiblings.add(el)
          resizeObserver.observe(el)
        }
      }
    }
    resizeObserver.observe(parent)
    syncPrecedingSiblings()
    const mutationObserver = new MutationObserver(() => {
      syncPrecedingSiblings()
      update()
    })
    let ancestor: HTMLElement | null = element.parentElement
    while (ancestor !== null) {
      mutationObserver.observe(ancestor, { childList: true })
      if (ancestor === stop) break
      ancestor = ancestor.parentElement
    }
    return () => {
      resizeObserver.disconnect()
      mutationObserver.disconnect()
    }
  }, [drawer])
  const refreshMargin = useCallback(() => measureRef.current(), [])
  const options = {
    count: ids.length,
    initialMeasurementsCache,
    estimateSize: () => (drawer ? 72 : 88),
    getItemKey: (index: number) => ids[index] ?? index,
    overscan: 2,
    directDomUpdates: true,
    useFlushSync: false,
    // ResizeObserver supplies real wrapped heights without forcing layout for each
    // newly mounted row; the estimate lasts only until its first observation.
    measureElement: (
      element: Element,
      entry: ResizeObserverEntry | undefined,
      instance: { readonly itemSizeCache: { readonly get: (key: string) => number | undefined } }
    ) =>
      entry?.borderBoxSize[0]?.blockSize ??
      entry?.contentRect.height ??
      instance.itemSizeCache.get(element.getAttribute("data-entry-id") ?? "") ??
      (drawer ? 72 : 88),
    scrollMargin: margin,
    rangeExtractor: (range: Parameters<typeof defaultRangeExtractor>[0]) => {
      const base = defaultRangeExtractor(range)
      if (dragged === null && keyboard.active === null && focused === null) return base
      const indexes = new Set(base)
      for (const id of [dragged, keyboard.active, focused]) {
        const index = id === null ? -1 : (indexById.get(id) ?? -1)
        if (index >= 0) indexes.add(index)
      }
      return indexes.size === base.length ? base : [...indexes].sort((a, b) => a - b)
    }
  }
  const windowList = useWindowVirtualizer({
    ...options,
    enabled: !drawer,
    initialOffset: () => window.scrollY
  })
  const drawerList = useVirtualizer({
    ...options,
    enabled: drawer,
    getScrollElement: scrollElement
  })
  const list = drawer ? drawerList : windowList
  const syncScrollMarginRef = useRef(() => {})
  syncScrollMarginRef.current = () => {
    const nextMargin = refreshMargin()
    if (drawer) drawerList.setOptions({ ...drawerList.options, scrollMargin: nextMargin })
    else windowList.setOptions({ ...windowList.options, scrollMargin: nextMargin })
  }
  useLayoutEffect(() => {
    if (keyboard.active !== null) {
      const idx = indexById.get(keyboard.active)
      if (idx !== undefined) {
        syncScrollMarginRef.current()
        list.scrollToIndex(idx, { align: "auto" })
      }
    }
  }, [indexById, keyboard.active, list])
  const listRef = useRef(list)
  listRef.current = list
  useEffect(() => {
    // Pixel restoration needs the same measured heights, including after a reload.
    const save = () => {
      try {
        const snapshot = listRef.current.takeSnapshot()
        if (snapshot.length === 0) return
        sessionStorage.setItem(
          `podlist:entry-sizes:${drawer ? "drawer" : "page"}:${memoryKey}:${window.innerWidth}`,
          JSON.stringify(snapshot)
        )
      } catch {
        /* Storage may be full. */
      }
    }
    window.addEventListener("pagehide", save)
    return () => {
      save()
      window.removeEventListener("pagehide", save)
    }
  }, [memoryKey, drawer])
  useImperativeHandle(scroller, () => ({
    scrollToIndex: (index) => {
      syncScrollMarginRef.current()
      list.scrollToIndex(index, { align: "auto" })
    }
  }))
  const { ref: gridRef, ...gridProps } = grid ?? {}
  return (
    <KeyboardReorderContext value={drawer ? null : keyboard.handle}>
      {!drawer && (
        <>
          <span id={keyboard.instructions} className="sr-only">
            To move this Entry, press Space, then the up and down arrows, then Space to drop it, or
            Escape to cancel.
          </span>
          {/* oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- Keep the live region on its existing layout wrapper. */}
          <div role="status" aria-live="assertive" aria-atomic="true" className="sr-only">
            {keyboard.announcement}
          </div>
        </>
      )}
      {/* The grid owns only rows. The reorder instructions and live regions sit beside it. */}
      <SortableList ids={ids} label={label} onMove={onMove} onDragChange={setDragged}>
        <div
          {...gridProps}
          ref={(element) => {
            root.current = element
            if (gridRef) gridRef.current = element
            list.containerRef(element)
          }}
          className="relative"
          style={{ height: list.getTotalSize() }}
          onFocusCapture={(event) =>
            setFocused(
              (event.target as HTMLElement).closest<HTMLElement>("[data-entry-id]")?.dataset
                .entryId ?? null
            )
          }
          // Portaled menus temporarily take focus: keep their Entry until focus returns.
          onContextMenuCapture={(event) =>
            setFocused(
              (event.target as HTMLElement).closest<HTMLElement>("[data-entry-id]")?.dataset
                .entryId ?? null
            )
          }
        >
          {list.getVirtualItems().map((item) => {
            const id = ids[item.index]
            if (!id) return null
            return (
              <div
                key={id}
                ref={list.measureElement}
                role={grid ? "presentation" : undefined}
                data-index={item.index}
                data-entry-id={id}
                className="absolute inset-x-0 top-0 [contain:layout_style]"
                style={{ transform: `translateY(${item.start - margin}px)` }}
              >
                <EntryContent
                  id={id}
                  index={item.index}
                  render={children}
                  version={rowVersion(id, savedIndexById.get(id) ?? -1)}
                />
              </div>
            )
          })}
        </div>
      </SortableList>
    </KeyboardReorderContext>
  )
}

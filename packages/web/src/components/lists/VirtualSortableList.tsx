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
  const [dragged, setDragged] = useState<string | null>(null)
  const [focused, setFocused] = useState<string | null>(null)
  const scrollElement = () => root.current?.closest<HTMLElement>("[data-drawer-scroll]") ?? null
  useLayoutEffect(() => {
    const element = root.current
    if (!element) return
    const update = () => {
      const scroll = element.closest<HTMLElement>("[data-drawer-scroll]")
      const next =
        drawer && scroll
          ? element.getBoundingClientRect().top -
            scroll.getBoundingClientRect().top +
            scroll.scrollTop
          : element.getBoundingClientRect().top + window.scrollY
      setMargin((prev) => (Math.abs(prev - next) < 0.5 ? prev : next))
    }
    update()
    // Virtual row measurements change parentElement's height on every scroll frame.
    // Only re-measure margin when the container width changes (header reflow) or a
    // preceding sibling changes height, avoiding forced reflows during scroll.
    const parent = element.parentElement ?? element
    const sibling = element.previousElementSibling
    let lastWidth = -1
    let lastSiblingHeight = -1
    const observer = new ResizeObserver((entries) => {
      let shouldUpdate = false
      for (const entry of entries) {
        if (entry.target === sibling) {
          const height = entry.contentRect.height
          if (lastSiblingHeight < 0) {
            lastSiblingHeight = height
            continue
          }
          if (lastSiblingHeight !== height) {
            lastSiblingHeight = height
            shouldUpdate = true
          }
          continue
        }
        const width = entry.contentRect.width
        if (lastWidth < 0) {
          lastWidth = width
          continue
        }
        if (lastWidth !== width) {
          lastWidth = width
          shouldUpdate = true
        }
      }
      if (shouldUpdate) update()
    })
    observer.observe(parent)
    if (sibling !== null) observer.observe(sibling)
    return () => observer.disconnect()
  }, [drawer])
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
  useLayoutEffect(() => {
    if (keyboard.active !== null) {
      const idx = indexById.get(keyboard.active)
      if (idx !== undefined) list.scrollToIndex(idx, { align: "auto" })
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
    scrollToIndex: (index) => list.scrollToIndex(index, { align: "auto" })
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

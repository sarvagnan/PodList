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

export interface VirtualSortableListProps {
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
}

interface StoredVirtualSnapshot {
  readonly containerWidth: number | null
  readonly items: VirtualItem[]
}

const snapshotCache = new Map<string, StoredVirtualSnapshot>()
const marginCache = new Map<string, number>()

const widthBucket = (width: number) => Math.max(0, Math.round(width))

const makeListScopeKey = (drawer: boolean, memoryKey: string) =>
  `${drawer ? "drawer" : "page"}:${memoryKey}`

const makeStorageKey = (drawer: boolean, memoryKey: string, viewportWidth = window.innerWidth) =>
  `podlist:entry-sizes:${makeListScopeKey(drawer, memoryKey)}:${widthBucket(viewportWidth)}`

const readInitialSnapshot = (key: string): StoredVirtualSnapshot => {
  const inMemory = snapshotCache.get(key)
  if (inMemory !== undefined) return inMemory
  try {
    const raw = sessionStorage.getItem(key)
    if (!raw) return { containerWidth: null, items: [] }
    const parsed = JSON.parse(raw) as StoredVirtualSnapshot | VirtualItem[]
    const normalized: StoredVirtualSnapshot = Array.isArray(parsed)
      ? { containerWidth: null, items: parsed }
      : {
          containerWidth: typeof parsed?.containerWidth === "number" ? parsed.containerWidth : null,
          items: Array.isArray(parsed?.items) ? parsed.items : []
        }
    snapshotCache.set(key, normalized)
    return normalized
  } catch {
    return { containerWidth: null, items: [] }
  }
}

const writeSnapshot = (
  key: string,
  items: VirtualItem[],
  containerWidth: number | null,
  deferStorage: boolean
) => {
  if (items.length === 0) return
  const snapshot: StoredVirtualSnapshot = { containerWidth, items }
  if (snapshotCache.size >= 16 && !snapshotCache.has(key)) {
    const oldest = snapshotCache.keys().next().value
    if (oldest !== undefined) snapshotCache.delete(oldest)
  }
  snapshotCache.set(key, snapshot)
  const persist = () => {
    try {
      sessionStorage.setItem(key, JSON.stringify(snapshot))
    } catch {
      /* Storage may be full. */
    }
  }
  if (deferStorage) setTimeout(persist, 0)
  else persist()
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

function useMeasuredMargin(
  root: RefObject<HTMLDivElement | null>,
  drawer: boolean,
  memoryKey: string,
  containerWidthRef: RefObject<number | null>,
  onWidthChange: () => void,
  savedContainerWidth: number | null
) {
  const [margin, setMargin] = useState(
    () => marginCache.get(makeStorageKey(drawer, memoryKey)) ?? 0
  )
  const marginRef = useRef(margin)
  marginRef.current = margin
  const measureRef = useRef<() => number>(() => marginRef.current)
  const onWidthChangeRef = useRef(onWidthChange)
  onWidthChangeRef.current = onWidthChange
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
      const key = makeStorageKey(drawer, memoryKey)
      if (marginCache.size >= 32 && !marginCache.has(key)) {
        const oldest = marginCache.keys().next().value
        if (oldest !== undefined) marginCache.delete(oldest)
      }
      marginCache.set(key, next)
      if (Math.abs(marginRef.current - next) >= 0.5) {
        marginRef.current = next
        setMargin(next)
      }
      return next
    }
    measureRef.current = update
    update()
    // Virtual row measurements change parentElement's height on every scroll frame.
    // Observe the container parent's width (header reflow + measurement invalidation) and
    // all preceding siblings up to the scroll container (e.g. dynamic Chapters arriving above
    // Up Next) plus direct-child additions/removals along that ancestor chain.
    const parent = element.parentElement ?? element
    let lastWidth = -1
    const siblingHeights = new Map<Element, number>()
    const resizeObserver = new ResizeObserver((entries) => {
      let shouldUpdate = false
      for (const entry of entries) {
        if (entry.target === parent) {
          const width = widthBucket(entry.contentRect.width)
          if (width <= 0) continue
          if (lastWidth < 0) {
            lastWidth = width
            containerWidthRef.current = width
            if (savedContainerWidth !== null && Math.abs(width - savedContainerWidth) >= 2) {
              onWidthChangeRef.current()
              shouldUpdate = true
            }
            continue
          }
          if (lastWidth !== width) {
            lastWidth = width
            containerWidthRef.current = width
            onWidthChangeRef.current()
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
  }, [root, drawer, memoryKey, containerWidthRef, savedContainerWidth])
  const refreshMargin = useCallback(() => measureRef.current(), [])
  return { margin, refreshMargin }
}

type AnyVirtualList =
  | ReturnType<typeof useWindowVirtualizer<Element>>
  | ReturnType<typeof useVirtualizer<HTMLElement, Element>>

function usePersistVirtualSnapshot(
  list: AnyVirtualList,
  memoryKey: string,
  drawer: boolean,
  containerWidthRef: RefObject<number | null>
) {
  const listRef = useRef(list)
  listRef.current = list
  useEffect(() => {
    const save = (deferStorage: boolean) =>
      writeSnapshot(
        makeStorageKey(drawer, memoryKey, window.innerWidth),
        listRef.current.takeSnapshot(),
        containerWidthRef.current,
        deferStorage
      )
    const onPageHide = () => save(false)
    window.addEventListener("pagehide", onPageHide)
    return () => {
      save(true)
      window.removeEventListener("pagehide", onPageHide)
    }
  }, [memoryKey, drawer, containerWidthRef])
}

const makeMeasureElement =
  (drawer: boolean) =>
  (
    element: Element,
    entry: ResizeObserverEntry | undefined,
    instance: { readonly itemSizeCache: { readonly get: (key: string) => number | undefined } }
  ) =>
    entry?.borderBoxSize[0]?.blockSize ??
    entry?.contentRect.height ??
    instance.itemSizeCache.get(element.getAttribute("data-entry-id") ?? "") ??
    (drawer ? 72 : 88)

const measureWindowElement = makeMeasureElement(false)
const measureDrawerElement = makeMeasureElement(true)

function VirtualListBody({
  ids,
  savedIndexById,
  list,
  margin,
  root,
  grid,
  label,
  onMove,
  rowVersion,
  children,
  setDragged,
  setFocused
}: {
  readonly ids: ReadonlyArray<string>
  readonly savedIndexById: ReadonlyMap<string, number>
  readonly list: AnyVirtualList
  readonly margin: number
  readonly root: RefObject<HTMLDivElement | null>
  readonly grid?: GridProps | undefined
  readonly label: (id: string) => string
  readonly onMove: (id: string, after: string | null) => void
  readonly rowVersion: (id: string, index: number) => ReadonlyArray<unknown>
  readonly children: (id: string, index: number) => ReactNode
  readonly setDragged: (id: string | null) => void
  readonly setFocused: (id: string | null) => void
}) {
  const { ref: gridRef, ...gridProps } = grid ?? {}
  return (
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
  )
}

function WindowVirtualSortableList({
  ids: savedIds,
  memoryKey,
  rowVersion,
  label,
  onMove,
  children,
  scroller,
  grid
}: Omit<VirtualSortableListProps, "drawer">) {
  const keyboard = useKeyboardReorder({ ids: savedIds, label, onMove, enabled: true })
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
  const containerWidthRef = useRef<number | null>(null)
  const [initialSnapshot] = useState<StoredVirtualSnapshot>(() =>
    readInitialSnapshot(makeStorageKey(false, memoryKey))
  )
  const listRef = useRef<AnyVirtualList | null>(null)
  const onWidthChange = useCallback(() => {
    listRef.current?.measure()
  }, [])
  const { margin, refreshMargin } = useMeasuredMargin(
    root,
    false,
    memoryKey,
    containerWidthRef,
    onWidthChange,
    initialSnapshot.containerWidth
  )
  const [dragged, setDragged] = useState<string | null>(null)
  const [focused, setFocused] = useState<string | null>(null)
  const list = useWindowVirtualizer({
    count: ids.length,
    initialMeasurementsCache: initialSnapshot.items,
    estimateSize: () => 88,
    getItemKey: (index: number) => ids[index] ?? index,
    overscan: 2,
    directDomUpdates: true,
    useFlushSync: false,
    measureElement: measureWindowElement,
    scrollMargin: margin,
    initialOffset: () => window.scrollY,
    rangeExtractor: (range) => {
      const base = defaultRangeExtractor(range)
      if (dragged === null && keyboard.active === null && focused === null) return base
      const indexes = new Set(base)
      for (const id of [dragged, keyboard.active, focused]) {
        const index = id === null ? -1 : (indexById.get(id) ?? -1)
        if (index >= 0) indexes.add(index)
      }
      return indexes.size === base.length ? base : [...indexes].sort((a, b) => a - b)
    }
  })
  listRef.current = list
  useLayoutEffect(() => {
    if (keyboard.active !== null) {
      const idx = indexById.get(keyboard.active)
      if (idx !== undefined) {
        list.setOptions({ ...list.options, scrollMargin: refreshMargin() })
        list.scrollToIndex(idx, { align: "auto" })
      }
    }
  }, [indexById, keyboard.active, list, refreshMargin])
  usePersistVirtualSnapshot(list, memoryKey, false, containerWidthRef)
  useImperativeHandle(scroller, () => ({
    scrollToIndex: (index) => {
      list.setOptions({ ...list.options, scrollMargin: refreshMargin() })
      list.scrollToIndex(index, { align: "auto" })
    }
  }))
  return (
    <KeyboardReorderContext value={keyboard.handle}>
      <span id={keyboard.instructions} className="sr-only">
        To move this Entry, press Space, then the up and down arrows, then Space to drop it, or
        Escape to cancel.
      </span>
      {/* oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- Keep the live region on its existing layout wrapper. */}
      <div role="status" aria-live="assertive" aria-atomic="true" className="sr-only">
        {keyboard.announcement}
      </div>
      {/* The grid owns only rows. The reorder instructions and live regions sit beside it. */}
      <VirtualListBody
        ids={ids}
        savedIndexById={savedIndexById}
        list={list}
        margin={margin}
        root={root}
        grid={grid}
        label={label}
        onMove={onMove}
        rowVersion={rowVersion}
        setDragged={setDragged}
        setFocused={setFocused}
      >
        {children}
      </VirtualListBody>
    </KeyboardReorderContext>
  )
}

function DrawerVirtualSortableList({
  ids,
  memoryKey,
  rowVersion,
  label,
  onMove,
  children,
  scroller,
  grid
}: Omit<VirtualSortableListProps, "drawer">) {
  const indexById = useMemo(() => {
    const map = new Map<string, number>()
    for (let i = 0; i < ids.length; i++) map.set(ids[i]!, i)
    return map
  }, [ids])
  const root = useRef<HTMLDivElement>(null)
  const containerWidthRef = useRef<number | null>(null)
  const [initialSnapshot] = useState<StoredVirtualSnapshot>(() =>
    readInitialSnapshot(makeStorageKey(true, memoryKey))
  )
  const listRef = useRef<AnyVirtualList | null>(null)
  const onWidthChange = useCallback(() => {
    listRef.current?.measure()
  }, [])
  const { margin, refreshMargin } = useMeasuredMargin(
    root,
    true,
    memoryKey,
    containerWidthRef,
    onWidthChange,
    initialSnapshot.containerWidth
  )
  const [dragged, setDragged] = useState<string | null>(null)
  const [focused, setFocused] = useState<string | null>(null)
  const list = useVirtualizer({
    count: ids.length,
    initialMeasurementsCache: initialSnapshot.items,
    estimateSize: () => 72,
    getItemKey: (index: number) => ids[index] ?? index,
    overscan: 2,
    directDomUpdates: true,
    useFlushSync: false,
    measureElement: measureDrawerElement,
    scrollMargin: margin,
    getScrollElement: () => root.current?.closest<HTMLElement>("[data-drawer-scroll]") ?? null,
    rangeExtractor: (range) => {
      const base = defaultRangeExtractor(range)
      if (dragged === null && focused === null) return base
      const indexes = new Set(base)
      for (const id of [dragged, focused]) {
        const index = id === null ? -1 : (indexById.get(id) ?? -1)
        if (index >= 0) indexes.add(index)
      }
      return indexes.size === base.length ? base : [...indexes].sort((a, b) => a - b)
    }
  })
  listRef.current = list
  usePersistVirtualSnapshot(list, memoryKey, true, containerWidthRef)
  useImperativeHandle(scroller, () => ({
    scrollToIndex: (index) => {
      list.setOptions({ ...list.options, scrollMargin: refreshMargin() })
      list.scrollToIndex(index, { align: "auto" })
    }
  }))
  return (
    <KeyboardReorderContext value={null}>
      <VirtualListBody
        ids={ids}
        savedIndexById={indexById}
        list={list}
        margin={margin}
        root={root}
        grid={grid}
        label={label}
        onMove={onMove}
        rowVersion={rowVersion}
        setDragged={setDragged}
        setFocused={setFocused}
      >
        {children}
      </VirtualListBody>
    </KeyboardReorderContext>
  )
}

/** Keep dragged and focused Entries mounted as the viewport moves (pod-b90, KEY-04). */
export function VirtualSortableList({ drawer = false, ...props }: VirtualSortableListProps) {
  return drawer ? (
    <DrawerVirtualSortableList {...props} />
  ) : (
    <WindowVirtualSortableList {...props} />
  )
}

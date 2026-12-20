import { useAtomValue } from "@effect/atom-react"
import { Mentions } from "@podlist/domain"
import { AsyncResult } from "effect/reactivity"
import { Search, X } from "lucide-react"
import { useCallback, useDeferredValue, useEffect, useRef, useState } from "react"
import { localClient } from "#client"
import { contextualEpisodesAtom } from "../../app/data.ts"
import { getCoreWasm } from "../../platform/CoreWasm.ts"
import { desktopBuild } from "./DesktopPanes.tsx"

const foldCacheLimit = 4096
const foldCache = new Map<string, string>()

const foldCached = (value: string): string => {
  if (!value) return ""
  const cached = foldCache.get(value)
  if (cached !== undefined) return cached
  const folded = getCoreWasm()?.foldMentions(value) ?? Mentions.fold(value)
  if (foldCache.size >= foldCacheLimit) foldCache.clear()
  foldCache.set(value, folded)
  return folded
}

const alwaysMatch = () => true

export function listTextMatcher(query: string) {
  const trimmed = query.trim()
  if (!trimmed) return alwaysMatch
  const words = trimmed.split(/\s+/).map(foldCached)
  if (words.length === 1) {
    const word = words[0]!
    return (fields: ReadonlyArray<string>) => {
      for (let i = 0; i < fields.length; i++) {
        if (foldCached(fields[i]!).includes(word)) return true
      }
      return false
    }
  }
  return (fields: ReadonlyArray<string>) => {
    const first = words[0]!
    let firstMatched = false
    for (let i = 0; i < fields.length; i++) {
      if (foldCached(fields[i]!).includes(first)) {
        firstMatched = true
        break
      }
    }
    if (!firstMatched) return false
    for (let w = 1; w < words.length; w++) {
      const word = words[w]!
      let matched = false
      for (let i = 0; i < fields.length; i++) {
        if (foldCached(fields[i]!).includes(word)) {
          matched = true
          break
        }
      }
      if (!matched) return false
    }
    return true
  }
}

export function useListSearch(key: string, enabled = true) {
  const [saved, setSaved] = useState({ key, value: "" })
  const setText = useCallback((value: string) => setSaved({ key, value }), [key])
  return {
    text: desktopBuild && enabled && saved.key === key ? saved.value : "",
    setText
  }
}

export function useEpisodeListSearch(key: string, enabled = true) {
  const search = useListSearch(key, enabled)
  const query = search.text.trim()
  const [debounced, setDebounced] = useState(query)
  useEffect(() => {
    if (localClient || query === "") {
      setDebounced(query)
      return
    }
    const timer = setTimeout(() => setDebounced(query), 250)
    return () => clearTimeout(timer)
  }, [query])
  const activeQuery = localClient || query === "" ? query : debounced
  const deferredQuery = useDeferredValue(activeQuery)
  const result = useAtomValue(contextualEpisodesAtom(deferredQuery))
  return {
    ...search,
    query,
    waiting:
      Boolean(query) &&
      (deferredQuery !== query || AsyncResult.isInitial(result) || AsyncResult.isWaiting(result)),
    matches: AsyncResult.getOrElse(result, () => new Set<string>())
  }
}

export function ContextualSearch({
  scope = "This list",
  text,
  setText
}: {
  readonly scope?: "This list" | "Episodes"
  readonly text: string
  readonly setText: (text: string) => void
}) {
  const input = useRef<HTMLInputElement>(null)
  if (!desktopBuild) return null
  const clear = () => {
    setText("")
    input.current?.focus()
  }
  return (
    <div className="flex h-10 w-60 min-w-40 shrink-0 items-center gap-2 rounded-lg border border-field bg-card px-2 focus-within:ring-2 focus-within:ring-primary">
      <Search aria-hidden="true" className="size-4 shrink-0 text-muted-foreground" />
      <span aria-hidden="true" className="shrink-0 border-r pr-2 text-small text-muted-foreground">
        {scope}
      </span>
      <input
        ref={input}
        type="search"
        data-context-search=""
        aria-label={scope === "Episodes" ? "Search Episodes" : "Search this list"}
        placeholder="Search"
        value={text}
        onChange={(event) => setText(event.currentTarget.value)}
        onKeyDown={(event) => {
          if (event.key !== "Escape" || !text) return
          event.preventDefault()
          event.stopPropagation()
          clear()
        }}
        className="w-full min-w-0 outline-none [&::-webkit-search-cancel-button]:hidden"
      />
      {text && (
        <button
          type="button"
          aria-label="Clear Search"
          onClick={clear}
          className="grid size-6 shrink-0 place-items-center rounded hover:bg-secondary"
        >
          <X aria-hidden="true" className="size-4" />
        </button>
      )}
    </div>
  )
}

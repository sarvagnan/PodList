import { useMemo, useState } from "react"
import type { ViewEpisode } from "../../app/data.ts"

const empty: ReadonlySet<string> = new Set()

/** Bulk actions follow the displayed order and only include rows still in this result. */
export function useEpisodeSelection(scope: string | null, episodes: ReadonlyArray<ViewEpisode>) {
  const [previous, setPrevious] = useState(scope)
  const [ids, setChecked] = useState(empty)
  if (scope !== previous) {
    setPrevious(scope)
    setChecked(empty)
  }
  const checked = useMemo(() => {
    if (scope === null || ids.size === 0) return empty
    const visible = new Set<string>()
    for (const episode of episodes) if (ids.has(episode.id)) visible.add(episode.id)
    return visible
  }, [scope, ids, episodes])
  return { checked, setChecked }
}

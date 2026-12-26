import { useAtomSet, useAtomValue } from "@effect/atom-react"
import { AsyncResult } from "effect/reactivity"
import { useEffect } from "react"
import { playbackAtom, syncStatusAtom } from "../../app/runtime.ts"
import { useOnline } from "../../lib/useOnline.ts"

/**
 * Why the Episode in the player won't play, in plain words, and what can be done
 * (COPY-02): being offline is said as that, and it plays by
 * itself once the connection is back; otherwise Try again.
 */
export function usePlaybackProblem(
  current: {
    readonly episodeId: string
    readonly error: string | null
    readonly needsClick?: boolean
  } | null
) {
  const online = useOnline()
  const sync = AsyncResult.getOrElse(useAtomValue(syncStatusAtom), () => null)
  const control = useAtomSet(playbackAtom)
  const error = current?.error ?? null
  const offline = error !== null && !online
  // Back online: try once more, without being asked.
  useEffect(() => {
    if (error === null || online) return
    const retry = () => control({ _tag: "recover" })
    window.addEventListener("online", retry, { once: true })
    return () => window.removeEventListener("online", retry)
  }, [error, online, control])
  if (error === null) return null
  if (current?.needsClick)
    return {
      short: "Press Play to start",
      long: "Your browser wants a click before it plays sound. Press Play.",
      retry: null
    }
  return offline
    ? {
        short: "Offline",
        long: "You’re offline. This Episode can play when its host or your server is reachable again.",
        retry: null
      }
    : {
        short: "Couldn’t play",
        long: sync?.error
          ? "This Episode’s host didn’t load its audio, and your server can’t be reached for a fallback. Pending changes stay in this tab."
          : "Couldn’t play this Episode: neither its host nor your PodList server loaded its audio.",
        retry: () => control({ _tag: "retry" })
      }
}

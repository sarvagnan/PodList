import { useEffect, useRef } from "react"

export function ListContinuation({
  more,
  loading,
  error,
  loadMore,
  root = null
}: {
  readonly more: boolean
  readonly loading: boolean
  readonly error: boolean
  readonly loadMore: () => void
  readonly root?: HTMLElement | null
}) {
  const sentinel = useRef<HTMLDivElement>(null)
  useEffect(() => {
    const element = sentinel.current
    if (!element || !more || error) return
    // Observe in the list's own viewport so the prefetch margin extends past its edge.
    const observer = new IntersectionObserver(
      ([entry]) => {
        if (entry?.isIntersecting) loadMore()
      },
      { root, rootMargin: "600px" }
    )
    observer.observe(element)
    return () => observer.disconnect()
  }, [root, more, loadMore, error])
  if (!more) return null
  return (
    <div ref={sentinel} className="px-6 py-4">
      <button
        type="button"
        onClick={loadMore}
        disabled={loading}
        className="rounded-full bg-secondary px-4 py-2 text-row"
      >
        {loading ? "Loading…" : error ? "Retry loading more" : "Load more"}
      </button>
    </div>
  )
}

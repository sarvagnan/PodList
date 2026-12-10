import { type CSSProperties, memo, useCallback, useState } from "react"
import { artworkSrc } from "../../lib/artwork.ts"

// A podcast or Episode image, or the podcast's initials on a tinted tile when it has none
// or it fails to load. The tile shows behind the image while it loads.

const emptyStyle: CSSProperties = {}
const boxStyleCache = new Map<number, CSSProperties>()
const fallbackStyleCache = new Map<number, CSSProperties>()

const boxStyleFor = (size: number): CSSProperties => {
  let cached = boxStyleCache.get(size)
  if (cached === undefined) {
    cached = { width: size, height: size }
    boxStyleCache.set(size, cached)
  }
  return cached
}

const fallbackStyleFor = (size: number, hasClassName: boolean): CSSProperties => {
  if (hasClassName) return { fontSize: `${(size * 0.34) / 16}rem` }
  let cached = fallbackStyleCache.get(size)
  if (cached === undefined) {
    cached = { width: size, height: size, fontSize: `${(size * 0.34) / 16}rem` }
    fallbackStyleCache.set(size, cached)
  }
  return cached
}

const initials = (name: string) =>
  name
    .split(/\s+/)
    .filter((w) => /^[A-Za-z0-9]/.test(w))
    .slice(0, 2)
    .map((w) => w[0]?.toUpperCase())
    .join("")

export const Artwork = memo(function Artwork({
  url,
  name,
  size,
  className
}: {
  readonly url: string | null
  readonly name: string
  /** The size it is drawn at, in CSS px. <= 48 px uses 128 px; <= 128 px uses 256 px. */
  readonly size: number
  /** Replaces the fixed size, for artwork that fills its container. */
  readonly className?: string
}) {
  const [failed, setFailed] = useState<string | null>(null)
  const onError = useCallback(() => setFailed(url), [url])
  const box = className ?? "shrink-0 rounded-lg"
  if (url !== null && failed !== url) {
    return (
      <img
        src={artworkSrc(url, size)}
        alt=""
        loading="lazy"
        decoding="async"
        style={className ? emptyStyle : boxStyleFor(size)}
        onError={onError}
        className={`${box} bg-accent object-cover`}
      />
    )
  }
  return (
    <span
      aria-hidden="true"
      style={fallbackStyleFor(size, Boolean(className))}
      className={`${box} grid place-items-center bg-accent font-heading font-semibold text-accent-foreground`}
    >
      {initials(name)}
    </span>
  )
})

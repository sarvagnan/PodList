import { desktopStandalone } from "./desktopSession.ts"

const srcCacheLimit = 1024
const srcCache = new Map<string, string>()

/**
 * A feed image through the server: same-origin, resized and cacheable offline.
 * Row thumbnails (<= 48 px) share one 128 px version, medium artwork (<= 128 px)
 * shares one 256 px version, and larger artwork asks for 512 px.
 */
export const artworkSrc = (url: string, drawnAt: number) => {
  const size = drawnAt <= 48 ? 128 : drawnAt > 128 ? 512 : 256
  const key = `${size}\0${url}`
  const cached = srcCache.get(key)
  if (cached !== undefined) return cached
  const result = desktopStandalone
    ? `/publisher/artwork?size=${size}&url=${encodeURIComponent(url)}`
    : `/api/artwork?size=${size}&url=${encodeURIComponent(url)}`
  if (srcCache.size >= srcCacheLimit) {
    const oldest = srcCache.keys().next().value
    if (oldest !== undefined) srcCache.delete(oldest)
  }
  srcCache.set(key, result)
  return result
}

import { desktopStandalone } from "./desktopSession.ts"

/**
 * A feed image through the server: same-origin, resized and cacheable offline.
 * Row thumbnails (<= 48 px) share one 128 px version, medium artwork (<= 128 px)
 * shares one 256 px version, and larger artwork asks for 512 px.
 */
export const artworkSrc = (url: string, drawnAt: number) => {
  const size = drawnAt <= 48 ? 128 : drawnAt > 128 ? 512 : 256
  if (desktopStandalone) return `/publisher/artwork?size=${size}&url=${encodeURIComponent(url)}`
  return `/api/artwork?size=${size}&url=${encodeURIComponent(url)}`
}

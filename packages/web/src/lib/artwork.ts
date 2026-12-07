import { desktopStandalone } from "./desktopSession.ts"

/**
 * A feed image through the server: same-origin, resized and cacheable offline. Everything
 * drawn at up to 128 px (rows, the Episode pane, the mini player) shares one 256 px version,
 * so the browser fetches each image once and scales it. Larger artwork asks for 512 px.
 */
export const artworkSrc = (url: string, drawnAt: number) => {
  if (desktopStandalone) return `/publisher/artwork?url=${encodeURIComponent(url)}`
  const size = drawnAt > 128 ? 512 : 256
  return `/api/artwork?size=${size}&url=${encodeURIComponent(url)}`
}

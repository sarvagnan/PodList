export const reportEveryMillis = 15_000
export const shouldReport = (position: number, last: number, finished: boolean, pending: boolean) =>
  pending || (!finished && Math.abs(position - last) >= 1)
export const holdLoaded = (playing: boolean, finished: boolean, ended: boolean) =>
  playing || (finished && !ended)

export function atAudioEnd(sleepAtEnd: boolean, hasNext: boolean) {
  if (sleepAtEnd) return "sleep"
  return hasNext ? "advance" : "stop"
}

/** The browser needs same-origin audio to use Web Audio for Volume Boost. */
export function sourceCandidates(url: string, proxy: string | undefined, boost: boolean) {
  if (url.startsWith("blob:") || !proxy || url === proxy) return [{ url, boost }]
  return boost
    ? [
        { url: proxy, boost: true },
        { url, boost: false }
      ]
    : [
        { url, boost: false },
        { url: proxy, boost: false }
      ]
}

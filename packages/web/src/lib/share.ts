/** A page of the app as a link that opens anywhere: on the PodList server. */
export const shareLink = (path: string) => new URL(path, window.location.origin).href

export const episodeLink = (episodeId: string) =>
  shareLink(`/episodes/${encodeURIComponent(episodeId)}`)

import { lazy, Suspense, useState } from "react"
import { readDialogDraft } from "../../lib/dialogDraft.ts"

const AddToPlaylist = lazy(() =>
  import("../episodes/AddToPlaylist.tsx").then((m) => ({ default: m.AddToPlaylist }))
)
const AddPodcastSheet = lazy(() =>
  import("../library/AddPodcastSheet.tsx").then((m) => ({ default: m.AddPodcastSheet }))
)
const NewPlaylistDialog = lazy(() =>
  import("../playlists/NewPlaylistDialog.tsx").then((m) => ({ default: m.NewPlaylistDialog }))
)
const SaveSearchDialog = lazy(() =>
  import("../views/SaveSearchDialog.tsx").then((m) => ({ default: m.SaveSearchDialog }))
)

/** Restore the open draft independently of rows that may not be mounted yet (WDATA-01). */
export function RestoreDialog() {
  const [draft, setDraft] = useState(readDialogDraft)
  const close = () => setDraft(null)
  if (draft === null) return null
  switch (draft.kind) {
    case "playlist":
      return (
        <Suspense fallback={null}>
          <NewPlaylistDialog open onOpenChange={close} />
        </Suspense>
      )
    case "view":
      return (
        <Suspense fallback={null}>
          <SaveSearchDialog open view={draft.view} onOpenChange={close} />
        </Suspense>
      )
    case "podcasts":
      return (
        <Suspense fallback={null}>
          <AddPodcastSheet open onOpenChange={close} />
        </Suspense>
      )
    case "add":
      return (
        <Suspense fallback={null}>
          <AddToPlaylist
            open
            episode={draft.episode}
            {...(draft.episodeIds === undefined ? {} : { episodeIds: draft.episodeIds })}
            onOpenChange={close}
          />
        </Suspense>
      )
  }
}

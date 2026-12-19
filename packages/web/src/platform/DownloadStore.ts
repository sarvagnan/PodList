import { bindDownload, unbindDownload, scheduleAnalysis } from "./DownloadAnalysis.ts"
import { Context, Data, Effect, Layer } from "effect"
import { publisherAudioUrl } from "../lib/desktopSession.ts"

// The DownloadStore seam (ADR 0007): offline audio, per Device. The web implementation
// keeps one file per Episode in OPFS (the app's private storage); a native shell uses
// the system's background download service instead.

export class DownloadError extends Data.TaggedError("DownloadError")<{
  readonly episodeId: string
  readonly message: string
}> {}

export interface StoredDownload {
  readonly episodeId: string
  readonly bytes: number
}

export class DownloadStore extends Context.Service<
  DownloadStore,
  {
    /**
     * Downloads `url` for the Episode; `onProgress` gets (received, total or null).
     * Interrupting it stops the transfer and leaves nothing behind.
     */
    readonly save: (
      episodeId: string,
      url: string,
      onProgress?: (received: number, total: number | null) => void
    ) => Effect.Effect<StoredDownload, DownloadError>
    readonly has: (episodeId: string) => Effect.Effect<boolean>
    readonly remove: (episodeId: string) => Effect.Effect<void>
    readonly list: Effect.Effect<ReadonlyArray<StoredDownload>>
    /** Reads only the requested prefix of a completed download. */
    readonly readPrefix: (episodeId: string, bytes: number) => Effect.Effect<Uint8Array | null>
    /** A URL the Player can use for a stored download, or null if it isn't stored. */
    readonly playableUrl: (episodeId: string) => Effect.Effect<string | null>
  }
>()("@podlist/web/DownloadStore") {
  static readonly layerWeb = Layer.effect(
    DownloadStore,
    Effect.gen(function* () {
      const directory = yield* Effect.promise(async () =>
        (await navigator.storage.getDirectory()).getDirectoryHandle("downloads", { create: true })
      )
      const fileName = (episodeId: string) => `${encodeURIComponent(episodeId)}.audio`
      const typeName = (episodeId: string) => `${encodeURIComponent(episodeId)}.type`
      const typeOf = (episodeId: string) =>
        Effect.promise(async () => {
          try {
            const file = await (await directory.getFileHandle(typeName(episodeId))).getFile()
            return (await file.text()) || "audio/mpeg"
          } catch {
            return "audio/mpeg"
          }
        })
      const objectUrls = new Map<string, string>()
      // Reconciliation lists the same directory frequently. Backfill existing
      // files once per store and bound the number of concurrent cache reads.
      let initialList = true
      let backfill = Promise.resolve()

      const fileFor = (episodeId: string) =>
        Effect.tryPromise(async () =>
          (await directory.getFileHandle(fileName(episodeId))).getFile()
        ).pipe(Effect.option)

      const save = (
        episodeId: string,
        url: string,
        onProgress?: (received: number, total: number | null) => void
      ) =>
        Effect.tryPromise({
          try: async (signal) => {
            const source =
              location.protocol === "app:" && /^https?:/.test(url) ? publisherAudioUrl(url) : url
            const response = await fetch(source, { signal, credentials: "same-origin" })
            if (!response.ok || response.body === null) throw new Error(`HTTP ${response.status}`)
            const total = Number(response.headers.get("content-length")) || null
            const type = response.headers.get("content-type")?.split(";")[0]?.trim() || "audio/mpeg"
            const partial = `${fileName(episodeId)}.part`
            const handle = await directory.getFileHandle(partial, { create: true })
            const writable = await handle.createWritable()
            let received = 0
            const reader = response.body.getReader()
            try {
              for (;;) {
                const { done, value } = await reader.read()
                if (done) break
                await writable.write(value)
                received += value.byteLength
                onProgress?.(received, total)
              }
              await writable.close()
            } catch (error) {
              await writable.abort().catch(() => undefined)
              await directory.removeEntry(partial).catch(() => undefined)
              throw error
            }
            // Only a complete file gets the real name, so a dropped download never looks stored.
            // Chrome won't play an untyped file from OPFS, so remember its type alongside.
            const typeFile = await directory.getFileHandle(typeName(episodeId), { create: true })
            const typeWriter = await typeFile.createWritable()
            await typeWriter.write(type)
            await typeWriter.close()
            await (handle as FileSystemFileHandle & { move(name: string): Promise<void> }).move(
              fileName(episodeId)
            )
            const previous = objectUrls.get(episodeId)
            unbindDownload(fileName(episodeId), previous)
            if (previous) URL.revokeObjectURL(previous)
            objectUrls.delete(episodeId)
            // Reading, decoding or caching a map can never fail a completed transfer.
            await directory.removeEntry(fileName(episodeId) + ".gain").catch(() => undefined)
            void directory
              .getFileHandle(fileName(episodeId))
              .then((handle) => handle.getFile())
              .then((file) => scheduleAnalysis(directory, file))
              .catch(() => undefined)
            return { episodeId, bytes: received }
          },
          catch: (e) =>
            new DownloadError({ episodeId, message: e instanceof Error ? e.message : String(e) })
        })

      const remove = (episodeId: string) =>
        Effect.promise(async () => {
          const objectUrl = objectUrls.get(episodeId)
          unbindDownload(fileName(episodeId), objectUrl)
          if (objectUrl !== undefined) URL.revokeObjectURL(objectUrl)
          objectUrls.delete(episodeId)
          await directory.removeEntry(fileName(episodeId)).catch(() => undefined)
          await directory.removeEntry(fileName(episodeId) + ".gain").catch(() => undefined)
          await directory.removeEntry(typeName(episodeId)).catch(() => undefined)
          await directory.removeEntry(`${fileName(episodeId)}.part`).catch(() => undefined)
        })

      const list = Effect.promise(async () => {
        const stored: Array<StoredDownload> = []
        for await (const [name, handle] of (
          directory as unknown as { entries(): AsyncIterable<[string, FileSystemHandle]> }
        ).entries()) {
          if (handle.kind !== "file" || !name.endsWith(".audio")) continue
          const file = await (handle as FileSystemFileHandle).getFile()
          if (initialList) {
            backfill = backfill.then(async () => {
              await scheduleAnalysis(directory, file)
            })
          }
          stored.push({
            episodeId: decodeURIComponent(name.slice(0, -".audio".length)),
            bytes: file.size
          })
        }
        initialList = false
        return stored
      })

      return DownloadStore.of({
        save,
        has: (episodeId) => fileFor(episodeId).pipe(Effect.map((file) => file._tag === "Some")),
        remove,
        list,
        readPrefix: (episodeId, bytes) =>
          Effect.gen(function* () {
            const file = yield* fileFor(episodeId)
            if (file._tag === "None") return null
            return yield* Effect.tryPromise(
              async () => new Uint8Array(await file.value.slice(0, bytes).arrayBuffer())
            ).pipe(Effect.orElseSucceed(() => null))
          }),
        playableUrl: (episodeId) =>
          Effect.gen(function* () {
            const file = yield* fileFor(episodeId)
            if (file._tag === "None") return null
            const existing = objectUrls.get(episodeId)
            if (existing !== undefined) return existing
            // A typed view of the stored file (no copy): untyped OPFS files don't play.
            const typed = new Blob([file.value], { type: yield* typeOf(episodeId) })
            const created = URL.createObjectURL(typed)
            bindDownload(created, directory, file.value)
            objectUrls.set(episodeId, created)
            return created
          })
      })
    })
  )
}

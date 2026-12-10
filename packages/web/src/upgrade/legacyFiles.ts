export const journalKey = "podlist:journal"

// Match the header digest in pinned @effect/wa-sqlite 0.1.2 AccessHandlePoolVFS.
// Its normal startup repairs bad headers by discarding the associated file. For
// carry-over, fail BEFORE opening that VFS instead of letting it discard data.
const validPoolHeader = (header: Uint8Array) => {
  if (header.length !== 524) return false
  let h1 = 0xdeadbeef
  let h2 = 0x41c6ce57
  for (const value of header.subarray(0, 516)) {
    h1 = Math.imul(h1 ^ value, 2654435761)
    h2 = Math.imul(h2 ^ value, 1597334677)
  }
  h1 = Math.imul(h1 ^ (h1 >>> 16), 2246822507) ^ Math.imul(h2 ^ (h2 >>> 13), 3266489909)
  h2 = Math.imul(h2 ^ (h2 >>> 16), 2246822507) ^ Math.imul(h1 ^ (h1 >>> 13), 3266489909)
  const view = new DataView(header.buffer, header.byteOffset)
  return view.getUint32(516, true) === h1 >>> 0 && view.getUint32(520, true) === h2 >>> 0
}

/** AccessHandlePoolVFS stores random filenames under /opfs. The first 512 bytes
 * contain the logical SQLite path, NOT SQLite data. Do not probe by opening a DB:
 * that would create an empty one and could conceal a failed detection. */
export async function legacyFiles(databaseName = "podlist.db") {
  if (!navigator.storage?.getDirectory) return null
  const root = await navigator.storage.getDirectory()
  let directory: FileSystemDirectoryHandle
  try {
    directory = await root.getDirectoryHandle("opfs")
  } catch (error) {
    if (error instanceof DOMException && error.name === "NotFoundError") return null
    throw error
  }
  const path = `/${databaseName}`
  const files: Array<string> = []
  let mainFile: string | undefined
  for await (const [name, handle] of directory.entries()) {
    if (handle.kind !== "file") continue
    const file = await (handle as FileSystemFileHandle).getFile()
    const header = new Uint8Array(await file.slice(0, 524).arrayBuffer())
    const end = header.subarray(0, 512).indexOf(0)
    if (end < 0 || !validPoolHeader(header)) {
      throw new Error("Could not read the previous version's database header; local data was kept")
    }
    const logicalPath = new TextDecoder().decode(header.subarray(0, end))
    if (logicalPath === path) mainFile = name
    else if ([`${path}-journal`, `${path}-wal`, `${path}-shm`].includes(logicalPath)) {
      files.push(name)
    }
  }
  // Delete the main file last. If sidecar deletion is interrupted, its durable
  // cursor/marker remains discoverable for the next cleanup attempt.
  return mainFile ? { directory, files: [...files, mainFile] } : null
}

/** Lightweight OPFS check with zero SQL/Effect imports. */
export async function hasLegacyPwaFiles(databaseName = "podlist.db") {
  return (await legacyFiles(databaseName)) !== null
}

/** No worker/cache cleanup is allowed before carry-over succeeds. Also run this
 * for a fresh profile: a returning installation may have a worker but no DB. */
export async function retirePwa() {
  if ("serviceWorker" in navigator) {
    for (const registration of await navigator.serviceWorker.getRegistrations()) {
      // Leave other applications hosted on this origin alone.
      if (registration.scope === new URL(import.meta.env.BASE_URL, location.origin).href) {
        await registration.unregister()
      }
    }
  }
  if ("caches" in globalThis) {
    for (const name of await caches.keys()) {
      if (name === "artwork" || name.startsWith("workbox-")) await caches.delete(name)
    }
  }
}

/** Serialize new tabs with each other AND with any still-running old PWA. */
export async function withPwaCarryOverLocks(run: () => Promise<void>) {
  if (!navigator.locks) throw new Error("This browser cannot safely open the previous database")
  // Queue new tabs behind one another so simultaneous fresh loads do not show a
  // false "old tab open" failure. Only an actual old PWA uses the inner lock.
  await navigator.locks.request("podlist-pwa-carry-over", () =>
    navigator.locks.request("podlist-local-database", { ifAvailable: true }, async (lock) => {
      if (!lock) throw new Error("Close PodList in the previous version's other tabs, then retry")
      await run()
    })
  )
}

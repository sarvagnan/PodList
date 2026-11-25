import { Opml } from "@podlist/domain"

export interface ImportPodcast {
  readonly feedUrl: string
  readonly title: string
  readonly result: "pending" | "added" | "already in the Library" | "failed"
  readonly reason?: string | undefined
}
export interface ImportState {
  readonly name: string
  readonly podcasts: ReadonlyArray<ImportPodcast>
  readonly phase: "empty" | "reading" | "ready" | "running" | "finished" | "error"
  readonly error?: string | undefined
}

export function readOpml(xml: string): ReadonlyArray<ImportPodcast> {
  const result = Opml.read(xml)
  if ("error" in result) throw new Error(result.error)
  return result.podcasts.map((podcast) => ({ ...podcast, result: "pending" }))
}

const reason = (error: unknown) =>
  error instanceof Error
    ? error.message
    : "Could not import this podcast. Check your connection and retry."

/** Owned by the app, independently of any sheet or route. No subscriptions during selection. */
export class OpmlImport {
  private state: ImportState = { name: "", podcasts: [], phase: "empty" }
  private generation = 0
  private listeners = new Set<() => void>()
  getSnapshot = () => this.state
  listen = (listener: () => void) => {
    this.listeners.add(listener)
    return () => {
      this.listeners.delete(listener)
    }
  }
  private update(state: ImportState) {
    this.state = state
    for (const listener of this.listeners) listener()
  }
  cancel() {
    if (this.state.phase !== "running") {
      this.generation++
      this.update({ name: "", podcasts: [], phase: "empty" })
    }
  }
  async select(
    file: Pick<File, "name" | "size" | "arrayBuffer">,
    known: () => Promise<ReadonlySet<string>>
  ) {
    if (this.state.phase === "running") return
    const generation = ++this.generation
    this.update({ name: file.name, podcasts: [], phase: "reading" })
    try {
      if (file.size > Opml.sizeLimit) throw new Error(Opml.sizeMessage)
      const bytes = await file.arrayBuffer()
      let xml: string
      try {
        xml = new TextDecoder("utf-8", { fatal: true }).decode(bytes)
      } catch {
        throw new Error("Save the OPML file as UTF-8 and try again.")
      }
      const podcasts = readOpml(xml)
      const existing = await known()
      if (generation !== this.generation) return
      this.update({
        name: file.name,
        phase: "ready",
        podcasts: podcasts.map((p) =>
          existing.has(p.feedUrl) ? { ...p, result: "already in the Library" } : p
        )
      })
    } catch (error) {
      if (generation === this.generation)
        this.update({ name: file.name, podcasts: [], phase: "error", error: reason(error) })
    }
  }
  async run(
    known: () => Promise<ReadonlySet<string>>,
    subscribe: (feed: string) => Promise<unknown>,
    retry = false
  ) {
    if (retry ? this.state.phase !== "finished" : this.state.phase !== "ready") return
    const targets = new Set(
      this.state.podcasts
        .filter((p) => (retry ? p.result === "failed" : true))
        .map((p) => p.feedUrl)
    )
    this.update({
      ...this.state,
      phase: "running",
      error: undefined,
      podcasts: this.state.podcasts.map((p) =>
        targets.has(p.feedUrl) ? { ...p, result: "pending", reason: undefined } : p
      )
    })
    // Installed for the whole job, even after the sheet and Library have unmounted.
    const warn = (event: BeforeUnloadEvent) => {
      event.preventDefault()
      event.returnValue = ""
    }
    window.addEventListener("beforeunload", warn)
    try {
      const existing = new Set(await known())
      for (const podcast of this.state.podcasts) {
        if (!targets.has(podcast.feedUrl)) continue
        let result: ImportPodcast
        if (existing.has(podcast.feedUrl)) result = { ...podcast, result: "already in the Library" }
        else {
          try {
            await subscribe(podcast.feedUrl)
            existing.add(podcast.feedUrl)
            result = { ...podcast, result: "added" }
          } catch (error) {
            result = { ...podcast, result: "failed", reason: reason(error) }
          }
        }
        this.update({
          ...this.state,
          podcasts: this.state.podcasts.map((p) => (p.feedUrl === podcast.feedUrl ? result : p))
        })
      }
    } catch (error) {
      this.update({
        ...this.state,
        podcasts: this.state.podcasts.map((p) =>
          targets.has(p.feedUrl) ? { ...p, result: "failed", reason: reason(error) } : p
        )
      })
    } finally {
      window.removeEventListener("beforeunload", warn)
      this.update({ ...this.state, phase: "finished" })
    }
  }
}
export const opmlImport = new OpmlImport()

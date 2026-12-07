import { Opml } from "@podlist/domain"
import { Effect } from "effect"
import { describe, expect, it, vi } from "vitest"
import vectors from "../../../domain/protocol/opml.json" with { type: "json" }
import { LocalWork } from "../platform/LocalWork.ts"
import { localWorkLayer } from "../platform/LocalWorkLive.ts"
import { OpmlImport, readOpml } from "./OpmlImport.ts"

const xml =
  '<opml><body><outline text="Known" xmlUrl="known"/><outline text="Good" xmlUrl="good"/><outline xmlUrl="bad"/><outline xmlUrl="good"/></body></opml>'
const file = (text = xml, name = "Subscriptions.opml") => new File([text], name)
const known = async () => new Set(["known"])

describe("confirmed OPML import", () => {
  it("selects and summarises without subscribing, supports replacing and cancelling", async () => {
    const job = new OpmlImport()
    const subscribe = vi.fn()
    await job.select(file(), known)
    expect(job.getSnapshot().name).toBe("Subscriptions.opml")
    expect(job.getSnapshot().phase).toBe("ready")
    expect(job.getSnapshot().podcasts).toHaveLength(3)
    expect(
      job.getSnapshot().podcasts.filter((p) => p.result === "already in the Library")
    ).toHaveLength(1)
    expect(subscribe).not.toHaveBeenCalled()
    await job.select(
      file('<opml><body><outline xmlUrl="other"/></body></opml>', "Other.opml"),
      known
    )
    expect(job.getSnapshot().name).toBe("Other.opml")
    expect(job.getSnapshot().podcasts).toHaveLength(1)
    job.cancel()
    await job.run(known, subscribe)
    expect(job.getSnapshot().phase).toBe("empty")
    expect(subscribe).not.toHaveBeenCalled()
  })
  it("Import subscribes, counts progress, retains each outcome and retries only failures", async () => {
    const job = new OpmlImport()
    const existing = new Set(["known"])
    const counts: number[] = []
    await job.select(file(), async () => existing)
    job.listen(() =>
      counts.push(job.getSnapshot().podcasts.filter((p) => p.result !== "pending").length)
    )
    const subscribe = vi.fn(async (feed: string) => {
      if (feed === "bad") throw new Error("Host unavailable")
      existing.add(feed)
    })
    await job.run(async () => existing, subscribe)
    expect(subscribe.mock.calls.map((c) => c[0])).toEqual(["good", "bad"])
    expect(counts).toContain(0)
    expect(counts).toContain(1)
    expect(counts).toContain(2)
    expect(counts).toContain(3)
    expect(job.getSnapshot().podcasts.map((p) => p.result)).toEqual([
      "already in the Library",
      "added",
      "failed"
    ])
    expect(job.getSnapshot().podcasts[2]?.reason).toBe("Host unavailable")
    const retry = vi.fn(async () => {})
    await job.run(async () => existing, retry, true)
    expect(retry.mock.calls).toHaveLength(1)
    expect(job.getSnapshot().podcasts.map((p) => p.result)).toEqual([
      "already in the Library",
      "added",
      "added"
    ])
  })
  it("matches the browser parser in the desktop worker and refreshes the Library once", async () => {
    await Effect.runPromise(
      Effect.gen(function* () {
        const worker = yield* LocalWork
        yield* Effect.promise(async () => {
          const input = `<?xml version="1.0"?><opml><body>
        <outline text="Group"><outline text="  A &amp; &#x42;  " xmlUrl="https://ex.test/a?x=1&amp;y=2"/></outline>
        <!-- <outline xmlUrl="ignored"/> -->
        <outline title="Other" xmlUrl="other"/><outline xmlUrl="other"/>
      </body></opml>`
          const parse = (xml: string) => Effect.runPromise(worker.run({ task: "opml", xml }))
          expect(await parse(input)).toEqual(readOpml(input))
          for (const invalid of [
            "<opml/>",
            "<opml><body></opml>",
            '<opml><body><outline xmlUrl="&unknown;"/></body></opml>',
            '<opml><body><outline xmlUrl="a" xmlUrl="b"/></body></opml>'
          ]) {
            const rejection = (() => {
              try {
                readOpml(invalid)
              } catch (error) {
                return (error as Error).message
              }
              throw new Error(`Accepted ${invalid}`)
            })()
            await expect(parse(invalid)).rejects.toThrow(rejection)
          }
          const job = new OpmlImport()
          const existing = async () => new Set<string>()
          const subscribe = vi.fn(async () => {})
          const refresh = vi.fn(async () => {})
          await job.selectFiles([file(input)], existing, parse)
          await job.run(existing, subscribe, false, refresh)
          expect(subscribe).toHaveBeenCalledTimes(2)
          expect(refresh).toHaveBeenCalledOnce()
          expect(job.getSnapshot().podcasts.map((podcast) => podcast.result)).toEqual([
            "added",
            "added"
          ])
        })
      }).pipe(Effect.provide(localWorkLayer))
    )
  })

  it("keeps going without sheet listeners, prevents unload only while running and skips concurrent additions", async () => {
    const job = new OpmlImport()
    await job.select(file(), known)
    const remove = job.listen(() => {})
    let release = () => {}
    const wait = new Promise<void>((resolve) => {
      release = resolve
    })
    const entered = Promise.withResolvers<void>()
    const subscribe = vi.fn(async () => {
      entered.resolve()
      await wait
    })
    const run = job.run(async () => new Set(["known", "bad"]), subscribe)
    await entered.promise
    const event = new Event("beforeunload", { cancelable: true })
    window.dispatchEvent(event)
    expect(event.defaultPrevented).toBe(true)
    remove()
    job.cancel()
    expect(job.getSnapshot().phase).toBe("running")
    release()
    await run
    expect(subscribe.mock.calls).toHaveLength(1)
    expect(job.getSnapshot().phase).toBe("finished")
    const finished = new Event("beforeunload", { cancelable: true })
    window.dispatchEvent(finished)
    expect(finished.defaultPrevented).toBe(false)
  })
  it.each(vectors.cases)("reads the shared OPML case $name", async (vector) => {
    const job = new OpmlImport()
    // Byte cases are files saved in another encoding; they go through the file picker's decode.
    const bytes =
      vector.bytes === undefined
        ? undefined
        : Uint8Array.from(atob(vector.bytes), (c) => c.charCodeAt(0))
    await job.select(bytes ? new File([bytes], "Subscriptions.opml") : file(vector.xml), known)
    if (bytes && vector.text !== undefined)
      expect(Opml.decode(bytes)).toEqual({ text: vector.text })
    const state = job.getSnapshot()
    if (vector.rejection !== undefined) {
      expect(state.phase).toBe("error")
      expect(state.error).toBe(vector.rejection)
      expect(state.podcasts).toEqual([])
      const subscribe = vi.fn()
      await job.run(known, subscribe)
      expect(subscribe).not.toHaveBeenCalled()
    } else {
      expect(state.phase).toBe("ready")
      expect(state.podcasts.map((p) => p.feedUrl)).toEqual(vector.feedUrls)
    }
  })
  it("reads titles in the encoding the file declares", async () => {
    const job = new OpmlImport()
    const latin1 = Uint8Array.from(
      '<?xml version="1.0" encoding="ISO-8859-1"?><opml><body><outline text="Café" xmlUrl="https://example.test/a"/></body></opml>',
      (c) => c.charCodeAt(0)
    )
    await job.select(new File([latin1], "latin1.opml"), known)
    expect(job.getSnapshot().podcasts.map((p) => p.title)).toEqual(["Café"])
  })
  it("keeps the first outline title for the preview", () => {
    expect(readOpml(xml).map((p) => p.title)).toEqual(["Known", "Good", "bad"])
  })
  it("does not restore a cancelled or replaced slow selection", async () => {
    const job = new OpmlImport()
    const deferred = Promise.withResolvers<ReadonlySet<string>>()
    const reading = job.select(file(), () => deferred.promise)
    await Promise.resolve()
    job.cancel()
    deferred.resolve(new Set())
    await reading
    expect(job.getSnapshot().phase).toBe("empty")
  })
})

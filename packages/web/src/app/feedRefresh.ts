import { Effect } from "effect"
import { Atom } from "effect/reactivity"
import { DataLayer } from "../data/DataLayer.ts"
import { desktopStandalone } from "../lib/desktopSession.ts"
import { LibraryClient } from "../library/LibraryClient.ts"
import { type FeedRefresh, runFeedRefresh } from "./runFeedRefresh.ts"
import { runtime } from "./runtime.ts"

export const feedRefreshAtom = Atom.make<FeedRefresh>({ kind: "idle" }).pipe(Atom.keepAlive)

export const refreshFeedsAtom = runtime
  .fn((command: "start" | "cancel", context) =>
    Effect.gen(function* () {
      const data = yield* DataLayer
      if (command === "cancel") {
        context.set(feedRefreshAtom, {
          kind: "finished",
          message: desktopStandalone
            ? "Feed refresh cancelled."
            : "Feed refresh cancelled. The server may finish the current feed.",
          error: false
        })
        yield* data.sync.pipe(Effect.ignore)
        return
      }
      const library = yield* LibraryClient
      yield* runFeedRefresh(data, library, (status) => context.set(feedRefreshAtom, status), {
        standalone: desktopStandalone
      })
    })
  )
  .pipe(Atom.keepAlive)

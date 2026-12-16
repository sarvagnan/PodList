import { Effect, SubscriptionRef } from "effect"
import { Atom } from "effect/reactivity"
import { DataLayer } from "../data/DataLayer.ts"
import { desktopStandalone } from "../lib/desktopSession.ts"
import { checkedAgo } from "../lib/feedRefreshMessage.ts"
import { LibraryClient } from "../library/LibraryClient.ts"
import {
  checkPodcast,
  type FeedRefresh,
  type PodcastRefresh,
  runFeedRefresh
} from "./runFeedRefresh.ts"
import { runtime } from "./runtime.ts"

export const feedRefreshAtom = Atom.make<FeedRefresh>({ kind: "idle" }).pipe(Atom.keepAlive)

const refreshAtom = runtime
  .fn((command: "start" | "cancel" | PodcastRefresh, context) =>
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
      if (typeof command === "object") {
        const podcast = command
        const { subscriptionId, title } = podcast
        context.set(feedRefreshAtom, { kind: "running", checked: 0, total: 1, podcast })
        yield* Effect.gen(function* () {
          const status = yield* SubscriptionRef.get(data.status)
          if (!status.ready && !podcast.checked) yield* data.sync
          const result = podcast.checked ?? (yield* checkPodcast(data, library, subscriptionId))
          if (!result) {
            context.set(feedRefreshAtom, {
              kind: "finished",
              message: `You’re no longer subscribed to “${title}”.`,
              error: false
            })
            return
          }
          if (result._tag === "Checked" && (yield* Effect.result(data.sync))._tag === "Failure") {
            context.set(feedRefreshAtom, {
              kind: "finished",
              message: `Feed checked, but the Library couldn’t sync. Retry to sync ${title}.`,
              error: true,
              podcast: { ...podcast, checked: result }
            })
            return
          }
          const added = result._tag === "Checked" ? (result.added ?? 0) : 0
          const message =
            result._tag === "NotDue"
              ? `${title} was ${checkedAgo(result.checkedAt, Date.now()).toLowerCase()}.`
              : added > 0
                ? `${added} new ${added === 1 ? "Episode" : "Episodes"} in ${title}.`
                : `${title} is up to date.`
          context.set(feedRefreshAtom, { kind: "finished", message, error: false })
        }).pipe(
          Effect.catch(() =>
            Effect.sync(() =>
              context.set(feedRefreshAtom, {
                kind: "finished",
                message: "Could not refresh the feed. Try again.",
                error: true,
                podcast
              })
            )
          )
        )
        return
      }
      yield* runFeedRefresh(data, library, (status) => context.set(feedRefreshAtom, status), {
        standalone: desktopStandalone
      })
    })
  )
  .pipe(Atom.keepAlive)

// Guard before writing to the runtime atom, since a second write interrupts its current request.
export const refreshFeedsAtom =
  import.meta.env.MODE === "desktop"
    ? refreshAtom
    : Atom.writable(
        (get) => get(refreshAtom),
        (ctx, command: "start" | "cancel" | PodcastRefresh) => {
          if (
            command !== "cancel" &&
            (ctx.get(refreshAtom).waiting || ctx.get(feedRefreshAtom).kind === "running")
          )
            return
          ctx.set(refreshAtom, command)
        }
      )

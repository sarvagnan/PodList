import { type Directory, PodListApi, Subscriptions } from "@podlist/api"
import { type Library, Protocol } from "@podlist/domain"
import { Context, Effect, Layer } from "effect"
import { FetchHttpClient, HttpClient, HttpClientRequest } from "effect/http"
import { HttpApiClient } from "effect/http-api"
import { serverNeeded } from "../lib/connectionMessage.ts"
import type { BringOverClient } from "./BringOverClient.ts"

// The Library's server calls that aren't sync operations: finding podcasts, following
// and unfollowing them, and OPML. Each needs the server, so each can fail offline.

/** One podcast's refresh: checked now, or left alone because it isn't due yet. */
export type FeedRefreshResult =
  | { readonly _tag: "Checked"; readonly added?: number }
  | { readonly _tag: "NotDue"; readonly checkedAt: number }

export class LibraryError extends Error {
  override readonly name = "LibraryError"
}

export class LibraryClient extends Context.Service<
  LibraryClient,
  {
    readonly bringOver?: BringOverClient
    readonly runInBackground?: Effect.Effect<never>
    readonly search: (
      query: string
    ) => Effect.Effect<ReadonlyArray<Directory.DirectoryResult>, LibraryError>
    readonly subscribe: (feedUrl: string) => Effect.Effect<Library.Subscription, LibraryError>
    readonly unsubscribe: (subscriptionId: string) => Effect.Effect<void, LibraryError>
    readonly importOpml: (opml: string) => Effect.Effect<Subscriptions.ImportSummary, LibraryError>
    readonly readPodcast: (
      feedUrl: string
    ) => Effect.Effect<Subscriptions.PodcastFeed, LibraryError>
    readonly refreshSubscription: (
      id: string,
      options?: { readonly force: boolean }
    ) => Effect.Effect<FeedRefreshResult, LibraryError>
    readonly bringEpisode: (feedUrl: string, guid: string) => Effect.Effect<string, LibraryError>
  }
>()("@podlist/web/LibraryClient") {
  static readonly layerHttp = (baseUrl: string) =>
    Layer.effect(
      LibraryClient,
      Effect.gen(function* () {
        const client = yield* HttpApiClient.make(PodListApi, {
          transformClient: HttpClient.mapRequest(HttpClientRequest.prependUrl(baseUrl))
        })
        const fail = (message: string) => (e: unknown) =>
          new LibraryError(
            typeof e === "object" && e !== null && "_tag" in e && e._tag === "FeedFailed"
              ? "That address didn’t give a podcast feed."
              : message
          )
        const offline = serverNeeded
        const headers = { [Protocol.versionHeader]: String(Protocol.version) }
        return LibraryClient.of({
          search: (q) =>
            client.directory.search({ query: { q } }).pipe(Effect.mapError(fail(offline))),
          subscribe: (feedUrl) =>
            client.subscriptions
              .subscribe({ payload: new Subscriptions.SubscribeRequest({ feedUrl }), headers })
              .pipe(Effect.mapError(fail(offline))),
          unsubscribe: (id) =>
            client.subscriptions
              .unsubscribe({ params: { id }, headers })
              .pipe(Effect.asVoid, Effect.mapError(fail(offline))),
          refreshSubscription: (id, options) =>
            client.library
              .refreshSubscription({
                params: { id },
                headers,
                query: options?.force ? { force: "true" } : {}
              })
              .pipe(
                Effect.map((result): FeedRefreshResult =>
                  result._tag === "NotDue"
                    ? { _tag: "NotDue", checkedAt: result.checkedAt }
                    : { _tag: "Checked", added: result._tag === "Updated" ? result.added : 0 }
                ),
                Effect.mapError(fail("Could not refresh the feed. Try again."))
              ),
          readPodcast: (feedUrl) =>
            client.subscriptions
              .readPodcast({ payload: new Subscriptions.SubscribeRequest({ feedUrl }), headers })
              .pipe(Effect.mapError(fail(offline))),
          bringEpisode: (feedUrl, guid) =>
            client.subscriptions
              .bringEpisode({ payload: new Subscriptions.BringEpisodeRequest({ feedUrl, guid }) })
              .pipe(
                Effect.map((episode) => episode.episodeId),
                Effect.mapError(fail(offline))
              ),
          importOpml: (opml) =>
            client.subscriptions
              .importOpml({ payload: new Subscriptions.ImportRequest({ opml }) })
              .pipe(
                Effect.mapError((e) =>
                  e._tag === "InvalidOpml" ? new LibraryError(e.message) : fail(offline)(e)
                )
              )
        })
      })
    ).pipe(Layer.provide(FetchHttpClient.layer))
}

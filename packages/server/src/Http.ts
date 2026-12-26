import {
  Directory as DirectoryApi,
  Library as LibraryApi,
  Playing as PlayingApi,
  PodListApi,
  Reads as ReadsApi,
  Subscriptions as SubscriptionsApi,
  Sync,
  System
} from "@podlist/api"
import { openApiDocument } from "@podlist/api/openapi"
import { Library as Domain, Operation, Protocol } from "@podlist/domain"
import { ByteSize, Config, Effect, Layer, Option, Schema, Struct } from "effect"
import {
  HttpIncomingMessage,
  HttpRouter,
  HttpServerError,
  HttpServerRequest,
  HttpServerResponse
} from "effect/http"
import { HttpApiBuilder, OpenApi } from "effect/http-api"
import { ArtworkRoute } from "./Artwork.ts"
import { Catalogue } from "./Catalogue.ts"
import { Chapters } from "./Chapters.ts"
import { ConditionalGetLayer } from "./ConditionalGet.ts"
import { Directory } from "./Directory.ts"
import { LiveRoute } from "./Live.ts"
import { AudioRoute } from "./Media.ts"
import { Poller } from "./Poller.ts"
import * as Reads from "./Reads.ts"
import { Subscriptions } from "./Subscriptions.ts"
import { SyncStore } from "./SyncStore.ts"
import * as WebApp from "./WebApp.ts"

const readsWebsiteUrls = (declared: string | undefined) =>
  Protocol.readerVersion(declared) >= Protocol.websiteUrlsVersion

const readsFeedRefreshInterval = (declared: string | undefined) =>
  Protocol.readerVersion(declared) >= Protocol.feedRefreshIntervalVersion

const readsEpisodeSubscriptionId = (declared: string | undefined) =>
  Protocol.readerVersion(declared) >= Protocol.episodeSubscriptionIdVersion

const legacySubscription = (subscription: Domain.Subscription) =>
  new Domain.Subscription(Struct.omit(subscription, ["websiteUrl"]))

export const SystemHandlers = HttpApiBuilder.group(
  PodListApi,
  "system",
  Effect.fn(function* (handlers) {
    // Set by the deploy (deploy/deploy), so it can tell when the new release answers.
    const release = yield* Config.option(Config.String("PODLIST_RELEASE"))
    return handlers.handleAll({
      health: () =>
        Effect.succeed(
          new System.Health({
            status: "ok",
            protocolVersion: Protocol.version,
            ...Option.match(release, { onNone: () => ({}), onSome: (r) => ({ release: r }) })
          })
        )
    })
  })
)

const decodeOperation = Schema.decodeUnknownEffect(Operation.Operation)

export const SyncHandlers = HttpApiBuilder.group(
  PodListApi,
  "sync",
  Effect.fn(function* (handlers) {
    const store = yield* SyncStore
    return handlers.handleAll({
      registerDevice: ({ payload }) => store.registerDevice(payload),
      push: ({ payload }) =>
        Effect.gen(function* () {
          const unsupportedOperations = Protocol.unknownOperations(payload.operations)
          if (unsupportedOperations.length)
            return yield* Effect.fail(
              new Sync.UnsupportedOperation({
                serverProtocolVersion: Protocol.version,
                unsupportedOperations
              })
            )
          const operations: Array<Operation.Operation> = []
          for (const item of payload.operations) {
            if (item instanceof Operation.Operation) {
              operations.push(item)
            } else {
              operations.push(
                yield* decodeOperation(item).pipe(
                  Effect.mapError(() => new Sync.InvalidOperation())
                )
              )
            }
          }
          const result = yield* store.push(operations)
          return new Sync.PushResponse({
            ...result,
            acknowledged: [...new Set(operations.map((o) => o.id))]
          })
        }),
      pull: ({ query, headers }) => {
        return store
          .pull(query.since, Protocol.readerVersion(headers[Protocol.versionHeader]))
          .pipe(Effect.map((r) => new Sync.PullResponse(r)))
      }
    })
  })
)

export const LibraryHandlers = HttpApiBuilder.group(
  PodListApi,
  "library",
  Effect.fn(function* (handlers) {
    const poller = yield* Poller
    const catalogue = yield* Catalogue
    const chapters = yield* Chapters
    return handlers.handleAll({
      chapters: ({ params }) =>
        chapters
          .forEpisode(params.id)
          .pipe(
            Effect.mapError((e) =>
              e._tag === "EpisodeNotFound"
                ? new LibraryApi.EpisodeNotFound()
                : new LibraryApi.ChaptersUnavailable()
            )
          ),
      changes: ({ query, headers }) => {
        const reader = Protocol.readerVersion(headers[Protocol.versionHeader])
        return catalogue
          .changes(
            query.since,
            query.limit === undefined ? undefined : Math.min(query.limit, 2000),
            reader >= Protocol.referencedSubscriptionsVersion
          )
          .pipe(
            Effect.map(
              (page) =>
                new LibraryApi.CatalogueChanges(
                  reader >= Protocol.websiteUrlsVersion
                    ? page
                    : {
                        ...page,
                        subscriptions: page.subscriptions.map(legacySubscription),
                        episodes: page.episodes.map(
                          (episode) => new Domain.Episode(Struct.omit(episode, ["websiteUrl"]))
                        )
                      }
                )
            )
          )
      },
      // Readers before v8 get the shapes they know: no skipped list, NotModified for NotDue.
      refreshAll: ({ headers }) =>
        poller.refreshAll.pipe(
          Effect.map(({ skipped, ...summary }) =>
            readsFeedRefreshInterval(headers[Protocol.versionHeader])
              ? new LibraryApi.RefreshSummary({
                  ...summary,
                  skipped: skipped.map((s) => new LibraryApi.SkippedFeed(s))
                })
              : new LibraryApi.RefreshSummary(summary)
          )
        ),
      refreshSubscription: ({ params, headers, query }) =>
        poller
          .refreshOne(params.id, {
            force:
              query.force === "true" &&
              Protocol.readerVersion(headers[Protocol.versionHeader]) >=
                Protocol.forceRefreshVersion
          })
          .pipe(
            Effect.map((result) =>
              result._tag === "NotDue" && !readsFeedRefreshInterval(headers[Protocol.versionHeader])
                ? ({ _tag: "NotModified" } as const)
                : result
            ),
            Effect.mapError((e) =>
              e._tag === "SubscriptionNotFound"
                ? new LibraryApi.SubscriptionNotFound()
                : new LibraryApi.FeedFailed({ message: e.message })
            )
          )
    })
  })
)

export const SubscriptionsHandlers = HttpApiBuilder.group(
  PodListApi,
  "subscriptions",
  Effect.fn(function* (handlers) {
    const subscriptions = yield* Subscriptions
    return handlers.handleAll({
      list: ({ headers }) =>
        readsWebsiteUrls(headers[Protocol.versionHeader])
          ? subscriptions.list
          : subscriptions.list.pipe(Effect.map((rows) => rows.map(legacySubscription))),
      readPodcast: ({ payload, headers }) =>
        subscriptions.readPodcast(payload.feedUrl).pipe(
          Effect.map((feed) =>
            readsWebsiteUrls(headers[Protocol.versionHeader])
              ? feed
              : new SubscriptionsApi.PodcastFeed({
                  ...Struct.omit(feed, ["link"]),
                  episodes: feed.episodes.map((episode) => Struct.omit(episode, ["link"]))
                })
          ),
          Effect.mapError((e) => new LibraryApi.FeedFailed({ message: e.message }))
        ),
      bringEpisode: ({ payload }) =>
        subscriptions
          .bringEpisode(payload.feedUrl, payload.guid)
          .pipe(Effect.mapError((e) => new LibraryApi.FeedFailed({ message: e.message }))),
      bringOver: ({ payload }) => subscriptions.bringOver(payload),
      subscribe: ({ payload, headers }) =>
        subscriptions.subscribe(payload.feedUrl).pipe(
          Effect.map(
            readsWebsiteUrls(headers[Protocol.versionHeader]) ? (row) => row : legacySubscription
          ),
          Effect.mapError((e) => new LibraryApi.FeedFailed({ message: e.message }))
        ),
      unsubscribe: ({ params, headers }) =>
        subscriptions.unsubscribe(params.id).pipe(
          Effect.map(
            readsWebsiteUrls(headers[Protocol.versionHeader]) ? (row) => row : legacySubscription
          ),
          Effect.mapError(() => new LibraryApi.SubscriptionNotFound())
        ),
      importOpml: ({ payload }) =>
        subscriptions
          .importOpml(payload.opml)
          .pipe(Effect.map((s) => new SubscriptionsApi.ImportSummary(s))),
      exportOpml: () => subscriptions.exportOpml
    })
  })
)

export const DirectoryHandlers = HttpApiBuilder.group(
  PodListApi,
  "directory",
  Effect.fn(function* (handlers) {
    const directory = yield* Directory
    return handlers.handleAll({
      search: ({ query }) =>
        directory
          .search(query.q)
          .pipe(Effect.map((results) => results.map((r) => new DirectoryApi.DirectoryResult(r))))
    })
  })
)

/** Only the Rust server knows which Device plays. Clients hide the feature here. */
export const PlayingHandlers = HttpApiBuilder.group(PodListApi, "playing", (handlers) =>
  handlers.handleAll({ playing: () => Effect.fail(new PlayingApi.PlayingNotAvailable({})) })
)

export const ReadHandlers = HttpApiBuilder.group(
  PodListApi,
  "reads",
  Effect.fn(function* (handlers) {
    const reads = yield* Reads.Reader
    return handlers.handleAll({
      view: ({ params, query, headers }) =>
        reads.view(params.id, query, readsEpisodeSubscriptionId(headers[Protocol.versionHeader])),
      filter: ({ payload, headers }) =>
        reads.filter(payload, readsEpisodeSubscriptionId(headers[Protocol.versionHeader])),
      search: ({ payload, headers }) =>
        reads.search(payload, readsEpisodeSubscriptionId(headers[Protocol.versionHeader])),
      counts: () => reads.counts,
      summaries: ({ payload, headers }) =>
        reads.summaries(
          payload.ids,
          Protocol.readerVersion(headers[Protocol.versionHeader]) >=
            Protocol.summarySubscriptionIdVersion
        ),
      episode: ({ params }) => reads.episode(params.id),
      subscriptions: ({ query }) => reads.subscriptions(query),
      subscription: ({ params }) => reads.subscription(params.id),
      stats: ({ params, query }) => reads.stats(params.kind, query),
      cursors: () => reads.cursors
    })
  })
).pipe(Layer.provide(Reads.layer))

// Buffer read JSON bodies once under a byte budget, before the API JSON codec.
// The request caches this bounded read; chunked and decompressed bodies get the same limit on
// decoded bytes as uncompressed Content-Length.
const ReadBodyLimit = HttpRouter.middleware((httpEffect) =>
  Effect.gen(function* () {
    const request = yield* HttpServerRequest.HttpServerRequest
    if (request.method === "POST" && request.url.startsWith("/api/reads/")) {
      if (
        request.headers["content-encoding"] === undefined &&
        Number(request.headers["content-length"]) > ReadsApi.queryLimits.bodyBytes
      ) {
        return HttpServerResponse.empty({ status: 413 })
      }
      const body = yield* request.arrayBuffer.pipe(
        Effect.provideService(
          HttpIncomingMessage.MaxBodySize,
          ByteSize.bytes(ReadsApi.queryLimits.bodyBytes)
        ),
        Effect.catch((error) =>
          HttpServerError.isHttpServerError(error) &&
          error.reason._tag === "RequestParseError" &&
          error.reason.reason !== "BodyTooLarge"
            ? Effect.fail(error)
            : Effect.succeed(undefined)
        )
      )
      if (body === undefined || body.byteLength > ReadsApi.queryLimits.bodyBytes) {
        return HttpServerResponse.empty({ status: 413 })
      }
    }
    return yield* httpEffect
  })
)

export const ApiRoutes = HttpApiBuilder.layer(
  PodListApi.annotate(OpenApi.Transform, () => openApiDocument()),
  {
    openapiPath: "/api/openapi.json"
  }
).pipe(
  Layer.provide([
    SystemHandlers,
    SyncHandlers,
    LibraryHandlers,
    SubscriptionsHandlers,
    DirectoryHandlers,
    PlayingHandlers,
    ReadHandlers
  ]),
  Layer.provide(ReadBodyLimit.layer)
)

export const serverRoutes = (options: {
  readonly artworkDir: string
  readonly webRoot?: string | undefined
}) => {
  const routes = Layer.mergeAll(
    ApiRoutes,
    LiveRoute,
    AudioRoute,
    ArtworkRoute(options.artworkDir),
    ConditionalGetLayer
  )
  return options.webRoot === undefined
    ? routes
    : Layer.mergeAll(routes, WebApp.route(options.webRoot))
}

import { Library as Domain } from "@podlist/domain"
import { Schema } from "effect"
import { HttpApiEndpoint, HttpApiGroup } from "effect/http-api"
import { versionHeaders } from "./Sync.ts"

/** A feed a refresh left alone because the Library's interval (or backoff) hasn't passed. */
export class SkippedFeed extends Schema.Class<SkippedFeed>("@podlist/api/SkippedFeed")({
  subscriptionId: Schema.String,
  /** When the feed was last checked, epoch milliseconds. */
  checkedAt: Schema.Int
}) {}

export class RefreshSummary extends Schema.Class<RefreshSummary>("@podlist/api/RefreshSummary")({
  checked: Schema.Int,
  updated: Schema.Int,
  notModified: Schema.Int,
  failed: Schema.Int,
  skipped: Schema.optionalKey(
    Schema.Array(SkippedFeed).annotate({
      description:
        "Present for protocol v8 or later. The active Subscriptions not checked because they weren't due, with when each was last checked. They don't count toward checked."
    })
  )
}) {}

export const RefreshResult = Schema.Union([
  Schema.TaggedStruct("NotModified", {}),
  Schema.TaggedStruct("Updated", { added: Schema.Int, changed: Schema.Int }),
  Schema.TaggedStruct("NotDue", { checkedAt: Schema.Int }).annotate({
    description:
      "Protocol v8 or later: the feed wasn't checked because the Library's interval (or backoff) hasn't passed. checkedAt is when it was last checked, epoch milliseconds. Older readers receive NotModified instead."
  })
])

export class FeedFailed extends Schema.TaggedError<FeedFailed>()(
  "FeedFailed",
  { message: Schema.String },
  { httpApiStatus: 502 }
) {}

export class SubscriptionNotFound extends Schema.TaggedError<SubscriptionNotFound>()(
  "SubscriptionNotFound",
  {},
  { httpApiStatus: 404 }
) {}

/** One page of catalogue rows changed after a cursor; ask again from `cursor` while `more`. */
export class CatalogueChanges extends Schema.Class<CatalogueChanges>(
  "@podlist/api/CatalogueChanges"
)({
  cursor: Schema.Int,
  subscriptions: Schema.Array(Domain.Subscription),
  episodes: Schema.Array(Domain.Episode),
  referencedSubscriptions: Schema.optionalKey(
    Schema.Array(Domain.Subscription).annotate({
      description:
        "Present for protocol v7 or later. Contains the Subscriptions referenced by Episodes on this page that are absent from subscriptions. These rows do not count toward the page limit or cursor."
    })
  ),
  more: Schema.Boolean
}) {}

const IntFromString = Schema.NumberFromString.pipe(Schema.check(Schema.isInt()))

export class EpisodeNotFound extends Schema.TaggedError<EpisodeNotFound>()(
  "EpisodeNotFound",
  {},
  { httpApiStatus: 404 }
) {}

/** The Episode's audio couldn't be read, so it may have Chapters. Ask again at the next play. */
export class ChaptersUnavailable extends Schema.TaggedError<ChaptersUnavailable>()(
  "ChaptersUnavailable",
  {},
  { httpApiStatus: 502 }
) {}

export class LibraryApi extends HttpApiGroup.make("library")
  .add(
    HttpApiEndpoint.get("chapters", "/episodes/:id/chapters", {
      params: { id: Schema.String },
      success: Schema.Array(Domain.Chapter),
      error: [EpisodeNotFound, ChaptersUnavailable]
    })
  )
  .add(
    HttpApiEndpoint.get("changes", "/library/changes", {
      query: { since: IntFromString, limit: Schema.optionalKey(IntFromString) },
      headers: versionHeaders,
      success: CatalogueChanges
    })
  )
  .add(
    HttpApiEndpoint.post("refreshAll", "/library/refresh", {
      headers: versionHeaders,
      success: RefreshSummary
    })
  )
  .add(
    HttpApiEndpoint.post("refreshSubscription", "/subscriptions/:id/refresh", {
      params: { id: Schema.String },
      headers: versionHeaders,
      query: {
        force: Schema.optionalKey(
          Schema.Literal("true").annotate({
            description:
              "Protocol v10 or later. Check this active feed now, even during the interval or failure backoff."
          })
        )
      },
      success: RefreshResult,
      error: [FeedFailed, SubscriptionNotFound]
    })
  ) {}

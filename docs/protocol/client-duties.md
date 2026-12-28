# Client duties

This is the implementation order and observable behavior for clients using <!-- BEGIN GENERATED CLIENT VERSION -->protocol version 14<!-- END GENERATED CLIENT VERSION -->. “Shared” means every client must preserve the contract. “Offline clients” means Android, the Apple apps and GPUI, which share the Rust core. “Browser adapter” identifies existing web implementation details which native clients should implement through platform APIs. The web client uses server reads and tab-memory pending edits. [Sources: platform plan](../plans/platform-clients.md), [ADR 0011](../adr/0011-a-client-per-platform-and-an-online-only-web-client.md), [API definitions](../../packages/api/src/index.ts), [client.rs](../../packages/core/src/sync/client.rs).

## 1. Establish the Device and connection

Shared: reach the single-user server through the user's Tailscale tailnet. Pair the client at `/devices`. Use a same-origin browser session or send the device bearer token only to the paired server. Use the server origin plus the `/api` paths in [openapi.json](../../packages/domain/protocol/openapi.json). GET `/api/health` reports `protocolVersion` and optionally the deployed release. Send the client protocol version in `x-podlist-protocol-version` on State sync, Library catalogue, Subscription, feed refresh, podcast preview and online Episode summary requests. Missing declarations mean v4. Gate edits by the server's version, pause on typed compatibility refusals or unknown discriminators, preserve queued edits/cursors, and show a persistent update message. Only manual retry or relaunch clears a compatibility pause. See the [versioned spec](README.md#version-negotiation). [ADR 0016](../adr/0016-device-pairing.md), [System.ts](../../packages/api/src/System.ts), [Http.ts](../../packages/server/src/Http.ts), [Transport.ts](../../packages/web/src/sync/Transport.ts).

Offline clients: create and durably store one opaque Device id for this installation, and reuse it after restarts. Before the first push or pull, POST `/api/devices` with id, nonempty name, kind and `registeredAt` in UTC epoch milliseconds. Persist successful registration; retry after failure. Registration by an existing id updates name and kind, preserving the original stored registration time. The server does not enforce registration before push, but the client workflow does it first. Device.kind accepts `pwa`, `desktop`, `android` and `web`. Android registers as `android`, the web client as `web`, and GPUI and the Apple apps as `desktop`. Only the carry-over from the retired PWA still sends `pwa`. [Device.ts](../../packages/domain/src/Device.ts), [client.rs](../../packages/core/src/sync/client.rs), [SyncStore.ts](../../packages/server/src/SyncStore.ts).

## 2. Persist edits and synchronize

Offline clients: make each State edit an Operation with a unique stable id, this Device id, a persistent increasing `sequence` starting at zero, `recordedAt` from this Device's clock, and a schema-valid change. In one local transaction, append it to a durable ordered outbox, advance the sequence, apply it optimistically, and persist State and indexes. Notify the UI and request sync after commit. Never regenerate ids when retrying. Keep confirmed server State separately from optimistic State. Missing targets are dropped by the rules, rather than turning into errors. [Operation.ts](../../packages/domain/src/Operation.ts), [State.ts](../../packages/domain/src/State.ts), [client.rs](../../packages/core/src/sync/client.rs), [StateStore.ts](../../packages/domain/src/StateStore.ts).

Perform a full sync in this order:

1. Register the Device if not registered. Snapshot the outbox in local sequence order. If nonempty, POST `/api/sync/push` with those exact operations. `accepted` counts previously unseen input ids; retries can legitimately return zero. Do not use the push cursor as the pull cursor: other Devices' earlier operations would be skipped. [client.rs](../../packages/core/src/sync/client.rs), [SyncStore.ts](../../packages/server/src/SyncStore.ts).
2. GET `/api/sync/pull?since=<last-user-cursor>` (zero initially). A nonpositive cursor yields the entire State as `snapshot` and no operations. Otherwise, replay returned operations in server order against confirmed State. Use a non-null snapshot as the confirmed State directly. The server returns all remaining operations without paging. Server intentions needing the Library are already expanded in that operation stream. [Sync.ts](../../packages/api/src/Sync.ts), [SyncStore.ts](../../packages/server/src/SyncStore.ts).
3. In one local transaction after a successful pull, remove only outbox entries in the sent snapshot, save confirmed State and the pull cursor, then rebuild optimistic State as confirmed plus all still-pending operations. Preserve edits recorded during network calls. A failed push or pull leaves pending work for retry, even if the server accepted a push whose response was lost. Deduplication by operation id prevents double counting Listening log amounts. [client.rs](../../packages/core/src/sync/client.rs), [State.ts](../../packages/domain/src/State.ts), [SyncStore.ts](../../packages/server/src/SyncStore.ts).
4. Independently GET `/api/library/changes?since=<last-Library-cursor>` (zero initially). Atomically upsert each page of Subscriptions and Episodes by id and persist that page's returned cursor. Repeat while `more` is true. Default page size is 500; the HTTP handler caps a supplied limit at 2000. Upsert rows from both `subscriptions` and `referencedSubscriptions` before Episode rows, preserve the user's State, and notify readers so Views re-evaluate. With pre-v7 servers, hold Episodes whose Subscription has yet to arrive and keep the saved cursor before any held Episodes. The cursor can advance by more than the row count; use the returned value. This stream reports inserts and updates, including Unsubscribe and Subscription overrides, without deletion tombstones. State can arrive before Episode metadata, so a missing Episode's details are temporary until the Library pull completes. An Episode's `chapters` are whatever the server had stored when that row last changed: the server caching chapters it fetched for `/api/episodes/{id}/chapters` is not a Library change and does not advance the cursor, so ask that endpoint when showing or playing an Episode whose own chapter cache is unfilled. [Catalogue.ts](../../packages/server/src/Catalogue.ts), [Http.ts](../../packages/server/src/Http.ts), [client.rs](../../packages/core/src/sync/client.rs), [Playback.ts](../../packages/web/src/playback/Playback.ts).

Android and Mac replay the Library catalogue once on upgrade to v6. A supplied `websiteUrl` updates the cached publisher link. Explicit null clears the link, and an omitted key preserves it. [Protocol spec](README.md#publisher-links-in-the-library).

Offline clients should preserve the current triggers using platform lifecycle/network callbacks: sync immediately on startup, after edits, when connectivity returns, when the client becomes visible/foreground, and periodically while running. The existing scheduler waits for an edit/network/visible trigger or a one-minute timeout, waits two seconds for the burst to settle, clears queued triggers, then syncs. This is a timeout after the preceding sync, not a fixed wall-clock schedule. It coalesces triggers rather than running a request for every edit. [client.rs](../../packages/core/src/sync/client.rs).

Android applies [bounded retry delays](../../apps/android/README.md#connection-and-sync) after a failed server pass. It queues edits and playback changes locally during the delay. Manual retry, foreground entry and reconnect can interrupt it. The first successful pass restores the regular polling interval.

On transport failure, keep local edits and downloads usable, retain pending operations and both cursors, expose the sync error, and retry on the next trigger/periodic pass. If State sync succeeded but Library sync failed, keep the committed State sync and resume Library paging from its last committed page. There is no exponential retry backoff and no special conflict-status protocol. The browser transport maps request/decode failures to Offline. Discovery, Subscribe, Unsubscribe, OPML import, refresh and uncached Chapter resolution need the server; these are HTTP requests, not queued State operations. [client.rs](../../packages/core/src/sync/client.rs), [Transport.ts](../../packages/web/src/sync/Transport.ts), [LibraryClient.ts](../../packages/web/src/library/LibraryClient.ts), [API definitions](../../packages/api/src/index.ts), [SyncIndicator.tsx](../../packages/web/src/components/shell/SyncIndicator.tsx).

Browser adapter only: DOM `online` and `visibilitychange` callbacks drive the above triggers. The web client uses server APIs and browser-profile sequence allocation. [main.tsx](../../packages/web/src/main.tsx), [ADR 0011](../adr/0011-a-client-per-platform-and-an-online-only-web-client.md).

Scheduled checks and Refresh All use the synced `feedRefreshMinutes` (default 30, minimum 30) with failure backoff. This includes a pull on a View or the Library. In the browser, Refresh on a Library row or podcast page and a pull on that podcast use the v10 `force=true` override. Other single-feed checks follow the interval. A new Subscription is checked immediately. The server reports skipped feeds so clients can show when each was checked. Standalone Devices apply the interval themselves. See the [feed check interval](README.md#feed-check-interval) and the [polling vectors](../../packages/domain/protocol/feed-polling.json). [Poller.ts](../../packages/server/src/Poller.ts), [FeedPolling.ts](../../packages/feeds/src/FeedPolling.ts), [standalone.rs](../../packages/core/src/sync/standalone.rs).

Decode an OPML file in the encoding its XML declaration names (a UTF-8 or UTF-16 byte order mark takes precedence, and a file with no declaration is UTF-8), and reject the file if its bytes are invalid for that encoding or the encoding is unsupported. Validate the entire OPML document before subscribing to any feed. If it is malformed, reject the file and explain the problem in plain language. Read feed addresses from outlines under the OPML body in document order. Trim each address, skip empty addresses, and keep the first occurrence of each trimmed address.

### Play choices from before they were shared

Since protocol 13, "Play puts an Episode", "Playing from a Playlist" and "Resume with
context" are in State as `playChoices`. Go by `settle(shared, own).now` everywhere, where
`own` holds only the choices a person had changed on this Device, never a default nobody
touched. Rust, Swift, Kotlin and TypeScript share this function
([play-choices.json](../../packages/domain/protocol/play-choices.json)).

1. While the server is older than 13, or was never reached since the update: write changes to `own`, and nothing else.
2. After a complete pull from a server of version 13 (or at once on a Standalone Device): call `settle`. If it has a `carry`, record `SetPlayChoices` with it and `ifUnset: true`, once.
3. After that operation was acknowledged and pulled back, call `settle` again. It has no `carry` now. Delete `own`, and if anything was `replaced`, say so once: "Play puts an Episode is now At the top, as on your other devices".
4. From then on, a change in Settings records `SetPlayChoices` with only that field and `ifUnset: false`. Offline that waits in the outbox like any edit.

## 3. Report Position and Played

Shared: Position is per Entry, not per Episode. Use the Active Playlist's Cursor and Entry Position when loading. Switching Playlists resumes its own Cursor. The current Device keeps its loaded Episode while playing (and while holding an Episode already Played but not ended), even if sync changes the Active Playlist/Cursor; paused playback follows State again. Global Playback Settings apply with per-Subscription keys overriding only the keys present. A speed picked in the player is saved for all podcasts, as `speed` in `SetPlaybackSettings`. The second choice there is this podcast, which saves it in `SetSubscriptionOverrides`. If this podcast already has its own speed, say so when all podcasts is chosen, because that one still applies to it. A speed that came along when playback moved from another Device counts for the loaded Episode only and is not saved. [Playback.ts](../../packages/web/src/playback/Playback.ts), [playbackSettings.ts](../../packages/web/src/lib/playbackSettings.ts), [PlaybackSettings.ts](../../packages/domain/src/PlaybackSettings.ts).

Shared reporting behavior: while playing, report on a Position event if at least 15 seconds have passed since the preceding report. Also flush on pause, before changing the loaded Entry, before and after an explicit seek, before speed changes, on finishing and audio end, and when the app is hidden/leaves the page. Use the platform background/lifecycle equivalents in native clients. A report with less than one second of Position movement is suppressed unless it has pending listening amounts. Seek clamps to zero and known duration, flushes preceding listening, resets the measurement boundary and reports the new Position without counting the seek. `listenedAt` is the reporting Device's current epoch milliseconds; strictly newer listen time wins, and equal listen time uses arrival order. Timeline sampling is separately limited to one minute per Episode. Browser lifecycle flushing is best effort, not a guaranteed upload at shutdown. [Playback.ts](../../packages/web/src/playback/Playback.ts), [State.ts](../../packages/domain/src/State.ts), [TimelineRules.ts](../../packages/domain/src/TimelineRules.ts).

On a Position event, mark Played once Position is at least `max(0, duration - threshold)`; threshold is the Subscription override or 30 seconds if null. Zero override means reaching the end, not using the default. Unknown duration cannot finish by this check; audio Ended still finishes. Very short Episodes can satisfy the threshold at Position zero. Send the last Position/listening report before `FinishEntry` with the Episode and Playlist IDs. This requires [protocol 14](README.md#rewind-beyond-500-finishes). Use the complete stored History for Rewind and show at most the first 500 finishes in History. Clear on Played, History and Cursor changes follow the shared rules. Continue the last seconds of this Episode after it becomes Played; do not immediately start the next Entry at the threshold. Once the actual end or skip-outro boundary is reached, advance to the Cursor's Entry unless the sleep timer stops playback. Intro/outro skipping uses global/Subscription Playback Settings. [PlayedRules.ts](../../packages/domain/src/PlayedRules.ts), [Playback.ts](../../packages/web/src/playback/Playback.ts), [Listening/threshold vectors](../../packages/domain/protocol/listening.json).

After Played, the Entry may be removed or reset. Do not send subsequent Position reports that move it back into the Episode; send pending listening using RecordListening until the loaded Episode ends. MarkPlayed from a person uses source User, which creates no History. MarkUnplayed clears the Episode fact without restoring removed Entries. [Playback.ts](../../packages/web/src/playback/Playback.ts), [PlayedRules.ts](../../packages/domain/src/PlayedRules.ts), [State.ts](../../packages/domain/src/State.ts).

## 4. Measure and report the Listening log

Shared: count listening only between Position events while playing. For before/after samples, compute elapsed wall seconds and forward audio Position delta divided by the current speed. Reject nonpositive elapsed, gaps over 30 seconds, nonpositive progress, invalid speed, or progress greater than elapsed plus one second of jitter. Otherwise count `min(elapsed, progress)` seconds. A forward seek small enough to fall inside the jitter tolerance is indistinguishable from listening unless the Player emits a discontinuity. Paused Position events never count. A Playing event seeds the boundary with the current Position and clock time. Pause, failure, explicit seek, Player discontinuity (including buffering and external seeking/rate changes), speed change and loading another Entry clear the boundary. After clearing, the first Position event while playing establishes it without counting, unless a Playing event has already seeded it. [Listening.ts](../../packages/domain/src/Listening.ts), [Playback.ts](../../packages/web/src/playback/Playback.ts), [Player.ts](../../packages/web/src/platform/Player.ts).

Until the Episode row supplies a Subscription id, Position events do not contribute listening amounts. Attribute accepted seconds to the loaded Episode's Subscription and the listening Device's local calendar date. Take its UTC-minus-local offset at the ending sample. Attribute accepted time to the interval ending at that sample (`end - acceptedSeconds` through `end`); split at local midnight using that offset. Exactly ending at midnight contributes to the preceding day only. Capture the day string `YYYY-MM-DD` on the Device; never reinterpret it using the server timezone on replay. No timezone name is stored. If an offset changes between samples (travel or daylight saving), the ending offset applies to the whole interval; no historical timezone transition is reconstructed. Wall-clock jumps are subject to the same gap/jump rejection. [Listening.ts](../../packages/domain/src/Listening.ts), [Playback.ts](../../packages/web/src/playback/Playback.ts), [measurement vectors](../../packages/domain/protocol/listening.json).

Accumulate pending amounts by day and Subscription, attach them to ReportPosition, and clear them only by durably recording that operation locally. After Played use RecordListening. Distinct Devices contribute independently, including simultaneous listening; retries reuse operation ids. A stale Position, removed Entry or removed Playlist does not discard listening amounts. Rewind, Unplayed and Trash expiry never subtract listening time. Do not backfill Listening log from History or Timeline; a crash can lose the unreported tail. [Playback.ts](../../packages/web/src/playback/Playback.ts), [State.ts](../../packages/domain/src/State.ts), [Listening.ts](../../packages/domain/src/Listening.ts), [ADR 0010](../adr/0010-permanent-listening-log.md).

For Listening stats, time listened is permanent, but Episodes finished is the current Playback-source Played facts for Episodes with a stored Episode row, grouped by Played date, excluding manual marks. Episodes finished keeps counting podcasts the listener has unsubscribed from: stored Episode rows count without applying View Library visibility. Unplayed and Rewind can reduce that count. Weeks start Monday; a Listening streak may end today or yesterday. Periods use the viewing Device's calendar. Weekly/monthly totals exclude dates later than today, while all-time time listened and top podcasts include amounts already reported by a Device on tomorrow's date. [Listening.ts](../../packages/domain/src/Listening.ts), [data.ts](../../packages/web/src/app/data.ts), [listening-stats.tsx](../../packages/web/src/routes/listening-stats.tsx), [ADR 0010](../adr/0010-permanent-listening-log.md).

## 5. Select audio sources

Shared: prefer a stored download on this Device. Otherwise use the Episode's `audioUrl` from the local Library, with `/api/episodes/{id}/audio` as the server fallback. Direct streaming must work when the server is unreachable but the podcast host is reachable. If the Library row has not arrived, the current implementation uses the proxy URL until the Episode metadata arrives. Keep Position and speed when trying a fallback, and try each candidate once per load. Report an error after all candidates fail; explicit retry starts a fresh load at the current Entry Position. [ADR 0009](../adr/0009-stream-direct-from-podcast-hosts.md), [runtime.ts](../../packages/web/src/app/runtime.ts), [Playback.ts](../../packages/web/src/playback/Playback.ts), [Player.ts](../../packages/web/src/platform/Player.ts).

The browser adapter's exact candidate order is:

| Input | Candidates in order |
| --- | --- |
| Stored `blob:` URL | Stored URL only, with requested Volume Boost |
| No distinct proxy URL | Input URL only, with requested Volume Boost |
| Direct URL, Volume Boost off | Direct without boost, then proxy without boost |
| Direct URL, Volume Boost on | Proxy with boost, then direct without boost |

Each source gets a fresh audio element. Preserve Position and rate on fallback after media error, non-autoplay play rejection or a ten-second loading timeout while play is wanted. A browser NotAllowedError does not switch sources; user interaction is needed. HTTP media on an HTTPS page can fail as mixed content, advancing to the proxy by the same error path. **The proxy-first Volume Boost exception is web-specific:** Web Audio can silence cross-origin audio without CORS, so the direct fallback uses a fresh element without boost and explains “Playing directly without Volume Boost.” Native audio engines need not route through the server just to boost volume. [Player.ts](../../packages/web/src/platform/Player.ts), [ADR 0009](../adr/0009-stream-direct-from-podcast-hosts.md).

For downloads, try the host URL first, then the server proxy on transfer failure (skip repeating an identical URL). Commit only complete files; incomplete transfers must not appear as stored downloads. The web client has no downloads. [ADR 0009](../adr/0009-stream-direct-from-podcast-hosts.md).

The server audio proxy looks up the Episode id, follows that Episode's host redirects, forwards Range/If-Range and conditional request headers, and passes through status/body and selected audio/cache headers. It is not an arbitrary URL proxy. Use the generated OpenAPI for parameters, response schemas, refresh, Chapters, Directory, OPML and Artwork endpoints. Artwork proxy accepts only HTTP(S) Artwork in the Library (or its cache) and returns resized WebP. [Media.ts](../../packages/server/src/Media.ts), [Artwork.ts](../../packages/server/src/Artwork.ts), [OpenApi.ts](../../packages/api/src/OpenApi.ts).

## 6. Apply this Device's Download Rules

Offline clients: Download Rules are keyed by Subscription and Device; never execute another Device's rule. No rule means Stream (`never`), which fetches nothing. Unsubscribe does not itself remove downloads on any Device. `onEntry` fetches Unplayed Episodes that are an Entry in any Playlist outside Trash. `allNew` does that too, plus Unplayed Episodes whose Published time is at least this rule's synced `since`, newest Published first, limited by `keepAtMost` if non-null. Entry downloads are outside that cap. Entering All New from Stream, Entries or no rule sets `since` to that SetDownloadRule operation’s `recordedAt`; leaving clears it. Cap edits while staying in All New preserve it. The reducer derives it rather than trusting the incoming rule’s `since`, and arrival order wins. The optional activation time is synced with the Subscription/Device pair, so other Devices editing that pair, snapshots, duplicate delivery and off/on changes batched in one sync agree. For legacy All New rules without `since`, preserve this Device’s local `ruleSince` (or initialize it on first observation) until a mode transition. Remove obsolete local dates after leaving All New; new activations always use the synced date. There is no explicit secondary ordering on equal Published times for this cap. [Device.ts](../../packages/domain/src/Device.ts), [Subscriptions.ts](../../packages/server/src/Subscriptions.ts), [DownloadPlanner.ts](../../packages/domain/src/DownloadPlanner.ts).

A rule-owned stored download is discarded when no rule wants it (for example Played, no longer an Entry under `onEntry`, or outside the `allNew` cap). A Starred Episode's stored download is never automatically discarded. Manual Downloads are outside all rule cleanup and caps; only explicit removal deletes them. A Star does not itself request a download and does not prevent Clear on Played. `allNew` can retain an Episode with no Entry, so the domain shorthand “discarded once no longer an Entry” is not an unconditional rule for `allNew` or Manual Downloads. [DownloadPlanner.ts](../../packages/domain/src/DownloadPlanner.ts), [PlayedRules.ts](../../packages/domain/src/PlayedRules.ts), [CONTEXT.md](../../CONTEXT.md).

The worker reacts directly to Library invalidation as well as State/download-status changes, debounces one second and starts at most two transfers concurrently. A newly Published Episode can therefore start an All New download without an unrelated State/status emission. Failed downloads remain failed until cancellation/explicit retry; rule evaluation excludes Episodes already in the status map. Failed-transfer retry policy is unchanged and outside this work. Native scheduling can use platform background download services; preserve selection, caps, Star protection and Manual Download ownership. [downloads.rs](../../packages/core/src/domain/downloads.rs).

The shared offline-client SQL covers the outbox, sync metadata and completed download records. Each platform owns transfer recovery. Apple keeps pending and failed requests in its download manifest, and Android uses WorkManager. Standalone feed state and the local Operation journal follow ADR 0012 on all offline clients. The first two client migrations also stay in [LocalDb.ts](../../packages/web/src/platform/LocalDb.ts), which reads an old PWA's database, and the native tests compare against it. [Apple download store](../../apps/apple/Sources/PodListData/DownloadStore.swift), [Android downloads](../../apps/android/app/src/main/kotlin/app/podlist/AndroidDownloads.kt).

## Settled behavior and remaining native decision

Mentions ignores case and accents using the pinned Unicode 17 algorithm described in the [View contract](README.md#view-evaluation-without-sql); maintain folded title/show-notes/podcast-name columns on every Library insert or text update. Run shared migration 4, including its transactional backfill, before evaluating Views on an existing database. No ICU or registered SQL function is required.

The owner settled these existing behaviors on 9 November 2026: LastDays includes future Published dates; equal-time Position ties use arrival order while the Timeline keeps the first nearby sample; whitespace-only Mentions matches everything; there is no positive In any Playlist filter; tied Published ordering in server Subscription expansion and All New caps has no secondary ordering. Episodes finished continues including stored Episodes of removed Subscriptions. The ending timezone offset still applies to a whole listening sample, and unannounced small seeks within one second of jitter can count. [contract decisions](README.md#fixes-and-decisions-recorded-by-phase-0), [Listening.ts](../../packages/domain/src/Listening.ts), [SyncStore.ts](../../packages/server/src/SyncStore.ts).

Device.kind includes `android` for Android sync and `web` for one Device per browser profile. No Apple values are added. Browser tabs share the profile id and coordinate operation sequences. The optional synced Download Rule `since` is additive; protocol version stays 4, with legacy-rule behavior specified above. All clients need the updated behavior to pass the regenerated vectors.

## Online reads and notifications

The web read contract lives in the generated OpenAPI. `/api/reads` serves Views,
filters, Search, counts, Episode metadata, Subscription summaries and Listening
metadata. Pages default to 100 rows and allow 1–200. Reuse the opaque continuation
with the same query and page size. View limits apply across pages and to counts.
Relative dates stay fixed for the continuation. Restart on `409 ReadChanged`.
Tokens also expire when the server restarts. Listening metadata includes removed
Subscriptions and all stored Episodes. Compute Listening stats on the viewing Device.

Use the `/api/live?state=<last>&library=<last>` WebSocket. A browser uses it from the
same origin, and the server checks Origin before the upgrade. An app sends its Device
token as for HTTP, with the server's own origin or, since version 13, none.
Apps connect only while on screen or playing, check the server's certificate exactly as
for HTTP, and keep polling when there is no connection. The shared library does all
that ([playing.rs](../../packages/core/src/sync/playing.rs)). It immediately sends current `{ state, library,
reset }` cursors, then changes and heartbeats. Messages coalesce missed changes.
Refresh State and affected reads on reconnect and tab return. If reset is true,
pull State from zero. Ignore a message with a `_tag` you don't know. Fall back to polling `/api/live/cursors` if the socket cannot
connect. Both transports require a paired device.

## One Device plays at a time

Since version 13 a client says what it plays, asks before it starts while another
Device plays, and stops when playback moves away. The shared library has the rules and
the connection. [What an app has to do](../design/playing-across-devices.md#what-an-app-has-to-do)
lists the exact calls. A client may start sound only when it is told to `Start`.
Position, Played and Listening reports stay as they are above: only the Device that
sounds sends them, also while another controls it.

Successful pushes include `acknowledged` operation ids, including duplicate retries.
Only `accepted` counts new intentions. Older servers can omit `acknowledged`.
Keep operation ids unchanged when a response is lost or delivery is uncertain.

## Online web lifetime

Web registers one `web` Device per browser profile and origin. IndexedDB stores only
its opaque id, registration time and next sequence. Read/write transactions reserve
sequences across tabs. No pending Operation or State is stored there.

Web uses server reads instead of the Library replication stream. WebSocket messages
refresh changed reads and State. Reconnect and tab return force catch-up. Polling
continues while the socket is unavailable. A reset requests State from zero.

Web `record` accepts an optimistic edit into tab memory. Failed deliveries stay
pending with Retry and the same Operation ids. New user edits are disabled while
known offline. Position and Listening reports can keep the playing tail pending.
Acceptance into this memory replaces the offline client's persistence boundary for
clearing measured amounts. Closing the tab drops unsent work. `beforeunload` asks
before that loss. Lifecycle reporting remains best effort.

Playback uses the same Position, Played, Listening, Chapters and audio-source rules.
Web has no downloads or Download Rules. Play in one tab pauses peer tabs through
`BroadcastChannel`, using the normal pause/report path. Other Devices follow
[one Device plays at a time](#one-device-plays-at-a-time).

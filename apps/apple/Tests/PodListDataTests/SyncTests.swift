import Foundation
import Testing
import PodListDomain
import struct PodListDomain.Operation
@testable import PodListData
import ProtocolTestSupport

private struct Offline: Error {}
private struct Request: Equatable, Sendable { let method: String; let path: String; let body: String? }
private struct Step: Sendable {
    enum Reply: Sendable { case text(String), echo, offline, updateRequired, unsupportedOperation }
    let path: String
    let reply: Reply
    let before: (@Sendable () async throws -> Void)?
    init(_ path: String, _ reply: Reply, before: (@Sendable () async throws -> Void)? = nil) { self.path = path; self.reply = reply; self.before = before }
}
private actor ScriptedTransport: SyncTransport {
    private var steps: [Step]
    private(set) var requests: [Request] = []
    init(_ steps: [Step]) { self.steps = steps }
    func request(method: String, path: String, body: String?) async throws -> String {
        requests.append(Request(method: method, path: path, body: body))
        let step = try #require(steps.first, "Unexpected request \(path)")
        steps.removeFirst()
        #expect(path == step.path)
        if let before = step.before { try await before() }
        switch step.reply {
        case let .text(text): return text
        case .echo: return try #require(body)
        case .offline: throw Offline()
        case .updateRequired: throw SyncCompatibilityFailure("UpdateRequired", minimumProtocolVersion: 6)
        case .unsupportedOperation: throw SyncCompatibilityFailure("UnsupportedOperation", serverProtocolVersion: 4)
        }
    }
    func assertFinished() { #expect(steps.isEmpty) }
}
private actor Flag {
    private(set) var value = false
    func set() { value = true }
}
private func library(_ cursor: Int64 = 0, subscriptions: [Subscription] = [], episodes: [Episode] = [], more: Bool = false) throws -> Step.Reply {
    .text(try ProtocolJSON.encode(LibraryPage(cursor: cursor, subscriptions: subscriptions, episodes: episodes, more: more)))
}
private func pull(_ cursor: Int64, snapshot: State? = nil, operations: [Operation] = []) throws -> Step.Reply {
    .text(try ProtocolJSON.encode(PullPage(cursor: cursor, snapshot: snapshot, operations: operations)))
}
private func subscription() -> Subscription {
    Subscription(id: "s", feedUrl: "https://test/feed", title: "Podcast", author: nil, description: nil, artwork: nil,
                 subscribedAt: 0, unsubscribedAt: 5, playedThreshold: nil, playbackSettings: .init())
}
private func episode() -> Episode {
    Episode(id: "e", subscriptionId: "s", guid: "guid", title: "Episode", description: "", published: 1,
            duration: 60, audioUrl: "https://test/audio", artwork: nil, chapters: [], audioUpdatedAt: nil)
}

@Test func syncKeepsDefaultAtomicPagesDuringPlaybackWithoutContention() async throws {
    let db = try LocalDatabase(path: ":memory:")
    try await db.ensureState()
    let transport = try ScriptedTransport([
        Step("/api/devices", .echo),
        Step("/api/sync/pull?since=0", pull(0), before: {
            try await db.record(.addEntry(playlistId: defaultPlaylistId, episodeId: "e", placement: .last), at: 1)
            try await db.recordPlaybackReport([
                .reportPosition(playlistId: defaultPlaylistId, episodeId: "e", position: 7, listenedAt: 1)
            ], at: 1, isPlaying: true)
        }),
        Step("/api/library/changes?since=0", library(1, subscriptions: [subscription()], episodes: [episode()], more: true)),
        Step("/api/library/changes?since=1", library(2), before: {
            let hasEpisode = try await db.hasEpisode(id: "e")
            let progress = try await db.catalogueProgress()
            let complete = try await db.initialCatalogueComplete()
            #expect(hasEpisode)
            #expect(progress.cursor == 1)
            #expect(!complete)
        })
    ])
    try await SyncClient(db: db, transport: transport).sync()
    await transport.assertFinished()
    #expect(try await db.catalogueProgress().cursor == 2)
    #expect(try await db.initialCatalogueComplete())
    #expect(try await db.loadState().playlists.first?.entries.first?.position == 7)
}

@Test func purgeRequiresAnExplicitServerCapabilityBeforeItCanEnterTheOutbox() async throws {
    let db = try LocalDatabase(path: ":memory:")
    try await db.ensureState()
    try await db.recordAll([.createPlaylist(playlistId: "p", name: "Trash", clearOnPlayed: false), .deletePlaylist(playlistId: "p")], at: 1)
    let before = try await db.loadState(), pending = try await db.outbox()
    // v3/v4 cannot accept a v5 operation, regardless of old extension lists.
    let transport = ScriptedTransport([
        Step("/api/health", .text(#"{"status":"ok","protocolVersion":4}"#)),
        Step("/api/health", .text(#"{"status":"ok","protocolVersion":3}"#)),
        Step("/api/health", .text(#"{"status":"ok","protocolVersion":5}"#)),
        Step("/api/health", .offline)
    ])
    let client = SyncClient(db: db, transport: transport)
    for _ in 0..<2 {
        await #expect(throws: SyncCompatibilityFailure.self) { try await client.requirePurgePlaylistSupport() }
        await #expect(throws: ServerVersionRequired(minimum: 5)) { try await db.purgePlaylist("p", at: 2) }
        // Even a generic multi-edit cannot bypass the check or partially commit.
        await #expect(throws: ServerVersionRequired(minimum: 5)) {
            try await db.recordAll([.setStar(episodeId: "a", starred: true), .purgePlaylist(playlistId: "p")], at: 2)
        }
        #expect(try await db.loadState() == before)
        #expect(try await db.outbox() == pending)
    }
    try await client.requirePurgePlaylistSupport()
    try await db.purgePlaylist("p", at: 2)
    #expect(try await db.loadState().trash?.isEmpty == true)
    #expect(try await db.outbox().last?.change == .purgePlaylist(playlistId: "p"))
    await #expect(throws: Offline.self) { try await client.requirePurgePlaylistSupport() }
    #expect(try await db.getMeta("serverProtocolVersion") == "5")
    await transport.assertFinished()
}

@Test func audioChoicesSurviveRestartAndRequireACompatibleServer() async throws {
    let directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: directory) }
    let path = directory.appendingPathComponent("library.sqlite").path
    let defaults = Change.setAudioSettings(subscriptionId: nil, settings: .init(
        trimSilence: .balanced, normalizeVolume: true, enhanceSpeech: .light, monoAudio: true))
    let local = Change.setAudioSettings(subscriptionId: "show", settings: .init(
        trimSilence: .off, normalizeVolume: false, monoAudio: false))
    do {
        let db = try LocalDatabase(path: path)
        try await db.ensureState()
        try await db.setMeta("registered", "true")
        try await db.setMeta("serverProtocolVersion", "11")
        await #expect(throws: ServerVersionRequired(minimum: 12)) {
            _ = try await db.record(defaults, at: 1)
        }
        #expect(try await db.loadState().audioSettings == nil)
        #expect(try await db.outbox().isEmpty)
        try await db.setMeta("serverProtocolVersion", "12")
        _ = try await db.recordAll([defaults, local, .setPlaybackSettings(settings: .init(
            speed: 1.2, skipIntro: 10, skipOutro: 5, volumeBoost: true))], at: 2)
    }
    let db = try LocalDatabase(path: path)
    let state = try await db.loadState()
    let audio = try #require(state.audioSettings)
    let boost = state.playbackSettings.volumeBoost
    let show = audio.resolve("show", legacyBoost: boost)
    let other = audio.resolve("other", legacyBoost: boost)
    #expect(show.trimSilence == .off && show.enhanceSpeech == .light)
    #expect(!show.monoAudio && !show.normalizeVolume && show.volumeBoost)
    #expect(other.trimSilence == .balanced && other.monoAudio)
    #expect(other.normalizeVolume && !other.volumeBoost)
    let reset = Change.setAudioSettings(subscriptionId: "show", settings: .init())
    #expect(EditUndo.inverse(state, change: reset, at: 3) == [local])
    _ = try await db.record(reset, at: 3)
    #expect(try await db.loadState().audioSettings?.resolve("show", legacyBoost: boost) == other)
}

@Test func queuedPurgeWaitsForASupportingServerWithoutSendingAnInvalidBatch() async throws {
    let db = try LocalDatabase(path: ":memory:")
    try await db.ensureState(); try await db.setMeta("registered", "true")
    try await db.setMeta("serverProtocolVersion", "5")
    let pending = try await db.recordAll([.purgePlaylist(playlistId: "p"), .setStar(episodeId: "a", starred: true)], at: 1)
    let transport = try ScriptedTransport([
        Step("/api/health", .text(#"{"status":"ok","protocolVersion":4}"#)),
        Step("/api/library/changes?since=0", library(5)),
        Step("/api/health", .text(#"{"status":"ok","protocolVersion":5}"#)),
        Step("/api/sync/push", .text(#"{"cursor":2,"accepted":2}"#)),
        Step("/api/sync/pull?since=0", pull(2, snapshot: StateRules.replay(.initial(), operations: pending).state)),
        Step("/api/library/changes?since=5", library(5))
    ])
    let client = SyncClient(db: db, transport: transport)
    await #expect(throws: SyncCompatibilityFailure.self) { try await client.sync() }
    #expect(try await db.outbox() == pending)
    #expect(try await db.getMeta("userCursor") == nil)
    #expect(try await db.getMeta("catalogueCursor") == "5")
    #expect(await transport.requests.allSatisfy { $0.path != "/api/sync/push" })
    await client.retry()
    try await client.sync()
    #expect(try await db.outbox().isEmpty)
    #expect(try await db.loadState().episodeStates["a"]?.starred == true)
    await transport.assertFinished()
}

@Test func standalonePurgeNeedsNoServerAndNeverQueuesAnOutboxOperation() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    try await db.ensureState()
    try await db.recordAll([.createPlaylist(playlistId: "p", name: "Trash", clearOnPlayed: false), .deletePlaylist(playlistId: "p")], at: 1)
    try await db.purgePlaylist("p", at: 2)
    #expect(try await db.loadState().trash?.isEmpty == true)
    #expect(try await db.outbox().isEmpty)
}

@Test func registrationRetriesDurableDevice() async throws {
    let db = try LocalDatabase(path: ":memory:")
    try await db.ensureState()
    let transport = try ScriptedTransport([
        Step("/api/devices", .offline), Step("/api/devices", .echo),
        Step("/api/sync/pull?since=0", pull(2, snapshot: .initial())), Step("/api/library/changes?since=0", library(9))
    ])
    let sync = SyncClient(db: db, transport: transport)
    await #expect(throws: Offline.self) { try await sync.sync() }
    #expect(try await db.getMeta("registered") == nil)
    #expect(await transport.requests.count == 1)
    try await sync.sync()
    let requests = await transport.requests
    #expect(requests[0] == requests[1])
    let device = try ProtocolJSON.decode(Device.self, from: #require(requests[1].body))
    #expect(device.kind == .desktop)
    #expect(try await db.getMeta("userCursor") == "2")
    #expect(try await db.getMeta("catalogueCursor") == "9")
    await transport.assertFinished()
}

@Test func stateFailureReportedBeforeIndependentLibrarySync() async throws {
    let db = try LocalDatabase(path: ":memory:")
    try await db.ensureState(); try await db.setMeta("registered", "true")
    let flag = Flag()
    let transport = try ScriptedTransport([
        Step("/api/sync/pull?since=0", .offline),
        Step("/api/library/changes?since=0", library(18), before: { #expect(await flag.value) })
    ])
    let sync = SyncClient(db: db, transport: transport, onFailure: { _ in await flag.set() })
    await #expect(throws: Offline.self) { try await sync.sync() }
    #expect(try await db.getMeta("catalogueCursor") == "18")
    #expect(try await db.getMeta("userCursor") == nil)
    await transport.assertFinished()
}

@Test func lostPushRetriesExactSnapshotAndRetainsConcurrentEdit() async throws {
    let db = try LocalDatabase(path: ":memory:")
    try await db.ensureState()
    let first = try await db.record(.setStar(episodeId: "a", starred: true), at: 1, id: "first")
    let confirmed = StateRules.apply(.initial(), change: first.change, at: 1)
    let transport = try ScriptedTransport([
        Step("/api/devices", .echo), Step("/api/sync/push", .offline), Step("/api/library/changes?since=0", library()),
        Step("/api/sync/push", .text(#"{"cursor":999,"accepted":0}"#)),
        Step("/api/sync/pull?since=0", pull(8, snapshot: confirmed), before: {
            try await db.record(.setStar(episodeId: "b", starred: true), at: 2, id: "second")
        }),
        Step("/api/library/changes?since=0", library())
    ])
    let sync = SyncClient(db: db, transport: transport)
    await #expect(throws: Offline.self) { try await sync.sync() }
    #expect(try await db.outbox() == [first])
    #expect(try await db.getMeta("userCursor") == nil)
    try await sync.sync()
    let pushes = await transport.requests.filter { $0.path == "/api/sync/push" }
    #expect(pushes.count == 2)
    #expect(pushes[0] == pushes[1])
    #expect(try await db.outbox().map(\.id) == ["second"])
    #expect(try await db.getMeta("userCursor") == "8")
    #expect(try await db.loadState().episodeStates["b"]?.starred == true)
    #expect(try await db.confirmedState()?.episodeStates["b"] == nil)
    await transport.assertFinished()
}

@Test func episodesWaitForLaterSubscriptionAndRefetchAfterFailure() async throws {
    let db = try LocalDatabase(path: ":memory:")
    try await db.ensureState()
    let transport = try ScriptedTransport([
        Step("/api/devices", .echo), Step("/api/sync/pull?since=0", pull(5, snapshot: .initial())),
        Step("/api/library/changes?since=0", library(17, episodes: [episode()], more: true)), Step("/api/library/changes?since=17", .offline),
        Step("/api/sync/pull?since=5", pull(5)), Step("/api/library/changes?since=0", library(17, episodes: [episode()], more: true)),
        Step("/api/library/changes?since=17", library(18, subscriptions: [subscription()]))
    ])
    await #expect(throws: Offline.self) { try await SyncClient(db: db, transport: transport).sync() }
    #expect(try await db.getMeta("catalogueCursor") == nil)
    #expect(try await db.initialCatalogueComplete() == false)
    #expect(try await db.query("SELECT id FROM episode").isEmpty)
    try await SyncClient(db: db, transport: transport).sync()
    #expect(try await db.getMeta("catalogueCursor") == "18")
    #expect(try await db.initialCatalogueComplete())
    #expect(try await db.query("SELECT id FROM episode").count == 1)
    #expect(await transport.requests.filter { $0.path == "/api/library/changes?since=0" }.count == 2)
    await transport.assertFinished()
}

@Test func libraryPageWithReferencedSubscriptionCommitsBeforeLaterUnsubscribePage() async throws {
    let db = try LocalDatabase(path: ":memory:")
    try await db.ensureState()
    let fixture = try Fixtures.document("catalogue-pages.json")
    #expect(fixture["protocolVersion"].int == SyncProtocol.version)
    let pages = try fixture["pages"].array.map { try ProtocolJSON.encode($0) }
    let transport = try ScriptedTransport([
        Step("/api/devices", .echo), Step("/api/sync/pull?since=0", pull(5, snapshot: .initial())),
        Step("/api/library/changes?since=0", .text(pages[0])), Step("/api/library/changes?since=17", .offline),
        Step("/api/sync/pull?since=5", pull(5)), Step("/api/library/changes?since=17", .text(pages[1]))
    ])

    await #expect(throws: Offline.self) { try await SyncClient(db: db, transport: transport).sync() }
    #expect(try await db.getMeta("catalogueCursor") == "17")
    let rows = try await db.query("SELECT e.id, s.unsubscribed_at, s.website_url FROM episode e JOIN subscription s ON s.id = e.subscription_id")
    #expect(rows.first?["id"]?.string == "e")
    #expect(rows.first?["unsubscribed_at"]?.int == 5)
    #expect(rows.first?["website_url"]?.string == "https://example.test/podcast")

    try await SyncClient(db: db, transport: transport).sync()
    #expect(try await db.getMeta("catalogueCursor") == "18")
    #expect(try await db.query("SELECT id FROM episode").map { $0["id"]?.string } == ["e"])
    await transport.assertFinished()
}

@Test func restartResumesCommittedLibraryPageAndState() async throws {
    let path = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString + ".sqlite")
    defer { try? FileManager.default.removeItem(at: path) }
    var followed = subscription(); followed.unsubscribedAt = nil
    let transport = try ScriptedTransport([
        Step("/api/devices", .echo), Step("/api/sync/pull?since=0", pull(5, snapshot: .initial())),
        Step("/api/library/changes?since=0", library(17, subscriptions: [followed], more: true)), Step("/api/library/changes?since=17", .offline),
        Step("/api/sync/pull?since=5", pull(5)), Step("/api/library/changes?since=17", library(44, episodes: [episode()]))
    ])
    func firstRun() async throws -> String {
        let db = try LocalDatabase(path: path.path)
        try await db.ensureState()
        await #expect(throws: Offline.self) { try await SyncClient(db: db, transport: transport).sync() }
        #expect(try await db.getMeta("userCursor") == "5")
        #expect(try await db.getMeta("catalogueCursor") == "17")
        #expect(try await db.initialCatalogueComplete() == false)
        return try await db.installation().id
    }
    let id = try await firstRun()
    do {
        let db = try LocalDatabase(path: path.path)
        try await SyncClient(db: db, transport: transport).sync()
        #expect(try await db.installation().id == id)
        #expect(try await db.getMeta("catalogueCursor") == "44")
    }
    let reopened = try LocalDatabase(path: path.path)
    #expect(try await reopened.initialCatalogueComplete())
    let view = View(id: "v", name: "All", filter: .init(), sort: .publishedDesc, limit: nil)
    #expect(try await reopened.evaluate(view, now: 10).compactMap { $0["id"]?.string } == ["e"])
    try await reopened.resetCatalogueProgress()
    #expect(try await reopened.initialCatalogueComplete() == false)
    #expect(try await reopened.getMeta("catalogueCursor") == nil)
    #expect(try await reopened.evaluate(view, now: 10).compactMap { $0["id"]?.string } == ["e"])
    await transport.assertFinished()
}

@Test func catalogueReplayRestoresPublisherLinksAndDistinguishesOmissionFromRemoval() async throws {
    let fixture = try Fixtures.document("migrations.json")["catalogueReplay"]
    let db = try LocalDatabase(path: ":memory:")
    try await db.ensureState()
    let initial = fixture["initial"]
    try await db.setMeta("catalogueCursor", String(initial["catalogueCursor"].int))
    try await db.setMeta("registered", "true")
    try await db.upsertLibrary(subscriptions: initial["subscriptions"].decode(), episodes: initial["episodes"].decode())
    var requests: [Step] = []
    for step in fixture["steps"].array {
        requests += try [Step("/api/sync/pull?since=0", pull(0, snapshot: .initial())),
            Step("/api/library/changes?since=\(step["since"].int)", .text(ProtocolJSON.encode(step["page"])))]
    }
    let transport = ScriptedTransport(requests)
    let client = SyncClient(db: db, transport: transport)
    for step in fixture["steps"].array {
        try await client.sync()
        let snapshot = try await db.readCatalogueFixture()
        #expect(snapshot.podcastLinks[initial["subscriptions"].array[0]["id"].string] == step["expected"]["podcast"].nullableString)
        #expect(snapshot.episodeLinks[initial["episodes"].array[0]["id"].string] == step["expected"]["episode"].nullableString)
        #expect(try await db.getMeta("catalogueCursor") == String(step["page"]["cursor"].int))
    }
    await transport.assertFinished()
}

@Test func duplicateListeningDeliveryDeduplicatesAcrossRestarts() async throws {
    let path = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString + ".sqlite")
    defer { try? FileManager.default.removeItem(at: path) }
    let operation = Operation(id: "listen", deviceId: "other", sequence: 0, recordedAt: 1,
                              change: .recordListening(amounts: [.init(day: "2026-11-09", subscriptionId: "s", seconds: 12)]))
    for run in 0..<2 {
        let db = try LocalDatabase(path: path.path)
        try await db.ensureState(); try await db.setMeta("registered", "true")
        let transport = try ScriptedTransport([
            Step("/api/sync/pull?since=\(run)", pull(Int64(run + 1), operations: [operation, operation])),
            Step("/api/library/changes?since=0", library())
        ])
        try await SyncClient(db: db, transport: transport).sync()
        #expect(try await db.loadState().listeningLog?["2026-11-09"]?["s"] == 12)
        await transport.assertFinished()
    }
}

@Test func failedPullDoesNotAcknowledgeAcceptedOutbox() async throws {
    let db = try LocalDatabase(path: ":memory:")
    try await db.ensureState()
    let edit = try await db.record(.setStar(episodeId: "e", starred: true), at: 1, id: "edit")
    let transport = try ScriptedTransport([
        Step("/api/devices", .echo), Step("/api/sync/push", .text(#"{"cursor":9,"accepted":1}"#)),
        Step("/api/sync/pull?since=0", .offline), Step("/api/library/changes?since=0", library())
    ])
    await #expect(throws: Offline.self) { try await SyncClient(db: db, transport: transport).sync() }
    #expect(try await db.outbox() == [edit])
    #expect(try await db.getMeta("userCursor") == nil)
    #expect(try await db.loadState().episodeStates["e"]?.starred == true)
    await transport.assertFinished()
}

@Test func rejectsStalledLibraryCursorAndUnresolvedEpisodes() async throws {
    for stalled in [false, true] {
        let db = try LocalDatabase(path: ":memory:")
        try await db.ensureState(); try await db.setMeta("registered", "true")
        let transport = try ScriptedTransport([
            Step("/api/sync/pull?since=0", pull(0, snapshot: .initial())),
            Step("/api/library/changes?since=0", library(stalled ? 0 : 1, episodes: [episode()], more: stalled))
        ])
        await #expect(throws: SyncResponseFailure.self) { try await SyncClient(db: db, transport: transport).sync() }
        #expect(try await db.getMeta("catalogueCursor") == nil)
        #expect(try await db.initialCatalogueComplete() == false)
        await transport.assertFinished()
    }
}

@Test func notifiesReadersAfterEachDurableLibraryPageBeforeRequestingTheNext() async throws {
    let db = try LocalDatabase(path: ":memory:")
    try await db.ensureState(); try await db.setMeta("registered", "true")
    let notifications = Flag()
    var followed = subscription(); followed.unsubscribedAt = nil
    let transport = try ScriptedTransport([
        Step("/api/sync/pull?since=0", pull(1, snapshot: .initial())),
        Step("/api/library/changes?since=0", library(10, subscriptions: [followed], episodes: [episode()], more: true)),
        Step("/api/library/changes?since=10", .offline, before: {
            #expect(await notifications.value)
            #expect((try? await db.getMeta("catalogueCursor")) == "10")
        })
    ])
    let sync = SyncClient(db: db, transport: transport, onLibraryPage: {
        let snapshot = try? await db.readCatalogueFixture()
        #expect(snapshot?.episodes.map(\.id) == ["e"])
        #expect(snapshot?.isReady == false)
        #expect((try? await db.getMeta("catalogueCursor")) == "10")
        await notifications.set()
    })
    await #expect(throws: Offline.self) { try await sync.sync() }
    #expect(await notifications.value)
    await transport.assertFinished()
}

@Test func unknownOperationsAndTypedRefusalsStopWithoutDroppingLocalEdits() async throws {
    for kind in ["Unknown", "UpdateRequired", "UnsupportedOperation"] {
        let db = try LocalDatabase(path: ":memory:")
        try await db.ensureState(); try await db.setMeta("registered", "true"); try await db.setMeta("userCursor", "1")
        let pending = try await db.record(.setStar(episodeId: "local", starred: true), at: 1)
        let future = #"{"cursor":3,"snapshot":null,"operations":[{"id":"future","deviceId":"other","sequence":1,"recordedAt":1,"change":{"_tag":"FutureOperation"}}]}"#
        let transport = try ScriptedTransport([
            Step("/api/sync/push", .text(#"{"cursor":2,"accepted":1}"#)),
            Step("/api/sync/pull?since=1", kind == "Unknown" ? .text(future) : (kind == "UpdateRequired" ? .updateRequired : .unsupportedOperation)),
            Step("/api/library/changes?since=0", library()),
            Step("/api/sync/push", .text(#"{"cursor":3,"accepted":0}"#)),
            Step("/api/sync/pull?since=1", pull(3, snapshot: StateRules.apply(.initial(), change: pending.change, at: 1))),
            Step("/api/library/changes?since=0", library())
        ])
        let client = SyncClient(db: db, transport: transport)
        await #expect(throws: SyncCompatibilityFailure.self) { try await client.sync() }
        let count = await transport.requests.count
        try await db.record(.setStar(episodeId: "another", starred: true), at: 2)
        for _ in 0..<3 { await #expect(throws: SyncCompatibilityFailure.self) { try await client.sync() } }
        #expect(await transport.requests.count == count)
        #expect(try await db.getMeta("userCursor") == "1")
        #expect(try await db.outbox().count == 2)
        #expect(try await db.loadState().episodeStates["another"]?.starred == true)
        await client.retry(); try await client.sync()
        #expect(try await db.outbox().isEmpty)
        #expect(try await db.getMeta("userCursor") == "3")
        await transport.assertFinished()
    }
}


@Test func spotlightResetKeepsPendingWritesUntilTheReplacementBatchSucceeds() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    try await db.ensureState()
    try await db.commitSpotlightCheckpoint("old", through: .max)
    try await db.requeueSpotlightItems([(.episode, "removed")])
    let rejected = try #require(try await db.spotlightChanges().first)
    try await db.requestSpotlightRepair()
    #expect(try await db.spotlightRepairRequested())
    try await db.prepareSpotlightRebuild()
    #expect(try await db.spotlightCheckpoint() == nil)
    try await db.commitSpotlightCheckpoint("reset", through: nil)
    #expect(try await db.spotlightChanges().first?.sequence == rejected.sequence)
    try await db.requeueSpotlightItems([(.episode, "removed")])
    try await db.commitSpotlightCheckpoint("recovered", through: rejected.sequence)
    let newer = try #require(try await db.spotlightChanges().first)
    #expect(newer.sequence > rejected.sequence)
    try await db.commitSpotlightCheckpoint("done", through: newer.sequence)
    #expect(try await db.spotlightChanges().isEmpty)
}

@Test func spotlightPendingWritesPersistAndUpdateEligibility() async throws {
    let directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: false)
    defer { try? FileManager.default.removeItem(at: directory) }
    let path = directory.appendingPathComponent("library.sqlite").path
    var db: LocalDatabase? = try LocalDatabase(path: path, standalone: true)
    try await db!.ensureState()
    var sub = subscription()
    sub.unsubscribedAt = nil
    try await db!.upsertLibrary(subscriptions: [sub], episodes: [episode()])
    let batch = try await db!.spotlightChanges()
    #expect(batch.count == 3)
    #expect(try await db!.spotlightChanges(limit: 1).count == 1)
    #expect(batch.first { $0.kind == .episode }?.record?.podcast == "Podcast")
    try await db!.record(.setStar(episodeId: "e", starred: true), at: 1)
    try await db!.commitSpotlightCheckpoint("first", through: batch.last?.sequence)
    db = nil
    let reopened = try LocalDatabase(path: path, standalone: true)
    #expect(try await reopened.spotlightCheckpoint() == "first")
    #expect(try await reopened.spotlightChanges().map(\.id) == ["e"])

    sub.title = "Renamed"
    sub.unsubscribedAt = 2
    try await reopened.upsertLibrary(subscriptions: [sub], episodes: [])
    let renamed = try await reopened.spotlightChanges()
    let renamedEpisode = try #require(renamed.first { $0.kind == .episode })
    #expect(renamedEpisode.record?.podcast == "Renamed")
    let removedPodcast = try #require(renamed.first { $0.kind == .podcast })
    #expect(removedPodcast.record == nil)
    try await reopened.commitSpotlightCheckpoint("second", through: renamed.last?.sequence)

    try await reopened.recordAll([
        .addEntry(playlistId: defaultPlaylistId, episodeId: "e", placement: .last),
        .setStar(episodeId: "e", starred: false)
    ], at: 3)
    let retained = try #require(try await reopened.spotlightChanges().first)
    #expect(retained.record != nil)
    try await reopened.commitSpotlightCheckpoint("third", through: retained.sequence)
    try await reopened.record(.removeEntry(playlistId: defaultPlaylistId, episodeId: "e"), at: 4)
    let removal = try #require(try await reopened.spotlightChanges().first)
    #expect(removal.record == nil)
    try await reopened.commitSpotlightCheckpoint("fourth", through: removal.sequence)
    #expect(try await reopened.spotlightChanges().isEmpty)
    try await reopened.prepareSpotlightRebuild()
    #expect(try await reopened.spotlightCheckpoint() == nil)
    #expect(try await reopened.spotlightChanges().isEmpty)
    while try await reopened.seedSpotlightRebuildChunk(limit: 1) {}
    #expect(try await reopened.spotlightChanges().map(\.kind) == [.playlist])
}


@Test func resetRejectsAnInFlightFinalCataloguePage() async throws {
    let db = try LocalDatabase(path: ":memory:")
    try await db.ensureState()
    try await db.setMeta("registered", "true")
    let transport = try ScriptedTransport([
        Step("/api/sync/pull?since=0", pull(1, snapshot: .initial())),
        Step("/api/library/changes?since=0", library(1, subscriptions: [subscription()], episodes: [episode()]), before: {
            try await db.resetCatalogueProgress()
        })
    ])
    await #expect(throws: CancellationError.self) { try await SyncClient(db: db, transport: transport).sync() }
    #expect(try await db.initialCatalogueComplete() == false)
    #expect(try await db.getMeta("catalogueCursor") == nil)
    #expect(try await db.hasEpisode(id: "e") == false)
    await transport.assertFinished()
}


@Test func syncCoalescesConsecutiveReportPositionAndRecordListeningWithoutReordering() async throws {
    let db = try LocalDatabase(path: ":memory:")
    try await db.ensureState()
    try await db.setMeta("registered", "true")
    try await db.record(.addEntry(playlistId: defaultPlaylistId, episodeId: "e1", placement: .last), at: 1, id: "add-1")
    try await db.record(.reportPosition(playlistId: defaultPlaylistId, episodeId: "e1", position: 15, listenedAt: 15_000,
                                        listening: [ListeningAmount(day: "2026-12-09", subscriptionId: "s1", seconds: 15)]), at: 15_000, id: "rp-1")
    try await db.record(.reportPosition(playlistId: defaultPlaylistId, episodeId: "e1", position: 30, listenedAt: 30_000,
                                        listening: [ListeningAmount(day: "2026-12-09", subscriptionId: "s1", seconds: 15)]), at: 30_000, id: "rp-2")
    try await db.record(.reportPosition(playlistId: defaultPlaylistId, episodeId: "e1", position: 45, listenedAt: 45_000,
                                        listening: [ListeningAmount(day: "2026-12-09", subscriptionId: "s1", seconds: 10),
                                                    ListeningAmount(day: "2026-12-10", subscriptionId: "s1", seconds: 5)]), at: 45_000, id: "rp-3")
    // Different episode must not coalesce with e1.
    try await db.record(.reportPosition(playlistId: defaultPlaylistId, episodeId: "e2", position: 10, listenedAt: 50_000,
                                        listening: [ListeningAmount(day: "2026-12-10", subscriptionId: "s2", seconds: 10)]), at: 50_000, id: "rp-e2")
    // Intervening SetStar prevents reordering e1 reports across it.
    try await db.record(.setStar(episodeId: "e1", starred: true), at: 55_000, id: "star-1")
    try await db.record(.reportPosition(playlistId: defaultPlaylistId, episodeId: "e1", position: 60, listenedAt: 60_000,
                                        listening: [ListeningAmount(day: "2026-12-10", subscriptionId: "s1", seconds: 15)]), at: 60_000, id: "rp-4")
    // Consecutive RecordListening ops coalesce safely.
    try await db.record(.recordListening(amounts: [ListeningAmount(day: "2026-12-10", subscriptionId: "s1", seconds: 7)]), at: 65_000, id: "rl-1")
    try await db.record(.recordListening(amounts: [ListeningAmount(day: "2026-12-10", subscriptionId: "s1", seconds: 8)]), at: 70_000, id: "rl-2")

    let transport = try ScriptedTransport([
        Step("/api/sync/push", .text(#"{"cursor":10,"accepted":7}"#)),
        Step("/api/sync/pull?since=0", pull(10, snapshot: try await db.loadState())),
        Step("/api/library/changes?since=0", library())
    ])
    try await SyncClient(db: db, transport: transport).sync()
    await transport.assertFinished()

    struct PushPayload: Decodable { let operations: [Operation] }
    let pushRequest = try #require(await transport.requests.first { $0.path == "/api/sync/push" })
    let pushed = try ProtocolJSON.decode(PushPayload.self, from: try #require(pushRequest.body)).operations
    #expect(pushed.map(\.id) == ["add-1", "rp-1", "rp-3", "rp-e2", "star-1", "rp-4", "rl-2"])
    #expect(pushed[1].change == .reportPosition(
        playlistId: defaultPlaylistId, episodeId: "e1", position: 15, listenedAt: 15_000,
        listening: [ListeningAmount(day: "2026-12-09", subscriptionId: "s1", seconds: 30)]
    ))
    #expect(pushed[2].change == .reportPosition(
        playlistId: defaultPlaylistId, episodeId: "e1", position: 45, listenedAt: 45_000,
        listening: [
            ListeningAmount(day: "2026-12-09", subscriptionId: "s1", seconds: 10),
            ListeningAmount(day: "2026-12-10", subscriptionId: "s1", seconds: 5)
        ]
    ))
    #expect(pushed[6].change == .recordListening(amounts: [
        ListeningAmount(day: "2026-12-10", subscriptionId: "s1", seconds: 15)
    ]))
    #expect(try await db.outbox().isEmpty)
}

@Test func outboxCoalescingDoesNotMergeAlreadyPushedOpsAfterFailedPull() async throws {
    let db = try LocalDatabase(path: ":memory:")
    try await db.ensureState()
    try await db.setMeta("registered", "true")
    try await db.record(.addEntry(playlistId: defaultPlaylistId, episodeId: "e1", placement: .last), at: 1, id: "add-1")
    try await db.record(.reportPosition(playlistId: defaultPlaylistId, episodeId: "e1", position: 15, listenedAt: 15_000,
                                        listening: [ListeningAmount(day: "2026-12-09", subscriptionId: "s1", seconds: 15)]), at: 15_000, id: "rp-1")
    try await db.record(.reportPosition(playlistId: defaultPlaylistId, episodeId: "e1", position: 30, listenedAt: 30_000,
                                        listening: [ListeningAmount(day: "2026-12-09", subscriptionId: "s1", seconds: 15)]), at: 30_000, id: "rp-2")
    let transport = try ScriptedTransport([
        Step("/api/sync/push", .text(#"{"cursor":3,"accepted":3}"#)),
        Step("/api/sync/pull?since=0", .offline),
        Step("/api/library/changes?since=0", library()),
        Step("/api/sync/push", .text(#"{"cursor":5,"accepted":2}"#)),
        Step("/api/sync/pull?since=0", pull(5, snapshot: .initial())),
        Step("/api/library/changes?since=0", library())
    ])
    let sync = SyncClient(db: db, transport: transport)
    await #expect(throws: Offline.self) { try await sync.sync() }
    // Three reports arrive after the push succeeded but the pull failed.
    try await db.record(.reportPosition(playlistId: defaultPlaylistId, episodeId: "e1", position: 35, listenedAt: 35_000,
                                        listening: [ListeningAmount(day: "2026-12-09", subscriptionId: "s1", seconds: 5)]), at: 35_000, id: "rp-3")
    try await db.record(.reportPosition(playlistId: defaultPlaylistId, episodeId: "e1", position: 45, listenedAt: 45_000,
                                        listening: [ListeningAmount(day: "2026-12-09", subscriptionId: "s1", seconds: 10)]), at: 45_000, id: "rp-4")
    try await db.record(.reportPosition(playlistId: defaultPlaylistId, episodeId: "e1", position: 55, listenedAt: 55_000,
                                        listening: [ListeningAmount(day: "2026-12-09", subscriptionId: "s1", seconds: 15)]), at: 55_000, id: "rp-5")
    try await sync.sync()
    await transport.assertFinished()

    struct PushPayload: Decodable { let operations: [Operation] }
    let pushes = await transport.requests.filter { $0.path == "/api/sync/push" }
    let first = try ProtocolJSON.decode(PushPayload.self, from: try #require(pushes[0].body)).operations
    let second = try ProtocolJSON.decode(PushPayload.self, from: try #require(pushes[1].body)).operations
    #expect(first.map(\.id) == ["add-1", "rp-1", "rp-2"])
    #expect(second.map(\.id) == ["add-1", "rp-1", "rp-2", "rp-3", "rp-5"])
    #expect(Array(second.prefix(first.count)) == first)
    #expect(second[3].change == .reportPosition(
        playlistId: defaultPlaylistId, episodeId: "e1", position: 35, listenedAt: 35_000,
        listening: [ListeningAmount(day: "2026-12-09", subscriptionId: "s1", seconds: 15)]
    ))
    // Replaying both pushes deduplicates the attempted operations and sums to 60s.
    let replayed = StateRules.replay(.initial(), operations: first + second)
    #expect(replayed.state.listeningLog?["2026-12-09"]?["s1"] == 60)
}

@Test func coalescedOutboxPreservesMinuteSpacedTimelineAcrossRestart() async throws {
    let dir = FileManager.default.temporaryDirectory.appendingPathComponent("podlist-coalesce-\(UUID())")
    try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: dir) }
    let path = dir.appendingPathComponent("library.sqlite").path

    let baseTime: Int64 = 1_700_000_040_000
    var initial = State.initial()
    initial = StateRules.apply(initial, change: .addEntry(playlistId: defaultPlaylistId, episodeId: "ep-1", placement: .last), at: baseTime)
    initial = StateRules.apply(initial, change: .setCursor(playlistId: defaultPlaylistId, episodeId: "ep-1"), at: baseTime)

    let coalescedBatch: [Operation]
    do {
        let db = try LocalDatabase(path: path)
        try await db.commitPull(PullPage(cursor: 10, snapshot: initial, operations: []), sent: [])

        // The first report is a Timeline point, the second can fold into it, and the third is another point.
        try await db.record(
            .reportPosition(playlistId: defaultPlaylistId, episodeId: "ep-1", position: 95, listenedAt: baseTime + 5_000,
                            listening: [ListeningAmount(day: "2026-12-10", subscriptionId: "sub-1", seconds: 5)]),
            at: baseTime + 5_000,
            id: "rp-0"
        )
        try await db.record(
            .reportPosition(playlistId: defaultPlaylistId, episodeId: "ep-1", position: 100, listenedAt: baseTime + 10_000,
                            listening: [ListeningAmount(day: "2026-12-10", subscriptionId: "sub-1", seconds: 15)]),
            at: baseTime + 10_000,
            id: "rp-1"
        )
        try await db.record(
            .reportPosition(playlistId: defaultPlaylistId, episodeId: "ep-1", position: 175, listenedAt: baseTime + 85_000,
                            listening: [ListeningAmount(day: "2026-12-10", subscriptionId: "sub-1", seconds: 15)]),
            at: baseTime + 85_000,
            id: "rp-2"
        )

        let localBeforeCoalesce = try await db.loadState()
        let beforeTimeline = try #require(localBeforeCoalesce.playlists.first(where: { $0.id == defaultPlaylistId })).timeline
        #expect(beforeTimeline.count >= 2)

        coalescedBatch = try await db.coalesceOutbox()
        #expect(coalescedBatch.map(\.id) == ["rp-0", "rp-2"])
        try await db.markOutboxPushAttempted(coalescedBatch)
    }

    // Reopen after simulated restart: outbox is already coalesced, but marker persists.
    let reopened = try LocalDatabase(path: path)
    let resent = try await reopened.coalesceOutbox()
    #expect(resent == coalescedBatch)

    // Server echoes the preserved reports back.
    try await reopened.commitPull(PullPage(cursor: 11, snapshot: nil, operations: resent), sent: resent)

    let confirmed = try #require(try await reopened.confirmedState())
    let local = try await reopened.loadState()
    #expect(local == confirmed)
    let confirmedTimeline = try #require(confirmed.playlists.first(where: { $0.id == defaultPlaylistId })).timeline
    #expect(confirmedTimeline.map(\.at) == [baseTime + 5_000, baseTime + 85_000])
    #expect(confirmed.listeningLog?["2026-12-10"]?["sub-1"] == 35)
}

@Test(arguments: [[15_200], [14_850, 15_250, 15_700, 15_150, 15_300]] as [[Int64]])
func coalescingAnHourOfPlaybackKeepsEveryTimelinePoint(intervals: [Int64]) throws {
    let start: Int64 = 1_700_000_040_000
    let episodeID = "ep-1"
    var initial = StateRules.apply(.initial(), change: .addEntry(
        playlistId: defaultPlaylistId, episodeId: episodeID, placement: .last), at: start - 60_000)
    // The first offline update is still within a minute of a confirmed checkpoint.
    initial = StateRules.apply(initial, change: .reportPosition(
        playlistId: defaultPlaylistId, episodeId: episodeID, position: 30, listenedAt: start - 30_000),
        at: start - 30_000)

    var reports: [Operation] = []
    var at = start
    while at < start + 3_600_000 {
        let interval = intervals[reports.count % intervals.count]
        at += interval
        let sequence = Int64(reports.count)
        reports.append(Operation(id: "report-\(sequence)", deviceId: "device", sequence: sequence, recordedAt: at,
                                 change: .reportPosition(playlistId: defaultPlaylistId, episodeId: episodeID,
                                                         position: 60 + Double(at - start) / 1_000, listenedAt: at,
                                                         listening: [ListeningAmount(day: "2026-12-10", subscriptionId: "s1", seconds: 15)])))
    }
    let compacted = LocalDatabase.coalesceOperations(reports, initialState: initial)
    let original = StateRules.replay(initial, operations: reports).state
    let replayed = StateRules.replay(initial, operations: compacted).state
    #expect(compacted.count < reports.count / 2)
    let keptIDs = Set(compacted.map(\.id))
    #expect(compacted.map(\.id) == reports.map(\.id).filter { keptIDs.contains($0) })
    #expect(replayed.playlists.first?.timeline == original.playlists.first?.timeline)
    #expect(replayed.playlists.first?.entries == original.playlists.first?.entries)
    #expect(replayed.listeningLog == original.listeningLog)
}

@Test func playbackFinishWaitsForV14BeforeEnqueueAndAgainBeforeSending() async throws {
    let db = try LocalDatabase(path: ":memory:")
    let initial = try await db.ensureState()
    try await db.setMeta("registered", "true")
    try await db.setMeta("serverProtocolVersion", "13")
    let batch: [Change] = [.addEntry(playlistId: defaultPlaylistId, episodeId: "e", placement: .last),
                           .finishEntry(episodeId: "e", playlistId: defaultPlaylistId)]
    await #expect(throws: ServerVersionRequired(minimum: 14)) { try await db.recordAll(batch, at: 1) }
    #expect(try await db.loadState() == initial)
    #expect(try await db.outbox().isEmpty)

    try await db.setMeta("serverProtocolVersion", "14")
    let transport = try ScriptedTransport([
        Step("/api/health", .offline),
        Step("/api/health", .text(#"{"status":"ok","protocolVersion":13}"#)),
        Step("/api/library/changes?since=0", library(0)),
        Step("/api/health", .text(#"{"status":"ok","protocolVersion":14}"#)),
        Step("/api/sync/push", .text(#"{"cursor":2,"accepted":2}"#)),
        Step("/api/sync/pull?since=0", pull(2, snapshot: batch.reduce(initial) { StateRules.apply($0, change: $1, at: 1) })),
        Step("/api/library/changes?since=0", library(0))
    ])
    let client = SyncClient(db: db, transport: transport)
    await #expect(throws: Offline.self) { try await client.health() }
    let pending = try await db.recordAll(batch, at: 1)
    await #expect(throws: SyncCompatibilityFailure.self) { try await client.sync() }
    #expect(try await db.outbox() == pending)
    #expect(try await db.getMeta("userCursor") == nil)
    await client.retry()
    try await client.sync()
    #expect(try await db.outbox().isEmpty)
    #expect(try await db.loadState().playlists[0].history.map(\.episodeId) == ["e"])
    await transport.assertFinished()
}

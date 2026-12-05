import Foundation
import Testing
import PodListData
import PodListDomain
import struct PodListDomain.Operation
import ProtocolTestSupport

private func expectFullReplacement(_ db: LocalDatabase, _ reference: LocalDatabase,
                                   _ expected: State, _ context: String) async throws {
    try await reference.saveState(expected)
    #expect(try await db.loadState() == expected, Comment(rawValue: context))
    for (table, keys) in [
        ("playlist", "id"), ("view", "id"), ("episode_state", "episode_id"),
        ("entry_index", "playlist_id, episode_id"), ("download_rule", "subscription_id, device_id"),
        ("setting", "key"),
    ] {
        let sql = "SELECT * FROM \(table) ORDER BY \(keys)"
        let actual = try await db.query(sql)
        let replacement = try await reference.query(sql)
        #expect(actual == replacement, Comment(rawValue: "\(context): \(table)"))
    }
}

@Test(arguments: try Fixtures.vectorNames)
func incrementalWritesMatchFullReplacement(_ name: String) async throws {
    let fixture = try Fixtures.document(name)
    let initial = try fixture["initial"].decode(State.self)
    let operations = try fixture["operations"].decode([Operation].self)
    let local = try LocalDatabase(path: ":memory:")
    let mirror = try LocalDatabase(path: ":memory:")
    let reference = try LocalDatabase(path: ":memory:")
    try await local.saveState(initial)
    try await local.setMeta("serverProtocolVersion", String(SyncProtocol.version))
    try await mirror.commitPull(.init(cursor: 0, snapshot: initial, operations: []), sent: [])
    try await expectFullReplacement(mirror, reference, initial, "initial snapshot")

    var localState = initial
    var replayed = Replayed(state: initial)
    for (index, operation) in operations.enumerated() {
        // Local delivery assigns fresh IDs. The server mirror reuses the fixture's
        // original IDs to exercise duplicate delivery across pull transactions.
        try await local.record(operation.change, at: operation.recordedAt)
        localState = StateRules.apply(localState, change: operation.change, at: operation.recordedAt)
        try await expectFullReplacement(local, reference, localState, "local operation \(index)")

        try await mirror.commitPull(.init(cursor: Int64(index + 1), snapshot: nil, operations: [operation]), sent: [])
        replayed = StateRules.replay(replayed.state, operations: [operation], applied: replayed.applied)
        try await expectFullReplacement(mirror, reference, replayed.state, "pull operation \(index)")
    }
    let expected = try fixture["expected"].decode(State.self)
    #expect(replayed.state == expected)
    try await mirror.commitPull(.init(cursor: Int64(operations.count), snapshot: nil, operations: operations), sent: [])
    try await expectFullReplacement(mirror, reference, expected, "duplicate pull")
    try await mirror.commitPull(.init(cursor: Int64(operations.count + 1), snapshot: initial, operations: []), sent: [])
    try await expectFullReplacement(mirror, reference, initial, "replacement snapshot")
}

@Test func trashUndoAndRedoMatchFullReplacement() async throws {
    let db = try LocalDatabase(path: ":memory:")
    let reference = try LocalDatabase(path: ":memory:")
    let initial = try await db.ensureState()
    let seed: [Change] = [
        .createPlaylist(playlistId: "commute", name: "Commute", clearOnPlayed: true),
        .addEntry(playlistId: "commute", episodeId: "episode", placement: .last),
        .setActivePlaylist(playlistId: "commute"),
    ]
    try await db.recordAll(seed, at: 1)
    let before = seed.reduce(initial) { StateRules.apply($0, change: $1, at: 1) }
    let delete = Change.deletePlaylist(playlistId: "commute")
    let undo = try await db.reversibleEdit(at: 2) { _ in [delete] }
    let trashed = StateRules.apply(before, change: delete, at: 2)
    try await expectFullReplacement(db, reference, trashed, "trash")

    let redo = try await db.reverseEdit(undo, at: 3)
    let restored = undo.reduce(trashed) { StateRules.apply($0, change: $1, at: 3) }
    try await expectFullReplacement(db, reference, restored, "undo trash")
    #expect(restored.playlists.last?.entries.first?.episodeId == "episode")

    _ = try await db.reverseEdit(redo.inverse, at: 4)
    let trashedAgain = redo.inverse.reduce(restored) { StateRules.apply($0, change: $1, at: 4) }
    try await expectFullReplacement(db, reference, trashedAgain, "redo trash")
}

@Test func failedRowWriteRollsBackOutboxAndSequence() async throws {
    let db = try LocalDatabase(path: ":memory:")
    let initial = try await db.ensureState()
    try await db.execute("""
        CREATE TEMP TRIGGER fail_entry BEFORE INSERT ON entry_index
        BEGIN SELECT RAISE(ABORT, 'failed to write entry'); END
        """)
    let edit = Change.addEntry(playlistId: defaultPlaylistId, episodeId: "episode", placement: .last)
    await #expect(throws: DatabaseFailure.self) { try await db.record(edit, at: 1, id: "retry") }
    #expect(try await db.loadState() == initial)
    #expect(try await db.outbox().isEmpty)
    #expect(try await db.getMeta("sequence") == nil)

    try await db.execute("DROP TRIGGER fail_entry")
    let retried = try await db.record(edit, at: 1, id: "retry")
    #expect(retried.sequence == 0)
    #expect(try await db.outbox() == [retried])
}

@Test func demoPositionReportWritesOnlyAffectedRows() async throws {
    let db = try LocalDatabase(path: ":memory:")
    try await db.ensureState()
    let at: Int64 = 1_795_584_000_000
    // Use the same State table cardinalities as packages/web/ui-flows/demo.mjs.
    for (id, entries) in [
        (defaultPlaylistId, ["field-0", "market-1", "build-0", "field-2"]),
        ("commute", ["market-0", "market-2", "market-3"]),
        ("workshop", ["build-1", "build-2"]),
    ] {
        if id != defaultPlaylistId {
            try await db.record(.createPlaylist(playlistId: id, name: id, clearOnPlayed: id == "commute"), at: at)
        }
        try await db.recordAll(entries.map { .addEntry(playlistId: id, episodeId: $0, placement: .last) }, at: at)
    }
    try await db.recordAll([
        .setCursor(playlistId: defaultPlaylistId, episodeId: "market-1"),
        .reportPosition(playlistId: defaultPlaylistId, episodeId: "market-1", position: 754, listenedAt: at),
        .setCursor(playlistId: "commute", episodeId: "market-0"),
        .reportPosition(playlistId: "commute", episodeId: "market-0", position: 1320, listenedAt: at),
        .markPlayed(episodeId: "field-1", source: .user),
        .setStar(episodeId: "field-3", starred: true),
    ] + ["new-this-week", "short", "starred"].map {
        .saveView(view: View(id: $0, name: $0, filter: .init(), sort: .publishedDesc, limit: nil))
    }, at: at)

    func totalWrites() async throws -> Int64 {
        try #require(try await db.query("SELECT total_changes() AS count").first?["count"]?.int)
    }
    for sample in 1...2 {
        let before = try await totalWrites()
        let listenedAt = at + Int64(sample) * 15_000
        let listening = ListeningAmount(day: "2026-11-25", subscriptionId: "market", seconds: 15)
        let report = Change.reportPosition(playlistId: defaultPlaylistId, episodeId: "market-1", position: 754 + Double(sample) * 15,
                                           listenedAt: listenedAt, listening: [listening])
        try await db.record(report, at: listenedAt)
        let writes = try await totalWrites() - before
        // One Playlist, one Entry index row, one listening log, one outbox row, the sequence and the revision.
        #expect(writes == 6, Comment(rawValue: "position report \(sample)"))
    }

    let sent = try await db.outbox()
    let beforeConfirmation = try await totalWrites()
    try await db.commitPull(.init(cursor: 1, snapshot: nil, operations: sent), sent: sent)
    // Confirming locally visible State writes acknowledgements, sync metadata and the revision.
    #expect(try await totalWrites() - beforeConfirmation == Int64(sent.count) + 4)
}

@Test func batchPlayedUndoPreservesOperationsAndPlaylistOrder() async throws {
    let db = try LocalDatabase(path: ":memory:")
    let seed: [Change] = [
        .createPlaylist(playlistId: "unrelated", name: "Unrelated", clearOnPlayed: false),
        .createPlaylist(playlistId: "commute", name: "Commute", clearOnPlayed: true),
        .addEntry(playlistId: "commute", episodeId: "a", placement: .last),
        .addEntry(playlistId: "commute", episodeId: "b", placement: .last),
        .reportPosition(playlistId: "commute", episodeId: "b", position: 25, listenedAt: 1),
        .setStar(episodeId: "b", starred: true),
    ]
    let initial = seed.reduce(State.initial()) { StateRules.apply($0, change: $1, at: 1) }
    try await db.saveState(initial)
    let before = try await db.readLibraryUpdate(since: nil)
    let edits: [Change] = ["a", "b"].map { .markPlayed(episodeId: $0, source: .user) }
    var expected = initial
    var inverse: [Change] = []
    for edit in edits {
        inverse = EditUndo.inverse(expected, change: edit, at: 2) + inverse
        expected = StateRules.apply(expected, change: edit, at: 2)
    }
    let recorded = try await db.reversibleEditWithRevision(at: 2, changes: edits) { _ in edits }
    #expect(recorded.inverse == inverse)
    #expect(try await db.loadState() == expected)
    let update = try await db.readLibraryUpdate(since: before.revision)
    guard case let .patch(patch) = update.value else {
        Issue.record("A local edit should publish a keyed patch")
        return
    }
    #expect(update.revision == recorded.revision)
    #expect(patch.episodes == ["a", "b"])
    #expect(patch.state.playlists.map(\.id) == ["commute"])

    let reversed = try await db.reverseEdit(inverse, at: 3)
    let restored = try await db.loadState()
    #expect(restored.playlists.map(\.id) == initial.playlists.map(\.id))
    #expect(restored.playlists.last?.entries.map(\.episodeId) == ["a", "b"])
    #expect(restored.playlists.last?.entries.last?.position == 25)
    #expect(restored.episodeStates == initial.episodeStates)
    #expect(reversed.restoredEntries.map(\.episodeIDs) == [["a", "b"]])
    let outbox = try await db.outbox()
    #expect(outbox.map(\.sequence) == outbox.indices.map(Int64.init))
    #expect(Array(outbox.prefix(edits.count).map(\.change)) == edits)
}

@Test(arguments: [("é", "e\u{301}"), ("e\u{301}", "é"), ("K", "K")])
func canonicalIDsMatchFullStateReplay(stored: String, requested: String) async throws {
    #expect(stored == requested)
    #expect(!stored.utf8.elementsEqual(requested.utf8))
    let db = try LocalDatabase(path: ":memory:")
    let reference = try LocalDatabase(path: ":memory:")
    var initial = State.initial()
    initial.episodeStates[stored] = EpisodeState(episodeId: stored, played: Played(at: 1, source: .user), starred: false)
    initial.playlists.append(Playlist(id: stored, name: "Alternate", isDefault: false, clearOnPlayed: true,
                                     entries: [.init(episodeId: stored, position: 13, positionAt: 1)],
                                     cursor: stored, history: [], timeline: []))
    try await db.saveState(initial)

    let star = Change.setStar(episodeId: requested, starred: true)
    try await db.record(star, at: 2)
    #expect(try await db.query("SELECT episode_id FROM episode_state").count == 1)
    let starred = StateRules.apply(initial, change: star, at: 2)
    try await expectFullReplacement(db, reference, starred, "star an alternate spelling")

    let played = Change.markPlayed(episodeId: stored, source: .user)
    let revision = try await db.reversibleEditWithRevision(at: 3, changes: [played]) { _ in [played] }
    #expect(revision.inverse == EditUndo.inverse(starred, change: played, at: 3))
    try await expectFullReplacement(db, reference, StateRules.apply(starred, change: played, at: 3), "clear a matching Entry")
    _ = try await db.reverseEdit(revision.inverse, at: 4)
    #expect(try await db.loadState().playlists.last?.entries.first?.position == 13)

    let add = Change.addEntry(playlistId: requested, episodeId: "other", placement: .last)
    let before = try await db.loadState()
    _ = try await db.reversibleEditWithRevision(at: 5, playlistTarget: .id(requested)) { state in
        guard state.playlists.contains(where: { $0.id == requested }) else { return [] }
        return [add]
    }
    try await expectFullReplacement(db, reference, StateRules.apply(before, change: add, at: 5), "build for an alternate Playlist spelling")
}

@Test func undoAfterSyncAcceptsByteDistinctPlaylistIDs() async throws {
    let db = try LocalDatabase(path: ":memory:")
    try await db.saveState(.initial())
    let edit = Change.markPlayed(episodeId: "a", source: .user)
    let receipt = try await db.reversibleEditWithRevision(at: 1, changes: [edit]) { _ in [edit] }
    let sent = try await db.outbox()
    let nfc = "é", nfd = "e\u{301}"
    var confirmed = try await db.loadState()
    let synced = [nfc, nfd].enumerated().map { index, id in
        Playlist(id: id, name: "Synced \(index)", isDefault: false, clearOnPlayed: false,
                 entries: [.init(episodeId: "a", position: Double(index + 1), positionAt: 2)],
                 cursor: "a", history: [], timeline: [])
    }
    confirmed.playlists += synced
    try await db.commitPull(.init(cursor: 1, snapshot: confirmed, operations: []), sent: sent)

    let undo = try await db.reverseEdit(receipt.inverse, at: 3)
    #expect(undo.restoredEntries.isEmpty)
    let restored = try await db.loadState()
    #expect(restored.episodeStates["a"]?.played == nil)
    #expect(restored.playlists.map { Data($0.id.utf8) } == confirmed.playlists.map { Data($0.id.utf8) })
    #expect(restored.playlists.suffix(2).flatMap(\.entries).map(\.position) == [1, 2])

    var inserted = restored
    inserted.playlists[2].entries.append(.init(episodeId: "b", position: 13, positionAt: 3))
    let difference = try #require(RestoredPlaylistEntries.between(restored, and: inserted).first)
    #expect(difference.playlistID.utf8.elementsEqual(nfd.utf8))
    #expect(difference.episodeIDs == ["b"])
}

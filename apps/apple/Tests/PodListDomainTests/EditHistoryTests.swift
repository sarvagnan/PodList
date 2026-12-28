import Foundation
import Testing
import PodListDomain
import ProtocolTestSupport

private func applying(_ state: State, _ changes: [Change], at: Int64 = 100) -> State {
    changes.reduce(state) { StateRules.apply($0, change: $1, at: at) }
}
private func editState() -> State {
    var state = State.initial()
    state.playlists[0].clearOnPlayed = false
    state.playlists[0].entries = ["a", "b", "c", "d"].enumerated().map { Entry(episodeId: $0.element, position: Double($0.offset * 10), positionAt: 0) }
    state.playlists[0].cursor = "b"
    return state
}

@Test func historyGroupsTypingAndInvalidatesRedoOnlyForNewEdits() {
    var history = EditHistory<String>()
    history.record("first", typingGroup: "name")
    history.record("second", typingGroup: "name")
    #expect(history.undo == "first")
    history.endTyping(); history.record("third", typingGroup: "name")
    #expect(history.undo == "third")
    history.completeReverse(with: "redo third")
    #expect(history.undo == "first" && history.redo == "redo third")
    history.completeReverse(with: "third", redo: true)
    #expect(history.undo == "third" && history.redo == nil)
    history.completeReverse(with: "redo third"); history.record("new")
    #expect(history.redo == nil)
    history.clear(); #expect(history.undo == nil && history.redo == nil)
}

@Test func batchAddPreservesDisplayedOrderWithCursorEmptyPastEndAndExistingEntries() {
    for placement in Placement.allCases {
        for cursor in ["b", nil] as [String?] {
            for ids in [["x", "y", "z"], ["b", "d", "a"], ["a", "b", "c", "a"]] {
                var before = editState(); before.playlists[0].cursor = cursor
                let changes = EpisodeActions.addMany(ids, playlist: before.playlists[0], placement: placement)
                let after = applying(before, changes)
                var seen = Set<String>()
                let unique = ids.filter { seen.insert($0).inserted }
                #expect(after.playlists[0].entries.filter { unique.contains($0.episodeId) }.map(\.episodeId) == unique)
                #expect(Set(after.playlists[0].entries.map(\.episodeId)).count == after.playlists[0].entries.count)
                let reversed = applying(after, EpisodeActions.undoAdd(before.playlists[0], ids: unique))
                #expect(reversed.playlists[0].entries == before.playlists[0].entries)
                #expect(reversed.playlists[0].cursor == before.playlists[0].cursor)
                if placement == .now { #expect(after.playlists[0].cursor == unique.first) }
            }
        }
        var empty = editState(); empty.playlists[0].entries = []; empty.playlists[0].cursor = nil
        let after = applying(empty, EpisodeActions.addMany(["x", "y", "z"], playlist: empty.playlists[0], placement: placement))
        #expect(after.playlists[0].entries.map(\.episodeId) == ["x", "y", "z"])
    }
}

private struct PlayCases: Decodable {
    struct Row: Decodable, Equatable { let episodeId: String; let position: Double }
    struct Order: Decodable { let changes: [Change]?; let cursor: String?; let entries: [Row] }
    struct Case: Decodable { let name: String; let episode: String; let playlist: Order; let expected: [String: Order] }
    let choices: [String]
    let `default`: String
    let cases: [Case]
}

/// Runs a shared Play rule for every choice in its file.
private func checkPlay<Choice: CaseIterable & RawRepresentable<String>>(
    _ file: String, default first: Choice, exact: Bool = false, changes: (String, Playlist, Choice) -> [Change]) throws {
    let document = try Fixtures.document(file).decode(PlayCases.self)
    #expect(document.choices == Choice.allCases.map(\.rawValue))
    #expect(document.default == first.rawValue)
    for test in document.cases {
        var before = State.initial()
        before.playlists[0].entries = test.playlist.entries.map { Entry(episodeId: $0.episodeId, position: $0.position, positionAt: 0) }
        before.playlists[0].cursor = test.playlist.cursor
        for choice in Choice.allCases {
            let expected = try #require(test.expected[choice.rawValue])
            let made = changes(test.episode, before.playlists[0], choice)
            let after = applying(before, made).playlists[0]
            #expect(after.cursor == expected.cursor, "\(test.name), \(choice)")
            #expect(after.entries.map { PlayCases.Row(episodeId: $0.episodeId, position: $0.position) } == expected.entries, "\(test.name), \(choice)")
            if exact { #expect(made == expected.changes, "\(test.name), \(choice)") }
        }
    }
}

@Test func playPutsAnEpisodeWhereTheSharedCasesSay() throws {
    try checkPlay("play-placement.json", default: PlayPlacement.beforeCurrent) {
        EpisodeActions.addMany([$0], playlist: $1, placement: .now, place: $2)
    }
}

@Test func playingFromAPlaylistFollowsTheSharedCases() throws {
    try checkPlay("playlist-play.json", default: PlaylistPlay.keep, exact: true) { EpisodeActions.playRow($0, in: $1, play: $2) }
}

@Test func playingASelectionAtTheTopKeepsItsOrder() {
    for ids in [["x", "y", "z"], ["d", "b"], ["b", "d"], ["a", "b"]] {
        let before = editState()
        let after = applying(before, EpisodeActions.addMany(ids, playlist: before.playlists[0], placement: .now, place: .top))
        #expect(after.playlists[0].entries.prefix(ids.count).map(\.episodeId) == ids)
        #expect(after.playlists[0].cursor == ids.first)
        let reversed = applying(after, EpisodeActions.undoAdd(before.playlists[0], ids: ids))
        #expect(reversed.playlists[0].entries == before.playlists[0].entries)
    }
}

@Test func blockReorderPreservesPositionsAndCursor() {
    let state = editState()
    let moved = applying(state, EpisodeActions.move(["a", "c"], in: state.playlists[0], to: 4))
    #expect(moved.playlists[0].entries.map(\.episodeId) == ["b", "d", "a", "c"])
    #expect(moved.playlists[0].entries.map(\.position) == [10, 30, 0, 20])
    #expect(moved.playlists[0].cursor == "b")
    let front = applying(state, EpisodeActions.move(["c", "d"], in: state.playlists[0], to: 0))
    #expect(front.playlists[0].entries.map(\.episodeId) == ["c", "d", "a", "b"])
}

@Test func playedUndoRestoresEntriesAcrossPlaylistsWithoutSubtractingListening() {
    var state = editState(); state.playlists[0].clearOnPlayed = true
    var other = state.playlists[0]; other.id = "other"; other.isDefault = false; other.name = "Other"; other.clearOnPlayed = false
    state.playlists.append(other)
    state.listeningLog = ["2026-11-11": ["s": 42]]
    let change = Change.markPlayed(episodeId: "b", source: .user)
    let after = applying(state, [change])
    #expect(after.playlists[0].entries.map(\.episodeId) == ["a", "c", "d"])
    #expect(after.playlists.allSatisfy { $0.history.isEmpty })
    let undone = applying(after, EditUndo.inverse(state, change: change, at: 200), at: 200)
    #expect(undone.episodeStates["b"]?.played == nil)
    #expect(undone.playlists.map(\.entries).map { $0.map(\.episodeId) } == state.playlists.map(\.entries).map { $0.map(\.episodeId) })
    #expect(undone.playlists.map(\.cursor) == state.playlists.map(\.cursor))
    #expect(undone.playlists[0].entries[1].position == 10)
    #expect(undone.listeningLog == state.listeningLog)
}

@Test func namesIgnoreCaseAndSpacesButKeepRemoteDuplicates() {
    var state = editState(); state.playlists[0].name = "Commute"
    #expect(PlaylistNames.problem("  commute ", playlists: state.playlists) != nil)
    #expect(PlaylistNames.problem("\n ", playlists: []) != nil)
    #expect(PlaylistNames.problem(" commute ", playlists: state.playlists, excluding: "default") == nil)
    let duplicate = StateRules.apply(state, change: .createPlaylist(playlistId: "remote", name: "COMMUTE", clearOnPlayed: false), at: 1)
    #expect(duplicate.playlists.count == 2)
    #expect(PlaylistNames.nextFreeName("Commute", playlists: duplicate.playlists) == "Commute 2")
}

@Test func timelineGroupsStretchesAndPreviewsRewindKeepingManualEdits() throws {
    var state = editState(); state.playlists[0].clearOnPlayed = true
    state = applying(state, [.reportPosition(playlistId: "default", episodeId: "b", position: 12, listenedAt: 1_000)], at: 1_000)
    state = applying(state, [.reportPosition(playlistId: "default", episodeId: "b", position: 80, listenedAt: 70_000)], at: 70_000)
    state = applying(state, [.markPlayed(episodeId: "b", source: .playback(playlistId: "default"))], at: 80_000)
    state = applying(state, [.markPlayed(episodeId: "a", source: .user), .addEntry(playlistId: "default", episodeId: "x", placement: .last)], at: 90_000)
    let events = TimelinePresentation.events(state.playlists[0], now: 100_000)
    let stretch = try #require(events.first { $0.kind == "listened" })
    #expect(stretch.from == 12 && stretch.to == 80 && stretch.end == 70_000)
    #expect(events.first { $0.kind == "finished" }?.moment == 79_999)
    let preview = try #require(TimelinePresentation.preview(state, playlistID: "default", to: 1_000, at: 100_000))
    #expect(preview.cursor == "b" && preview.position == 12)
    #expect(preview.unplayed == ["b"] && preview.restored == ["b"])
    let rewound = applying(state, [.rewind(playlistId: "default", to: 1_000)], at: 100_000)
    #expect(rewound.episodeStates["a"]?.played?.source == .user)
    #expect(rewound.playlists[0].entries.contains { $0.episodeId == "x" })
    let reversed = applying(rewound, EditUndo.inverse(state, change: .rewind(playlistId: "default", to: 1_000), at: 100_000), at: 110_000)
    #expect(reversed.playlists[0].entries.map(\.episodeId) == state.playlists[0].entries.map(\.episodeId))
    #expect(reversed.playlists[0].cursor == state.playlists[0].cursor)
    #expect(reversed.episodeStates["b"]?.played?.source == .playback(playlistId: "default"))
}

@Test func timelineHidesOldSamplesFinishesAndEditsAgainstCurrentDate() {
    let now: Int64 = 50 * 86_400_000
    let cutoff = now - TimelineRules.retentionMillis
    var playlist = State.initial().playlists[0]
    playlist.timeline = [TimelinePoint(at: cutoff - 1, episodeId: "old", position: 10), TimelinePoint(at: cutoff, episodeId: "edge", position: 20)]
    playlist.history = [.init(episodeId: "old", finishedAt: cutoff - 1), .init(episodeId: "edge", finishedAt: cutoff)]
    playlist.edits = [.init(at: cutoff - 1, kind: "added", episodeId: "old"), .init(at: cutoff, kind: "added", episodeId: "edge")]
    let events = TimelinePresentation.events(playlist, now: now)
    #expect(events.count == 3)
    #expect(events.allSatisfy { $0.episodeID == "edge" && $0.at == cutoff })
    #expect(TimelinePresentation.events(playlist, now: now + 1).isEmpty)
}

@Test func lateLegacyFinishPreservesExtendedHistoryUntilTheTimelineAdvances() throws {
    var state = State.initial()
    let id = state.activePlaylistId
    let now = TimelineRules.retentionMillis + 2
    state.playlists[0].entries = ["new", "late", "next"].map { Entry(episodeId: $0, position: 0, positionAt: 0) }
    state.playlists[0].history = (0..<499).map { HistoryItem(episodeId: "e\($0)", finishedAt: $0 == 498 ? 2 : 1) }
    state.playlists[0].timeline = [.init(at: 1, episodeId: "new", position: 3)]
    let old = Change.markPlayed(episodeId: "late", source: .playback(playlistId: id))
    let legacy = applying(state, [.markPlayed(episodeId: "new", source: .playback(playlistId: id)), old], at: 3)
    #expect(legacy.playlists[0].history.count == 500)
    #expect(legacy.playlists[0].rewindHistory == nil)
    state = StateRules.apply(state, change: .finishEntry(episodeId: "new", playlistId: id), at: now + 10_000)
    state = try JSONDecoder().decode(State.self, from: JSONEncoder().encode(state))
    #expect(state.playlists[0].history.count == 500)
    state = StateRules.apply(state, change: old, at: 3)
    #expect(state.playlists[0].history.count == 501)
    #expect(state.playlists[0].history.last?.episodeId == "e498")
    state = StateRules.apply(state, change: .reportPosition(playlistId: id, episodeId: "next", position: 5, listenedAt: now + 1), at: now + 1)
    #expect(state.playlists[0].history.count == 500)
    #expect(state.playlists[0].history.last?.episodeId == "e497")
}

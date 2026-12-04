#if os(macOS)
import Observation
import PodListData
import SwiftUI

@MainActor @Observable
final class StoredPlaylistTimeline {
    struct Input: Equatable {
        let database: LocalDatabase
        let id: String
        let trashed: Bool

        static func == (lhs: Self, rhs: Self) -> Bool {
            lhs.database === rhs.database && lhs.id == rhs.id && lhs.trashed == rhs.trashed
        }
    }

    private(set) var projection: PlaylistTimelineProjection?
    @ObservationIgnored private var generation = 0
    @ObservationIgnored private var expiry: Task<Void, Never>?

    func run(_ input: Input) async {
        generation &+= 1
        let current = generation
        projection = nil
        expiry?.cancel()
        let store = input.database.episodeStore
        var applied: Int64 = -1
        func refresh() async {
            guard current == generation, !Task.isCancelled else { return }
            let now = Int64(Date().timeIntervalSince1970 * 1000)
            guard let read = try? await store.timeline(playlistID: input.id, trashed: input.trashed, now: now),
                  read.revision <= store.publishedRevision, read.revision >= applied else { return }
            let next = await Self.prepare(read.value, at: now)
            guard current == generation, !Task.isCancelled, read.revision >= applied else { return }
            applied = read.revision
            projection = next
            expiry?.cancel()
            if let stamp = read.value.nextExpiry {
                expiry = Task {
                    try? await Task.sleep(for: .milliseconds(max(1, stamp - now)))
                    if !Task.isCancelled { await refresh() }
                }
            }
        }
        // Start an isolated read even while the writer is held.
        async let subscription = input.database.subscribeToLibraryChanges()
        await refresh()
        let feed = await subscription
        if applied < min(feed.revision, store.publishedRevision) { await refresh() }
        defer { if generation == current { expiry?.cancel() } }
        for await _ in feed.updates {
            guard generation == current, !Task.isCancelled else { return }
            switch await input.database.libraryChanges(since: max(0, applied), publishedOnly: true) {
            case .reset:
                await refresh()
            case let .changes(_, changes):
                if applied < 0 || changes.contains(where: {
                    $0.affectsEpisodeRows || !$0.stateParts.isDisjoint(with: ["playlist", "setting"])
                }) {
                    await refresh()
                }
            }
        }
    }

    @concurrent private static func prepare(_ snapshot: EpisodeTimeline, at time: Int64) async -> PlaylistTimelineProjection {
        PlaylistTimelineProjection(snapshot, at: time)
    }
}
#endif

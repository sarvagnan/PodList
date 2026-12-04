import AppIntents
import PodListUI
import PodListData

@MainActor
enum IntentDonations {
    static func donate(_ action: ActionDonation, app: ApplicationModel) {
        guard let database = app.database else { return }
        // Capture the Library that accepted the action, even if the user disconnects before donation.
        Task { try? await submit(action, database: database) }
    }

    private static func submit(_ action: ActionDonation, database: LocalDatabase) async throws {
        func episodes(_ ids: [String]) async throws -> [EpisodeEntity] {
            let rows = try await database.episodeStore.automationEpisodes(ids)
            let byID = Dictionary(rows.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })
            return ids.map { id in
                EpisodeEntity(id: id, title: byID[id]?.title ?? "Episode details pending sync",
                              podcast: byID[id]?.podcast ?? "Podcast details pending sync")
            }
        }
        func playlist(_ id: String) async throws -> PlaylistEntity? {
            try await database.episodeStore.automationPlaylistName(id).map { PlaylistEntity(id: id, name: $0) }
        }
        func submit(_ intent: some AppIntent) {
            // Suggestions are best effort and never affect the user's successful action.
            Task { _ = try? await intent.donate() }
        }
        switch action {
        case .play:
            submit(PlayIntent())
        case let .playEpisode(id, target):
            guard let target = try await playlist(target) else { return }
            let intent = PlayEpisodeIntent()
            intent.episode = try await episodes([id])[0]; intent.playlist = target
            submit(intent)
        case let .playInPlaylist(id, target):
            guard let target = try await playlist(target) else { return }
            let intent = PlayInPlaylistIntent()
            intent.episode = try await episodes([id])[0]; intent.playlist = target
            submit(intent)
        case let .add(ids, target, placement):
            guard let target = try await playlist(target) else { return }
            let intent = AddEpisodesIntent()
            intent.episodes = try await episodes(ids); intent.playlist = target
            intent.placement = placement == .next ? .next : .last
            submit(intent)
        case let .star(ids, starred):
            let intent = MarkEpisodesIntent()
            intent.episodes = try await episodes(ids); intent.mark = starred ? .star : .unstar
            submit(intent)
        case let .markPlayed(ids, played):
            let intent = MarkEpisodesIntent()
            intent.episodes = try await episodes(ids); intent.mark = played ? .played : .unplayed
            submit(intent)
        }
    }
}

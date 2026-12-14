#if DEBUG && os(iOS) && targetEnvironment(simulator)
import Foundation
import PodListDomain
import PodListData

/// Isolated tour app only. Both modes use local fixtures. The server case
/// exercises a cached server Library while offline, with no personal origin.
enum PhoneTourFixture {
    static let bundle = "app.podlist.ios.uitour"

    @concurrent static func prepare(mode: String) async throws -> LocalDatabase {
        let standalone = mode != "server"
        let db = try LocalDatabase.open(path: ":memory:", standalone: standalone)
        try await db.ensureStateExists()
        guard mode != "empty" else { return db }
        let now = Int64(Date().timeIntervalSince1970 * 1_000)
        let subscriptions = ["Science", "Design"].map { title in
            Subscription(id: title, feedUrl: "https://example.invalid/\(title)", title: title,
                         author: nil, description: "A sample show", artwork: nil, subscribedAt: now - 1000,
                         unsubscribedAt: nil, playedThreshold: nil, playbackSettings: .init())
        }
        var episodes: [Episode] = []
        let count = mode == "large" ? 10_000 : 215
        for index in 1...count {
            let title = index == 1 ? "The ice telescope" : "Episode \(index)"
            episodes.append(Episode(id: "ep\(index)", subscriptionId: index.isMultiple(of: 2) ? "Design" : "Science",
                                    guid: "guid\(index)", title: title, description: "Show notes about \(index == 215 ? "Saturn" : "light").",
                                    published: now - Int64(index * 60000), duration: 1800, audioUrl: "https://example.invalid/\(index).mp3",
                                    artwork: nil, chapters: [.init(start: 0, title: "Introduction", artwork: nil, url: nil)], audioUpdatedAt: nil))
        }
        try await db.upsertLibrary(subscriptions: subscriptions, episodes: episodes, catalogueComplete: true)
        if !standalone {
            // A cached server Library is ready only after both sync cursors exist.
            try await db.setMeta("initialCatalogueComplete", "true")
            try await db.setMeta("userCursor", "0")
        }
        let active = try await db.loadState().activePlaylistId
        _ = try await db.recordAll([
            .saveView(view: .init(id: "all", name: "All Episodes", filter: .init(), sort: .publishedDesc, limit: nil)),
            .createPlaylist(playlistId: "walk", name: "Walk", clearOnPlayed: false),
            .addEntry(playlistId: active, episodeId: "ep1", placement: .now),
            .addEntry(playlistId: active, episodeId: "ep2", placement: .last),
            .reportPosition(playlistId: active, episodeId: "ep1", position: 120, listenedAt: now - 10000),
            .addEntry(playlistId: "walk", episodeId: "ep1", placement: .now),
            .reportPosition(playlistId: "walk", episodeId: "ep1", position: 45, listenedAt: now - 260000),
            .reportPosition(playlistId: "walk", episodeId: "ep1", position: 300, listenedAt: now - 5000)
        ], at: now - 300000)
        return db
    }
}
#endif

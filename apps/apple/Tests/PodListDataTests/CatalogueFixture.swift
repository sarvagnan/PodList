import PodListDomain
@testable import PodListData

struct CatalogueFixture {
    let metadata: LibrarySnapshot
    let episodes: [Episode]
    let episodeLinks: [String: String]
    var state: State { metadata.state }
    var subscriptions: [Subscription] { metadata.subscriptions }
    var podcastLinks: [String: String] { metadata.podcastLinks }
    var isReady: Bool { metadata.isReady }
}

extension LocalDatabase {
    func readCatalogueFixture() async throws -> CatalogueFixture {
        let metadata = try await readLibraryMetadata()
        let records = try episodeRecords(where: "1")
        return CatalogueFixture(metadata: metadata, episodes: records.map(\.episode),
            episodeLinks: Dictionary(uniqueKeysWithValues: records.compactMap { record in
                record.website.map { (record.episode.id, $0) }
            }))
    }
}

extension BringOverPreview {
    init(source: BringOverSnapshot, destination: CatalogueFixture) {
        let feeds = Dictionary(uniqueKeysWithValues: destination.subscriptions.map { ($0.feedUrl, $0.id) })
        let sourceFeeds = Dictionary(uniqueKeysWithValues: source.subscriptions.map { ($0.id, $0.feedUrl) })
        let bySubscription = Dictionary(grouping: destination.episodes, by: \.subscriptionId)
        let merged = source.episodes.count { episode in
            guard let feed = sourceFeeds[episode.subscriptionId], let id = feeds[feed] else { return false }
            return bySubscription[id]?.contains { $0.guid == episode.guid } == true
        }
        self.init(source: source, mergedSubscriptions: source.subscriptions.count { feeds[$0.feedUrl] != nil },
                  mergedEpisodes: merged)
    }
}

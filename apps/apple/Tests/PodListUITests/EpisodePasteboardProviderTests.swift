#if os(macOS)
import Foundation
import Testing
import UniformTypeIdentifiers
import PodListData
import PodListDomain
@testable import PodListUI

@MainActor
@Test func pasteboardProviderReadsOffscreenMetadataWhenRequested() async throws {
    let db = try LocalDatabase(path: ":memory:")
    let feed = Subscription(id: "feed", feedUrl: "https://example.test/feed", title: "Podcast",
        author: nil, description: nil, artwork: nil, subscribedAt: 0, unsubscribedAt: nil,
        playedThreshold: nil, playbackSettings: .init())
    var episode = Episode(id: "episode", subscriptionId: feed.id, guid: "guid", title: "First title",
        description: "Notes", published: 1, duration: nil, audioUrl: "https://example.test/audio",
        artwork: nil, chapters: [], audioUpdatedAt: nil)
    try await db.upsertLibrary(subscriptions: [feed], episodes: [episode])
    let provider = try #require(db.episodeStore.pasteboardProviders(ids: [episode.id]).first)
    episode.title = "New title"
    try await db.upsertLibrary(subscriptions: [], episodes: [episode])
    let data: Data = try await withCheckedThrowingContinuation { continuation in
        provider.loadDataRepresentation(forTypeIdentifier: UTType.utf8PlainText.identifier) { data, error in
            if let data { continuation.resume(returning: data) }
            else { continuation.resume(throwing: error ?? CocoaError(.fileReadUnknown)) }
        }
    }
    #expect(String(decoding: data, as: UTF8.self) == "New title\nhttps://example.test/audio")
}
#endif

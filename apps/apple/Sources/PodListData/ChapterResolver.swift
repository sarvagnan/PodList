import Foundation
import PodListCore
import PodListDomain

public enum ChapterResolver {
    /// Finds an Episode's Chapters, and the cover inside its audio if the feed gives it none, and saves
    /// them. Failed reads remain retryable, on the next play or download: call this only then, never on
    /// selection or opening details (pod-i18). The same rules as `look_up_chapters` in `packages/core`.
    public static func resolve(episodeID: String, origin: URL?, database: LocalDatabase, stored: URL? = nil,
                               transport: (any SyncTransport)? = nil, publisher: any PublisherReader = PublisherHTTP()) async throws -> [Chapter] {
        let row = try await database.episodeStore.read { db in
            try db.read("""
                SELECT chapters, chapters_url, chapters_fetched_at, audio_url, artwork_url IS NOT NULL AND NOT \(PictureInAudio.isOne("artwork_url"))
                FROM episode WHERE id = ?
                """, [.text(episodeID)]) {
                    (chapters: $0.text(0)!, chaptersURL: $0.text(1), fetched: $0.int(2), audioURL: $0.text(3)!, hasArtwork: $0.int(4) == 1)
                }.first
        }
        let cached = try row.map { try ProtocolJSON.decode([Chapter].self, from: $0.chapters) } ?? []
        let settled = coreChapterLookupCounts(fetchedAt: row?.fetched)
        // A later download can still have Chapters that weren't found without it.
        if settled, !cached.isEmpty || stored == nil { return cached }
        let transport = try transport ?? origin.map { try HttpTransport(address: ServerAddress($0.absoluteString, allowInsecureLocalhost: true)) }
        var chapters: [Chapter] = [], artwork: Artwork?, failed = false
        if transport != nil {
            // The server's own, with links and pictures that the audio doesn't have.
            if cached.contains(where: { $0.url != nil || $0.artwork.flatMap { URL(string: $0.url) }.map { PictureInAudio($0) == nil } == true }) { chapters = cached }
        } else if !settled, let raw = row?.chaptersURL, let url = URL(string: raw) {
            do { chapters = try publisherChapters(await publisher.read(url)) } catch { failed = true }
        }
        // A stored file answers for the audio; the publisher's copy has the same bytes. With a server,
        // that one reads it, once for every Device.
        if chapters.isEmpty || row?.hasArtwork != true {
            let audio = row?.audioURL ?? ""
            do {
                var tag: ID3Chapters.Tag?
                if let stored { tag = try ID3Chapters.stored(stored, audioURL: audio) }
                else if transport == nil, let url = URL(string: audio) { tag = try await ID3Chapters.published(url, publisher: publisher) }
                artwork = tag?.artwork
                if chapters.isEmpty { chapters = tag?.chapters ?? [] }
            } catch { failed = true }
        }
        if settled, chapters.isEmpty, artwork == nil { return cached }
        if let transport, !settled, chapters.isEmpty {
            var allowed = CharacterSet.urlPathAllowed; allowed.remove(charactersIn: "/?#%")
            let encoded = episodeID.addingPercentEncoding(withAllowedCharacters: allowed) ?? ""
            do {
                chapters = try ProtocolJSON.decode([Chapter].self, from: await transport.request(method: "GET", path: "/api/episodes/\(encoded)/chapters", body: nil))
                // The server's Chapters answer even when the file couldn't be read.
                if !chapters.isEmpty { failed = false }
            } catch { failed = true }
        }
        chapters = chapters.filter { $0.start.isFinite && $0.start >= 0 }.sorted { $0.start < $1.start }
        if failed, chapters.isEmpty {
            // Nothing found because a source couldn't be asked is not an answer: the caller retries
            // at the next play or download.
            if cached.isEmpty, artwork == nil { throw ChapterLookupFailure() }
            chapters = cached
        }
        try await database.saveChapters(chapters, artwork: artwork, episodeID: episodeID,
                                        fetchedAt: failed ? nil : coreChapterLookupTime(now: Int64(Date().timeIntervalSince1970 * 1000)),
                                        chaptersURL: row?.chaptersURL, audioURL: row?.audioURL)
        return chapters
    }
    public struct ChapterLookupFailure: Error {}
    public static func publisherChapters(_ data: Data) throws -> [Chapter] {
        struct Item: Decodable { let startTime: Double; let title: String?; let img: String?; let url: String?; let toc: Bool? }
        struct Document: Decodable { let chapters: [Item] }
        return try JSONDecoder().decode(Document.self, from: data).chapters.filter { $0.toc != false && $0.startTime.isFinite }
            .sorted { $0.startTime < $1.startTime }.map { Chapter(start: max(0, $0.startTime), title: $0.title ?? "", artwork: $0.img.map(Artwork.init), url: $0.url) }
    }
}

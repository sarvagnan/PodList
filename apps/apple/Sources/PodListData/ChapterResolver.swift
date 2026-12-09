import Foundation
import PodListDomain

public enum ChapterResolver {
    /// Both paths use the Episode cache. Failed publisher reads remain retryable, on the next play or
    /// download: call this only then, never on selection or opening details (pod-i18).
    public static func resolve(episodeID: String, origin: URL?, database: LocalDatabase, stored: URL? = nil,
                               transport: (any SyncTransport)? = nil, publisher: any PublisherReader = PublisherHTTP()) async throws -> [Chapter] {
        let row = try await database.episodeStore.read { db in
            try db.read("""
                SELECT chapters, chapters_url, chapters_fetched_at, audio_url
                FROM episode WHERE id = ?
                """, [.text(episodeID)]) {
                    (chapters: $0.text(0)!, chaptersURL: $0.text(1), fetched: $0.int(2), audioURL: $0.text(3)!)
                }.first
        }
        let cached = try row.map { try ProtocolJSON.decode([Chapter].self, from: $0.chapters) } ?? []
        if row?.fetched != nil { return cached }
        let transport = try transport ?? origin.map { try HttpTransport(address: ServerAddress($0.absoluteString, allowInsecureLocalhost: true)) }
        // Connected: saved Chapters (the server's, with art and links, or an earlier lookup's) already answer.
        if transport != nil, !cached.isEmpty { return cached }
        var chapters: [Chapter] = [], failed = false, readStored = false
        func readStoredFile(_ stored: URL) {
            do {
                let handle = try FileHandle(forReadingFrom: stored)
                defer { try? handle.close() }
                chapters = ID3Chapters.parse(try handle.read(upToCount: ID3Chapters.probeBytes) ?? Data())
                readStored = true
            } catch { failed = true }
        }
        // Connected: a stored file answers first, so the server is asked only when the file holds
        // none. Catalogue rows carry no chapters_url to tell feed JSON apart (pod-b91).
        if transport != nil, let stored { readStoredFile(stored) }
        if let transport, chapters.isEmpty {
            var allowed = CharacterSet.urlPathAllowed; allowed.remove(charactersIn: "/?#%")
            let encoded = episodeID.addingPercentEncoding(withAllowedCharacters: allowed) ?? ""
            do {
                chapters = try ProtocolJSON.decode([Chapter].self, from: await transport.request(method: "GET", path: "/api/episodes/\(encoded)/chapters", body: nil))
                // The server's Chapters answer even when the file couldn't be read.
                if !chapters.isEmpty { failed = false }
            } catch { failed = true }
        } else if transport == nil, let raw = row?.chaptersURL, let url = URL(string: raw) {
            do { chapters = try publisherChapters(await publisher.read(url)) }
            catch { failed = true }
        }
        if chapters.isEmpty, transport == nil, let stored { readStoredFile(stored) }
        // A stored file already answered for the audio; the publisher's copy has the same bytes.
        if chapters.isEmpty, !readStored, transport == nil, let raw = row?.audioURL, let url = URL(string: raw) {
            do {
                let stage1 = try await publisher.readPrefix(url, bytes: ID3Chapters.initialProbeBytes)
                var probed = stage1
                if let total = ID3Chapters.tagSize(stage1) {
                    let target = min(total, ID3Chapters.probeBytes)
                    if target > stage1.count {
                        let remainder = try await publisher.readRange(url, offset: stage1.count, length: target - stage1.count)
                        probed.append(remainder)
                    }
                }
                chapters = ID3Chapters.parse(probed)
            } catch { failed = true }
        }
        chapters = chapters.filter { $0.start.isFinite && $0.start >= 0 }.sorted { $0.start < $1.start }
        if chapters.isEmpty && !cached.isEmpty { return cached }
        // Nothing found because a source couldn't be asked is not an answer: the caller retries
        // at the next play or download.
        if chapters.isEmpty && failed { throw ChapterLookupFailure() }
        if !failed || !chapters.isEmpty {
            try await database.execute("UPDATE episode SET chapters = ?, chapters_fetched_at = ? WHERE id = ? AND chapters_url IS ? AND audio_url IS ?", [
                .text(try ProtocolJSON.encode(chapters)), failed ? .null : .integer(Int64(Date().timeIntervalSince1970 * 1000)), .text(episodeID),
                .optional(row?.chaptersURL), .optional(row?.audioURL)])
        }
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

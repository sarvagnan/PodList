#if DEBUG && os(iOS) && targetEnvironment(simulator)
import AVFAudio
import Foundation
import PodListDomain
import PodListData

/// Isolated tour app only. All modes use local fixtures. The server case
/// exercises a cached server Library while offline, with no personal origin.
enum PhoneTourFixture {
    static let bundle = "app.podlist.ios.uitour"

    static let opml = """
        <opml version="2.0"><body>
        <outline xmlUrl="https://example.invalid/Science"/>
        <outline xmlUrl="https://example.invalid/History"/>
        <outline xmlUrl="https://example.invalid/History"/>
        <outline xmlUrl="https://example.invalid/Music"/>
        </body></opml>
        """

    /// No real publisher requests. One feed recovers on the first retry.
    actor Publisher: PublisherReader {
        private var failedOnce = false

        func read(_ url: URL) throws -> Data {
            let title = url.lastPathComponent
            guard url.host == "example.invalid", ["History", "Music"].contains(title) else {
                throw URLError(.unsupportedURL)
            }
            if title == "Music" && !failedOnce {
                failedOnce = true
                throw URLError(.timedOut)
            }
            return Data("""
                <rss version="2.0"><channel><title>\(title)</title>
                <item><title>\(title) today</title><guid>\(title)-1</guid>
                <enclosure type="audio/mpeg" url="https://example.invalid/\(title).mp3" length="1234"/>
                </item></channel></rss>
                """.utf8)
        }
    }

    private static let playbackDirectory = URL.applicationSupportDirectory.appending(path: "PhoneTourPlayback")

    // Persist just this scenario across process launches. Use a real local file
    // so the test observes AVPlayer's clock without contacting a publisher.
    @concurrent static func audio(mode: String) async throws -> DownloadStore? {
        guard mode == "playback" || mode == "resume" else { return nil }
        if mode == "playback", FileManager.default.fileExists(atPath: playbackDirectory.path) {
            try FileManager.default.removeItem(at: playbackDirectory)
        }
        let store = try DownloadStore(directory: playbackDirectory.appending(path: "audio"), identifier: bundle + ".audio")
        try await store.start()
        if mode == "playback" {
            let file = playbackDirectory.appending(path: "silence.wav")
            defer { try? FileManager.default.removeItem(at: file) }
            try makeSilence(at: file)
            let size = try file.resourceValues(forKeys: [.fileSizeKey]).fileSize
            try await store.importStored(file, id: "ep1", bytes: Int64(size ?? 0))
        }
        return store
    }

    private static func makeSilence(at url: URL) throws {
        guard let format = AVAudioFormat(commonFormat: .pcmFormatInt16, sampleRate: 8000, channels: 1, interleaved: true),
              let buffer = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: 8000),
              let samples = buffer.int16ChannelData else { throw CocoaError(.fileWriteUnknown) }
        buffer.frameLength = buffer.frameCapacity
        samples[0].update(repeating: 0, count: Int(buffer.frameLength))
        let output = try AVAudioFile(forWriting: url, settings: format.settings, commonFormat: .pcmFormatInt16, interleaved: true)
        for _ in 0..<600 { try output.write(from: buffer) }
    }

    @concurrent static func prepare(mode: String) async throws -> LocalDatabase {
        let standalone = mode != "server"
        let persistent = mode == "playback" || mode == "resume"
        let path = persistent ? playbackDirectory.appending(path: "library.sqlite").path : ":memory:"
        let db = try LocalDatabase.open(path: path, standalone: standalone)
        if mode == "resume" { return db }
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
            var chapters = [Chapter(start: 0, title: "Introduction", artwork: nil, url: nil)]
            if persistent && index == 1 {
                chapters.append(Chapter(start: 120, title: "The detector", artwork: nil, url: nil))
                chapters.append(Chapter(start: 126, title: "First light", artwork: nil, url: nil))
            }
            episodes.append(Episode(id: "ep\(index)", subscriptionId: index.isMultiple(of: 2) ? "Design" : "Science",
                                    guid: "guid\(index)", title: title, description: "Show notes about \(index == 215 ? "Saturn" : "light").",
                                    published: now - Int64(index * 60000), duration: persistent && index == 1 ? 600 : 1800,
                                    audioUrl: "https://example.invalid/\(index).mp3",
                                    artwork: nil, chapters: chapters, audioUpdatedAt: nil))
        }
        try await db.upsertLibrary(subscriptions: subscriptions, episodes: episodes, catalogueComplete: true)
        if standalone {
            // The complete local feeds can be restored by Undo without a publisher request.
            for sub in subscriptions { try await db.setMeta("feedComplete:" + sub.id, "true") }
        } else {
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
        if mode == "stats" {
            let today = Date.now.formatted(Date.ISO8601FormatStyle(timeZone: .current).year().month().day())
            _ = try await db.recordAll([
                .recordListening(amounts: [.init(day: today, subscriptionId: "Science", seconds: 90)]),
                .markPlayed(episodeId: "ep2", source: .user),
                .markPlayed(episodeId: "ep3", source: .playback(playlistId: active))
            ], at: now)
        }
        return db
    }
}
#endif

#if os(macOS)
import AppKit
import Foundation
import ImageIO
import Observation
@testable import PodListData
import PodListDomain
import SwiftUI
import Synchronization
import Testing
@testable import PodListUI

private func ms(_ duration: Duration) -> Double {
    let parts = duration.components
    return Double(parts.seconds) * 1_000 + Double(parts.attoseconds) / 1e15
}

private func fmtMs(_ value: Double) -> String {
    String(format: "%.2f ms", value)
}

private func makeLargeShowNotesHTML(seed: Int, paragraphs: Int) -> String {
    var html = "<style>.note { color: #333; }</style><script>analytics(\(seed));</script>"
    html += "<h2 id=\"intro-\(seed)\">Episode \(seed) Overview</h2>"
    for i in 0..<paragraphs {
        let minute = (i * 3 + seed) % 58
        let second = (i * 7 + seed) % 60
        let ts = String(format: "%02d:%02d", minute, second)
        html += """
        <p>At \(ts) we discuss topic #\(i) &amp; explore &ldquo;supply chains&rdquo;, &quot;pricing&quot;, &#169; 2026 &mdash; &#x2014; with <a href="https://example.org/ep/\(seed)/topic/\(i)">source link \(i)</a> and plain URL https://example.com/notes/\(seed)/\(i).<br/>Additional details in <strong>segment \(i)</strong> &lt;notes&gt;.</p>
        """
    }
    html += "<div id=\"links-\(seed)\"><p>See <a href=\"#intro-\(seed)\">back to top</a> and <a href=\"/guide-\(seed)\">Guide</a>.</p></div>"
    return html
}

private func makeJPEGData(width: Int, height: Int, seed: UInt8) -> Data {
    let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: width, pixelsHigh: height, bitsPerSample: 8,
                               samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
                               bytesPerRow: 0, bitsPerPixel: 0)!
    let ptr = rep.bitmapData!
    let total = rep.bytesPerRow * height
    memset(ptr, Int32(seed), total)
    // Make alpha opaque so downscale can take the fast JPEG path.
    for i in stride(from: 3, to: total, by: 4) {
        ptr[i] = 255
    }
    return rep.representation(using: .jpeg, properties: [.compressionFactor: 0.85])!
}

private func makeOpaquePNGData(width: Int, height: Int, seed: UInt8) -> Data {
    let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: width, pixelsHigh: height, bitsPerSample: 8,
                               samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
                               bytesPerRow: 0, bitsPerPixel: 0)!
    let ptr = rep.bitmapData!
    let total = rep.bytesPerRow * height
    memset(ptr, Int32(seed), total)
    for i in stride(from: 3, to: total, by: 4) {
        ptr[i] = 255
    }
    return rep.representation(using: .png, properties: [:])!
}

private final class BenchPublisher: PublisherReader, Sendable {
    let payloads: [URL: Data]
    init(_ payloads: [URL: Data]) { self.payloads = payloads }
    func readFeed(_ url: URL, etag: String?, lastModified: String?) async throws -> PublisherResponse { throw URLError(.badURL) }
    func read(_ url: URL) async throws -> Data {
        guard let data = payloads[url] else { throw URLError(.fileDoesNotExist) }
        return data
    }
    func readPrefix(_ url: URL, bytes: Int) async throws -> Data { try await read(url) }
}

@Suite("Mac UI Performance Benchmarks", .serialized)
struct MacUIPerformanceTests {

    /// (a) Show-notes HTML parsing & formatting:
    ///     200 large (5-15KB) HTML show notes cold + 1,000 warm cache lookups,
    ///     plus PlaybackShowNotes rich document parsing (50 cold + 500 warm).
    @Test func benchmarkShowNotesParsingAndCaching() throws {
        let clock = ContinuousClock()
        let notes: [String] = (0..<200).map { i in
            // Vary between ~6 KB and ~14 KB
            makeLargeShowNotesHTML(seed: i, paragraphs: 22 + (i % 28))
        }
        let avgBytes = notes.reduce(0) { $0 + $1.utf8.count } / notes.count

        // Cold plain show notes (200 large HTML documents)
        var coldChars = 0
        let coldPlain = clock.measure {
            for html in notes {
                let plain = Presentation.plainShowNotes(html)
                coldChars &+= plain.utf8.count
            }
        }
        #expect(coldChars > 0)
        let samplePlain = Presentation.plainShowNotes(notes[0])
        #expect(!samplePlain.contains("<p>"))
        #expect(!samplePlain.contains("analytics("))
        #expect(samplePlain.contains("© 2026"))
        #expect(samplePlain.contains("—"))
        #expect(samplePlain.contains("& explore"))

        // Warm plain show notes (1,000 repeated lookups across recent notes)
        var warmChars = 0
        let warmPlain = clock.measure {
            for i in 0..<1_000 {
                let plain = Presentation.plainShowNotes(notes[i % 50])
                warmChars &+= plain.utf8.count
            }
        }
        #expect(warmChars > 0)

        // Rich PlaybackShowNotes document (50 cold + 500 warm)
        let base = try #require(URL(string: "https://example.org/ep"))
        let richNotes = Array(notes.prefix(50))
        var richSectionCount = 0
        let coldRich = clock.measure {
            for html in richNotes {
                let doc = PlaybackShowNotes.document(html, duration: 3600, base: base)
                richSectionCount &+= doc.sections.count
            }
        }
        #expect(richSectionCount >= 100)

        var warmRichCount = 0
        let warmRich = clock.measure {
            for i in 0..<500 {
                let doc = PlaybackShowNotes.document(richNotes[i % 25], duration: 3600, base: base)
                warmRichCount &+= doc.sections.count
            }
        }
        #expect(warmRichCount > 0)

        print("""
        [MacUIPerf] (a) Show Notes (avg \(avgBytes) B HTML):
          plainShowNotes 200 cold:        \(fmtMs(ms(coldPlain)))
          plainShowNotes 1,000 warm:      \(fmtMs(ms(warmPlain)))
          PlaybackShowNotes 50 cold:      \(fmtMs(ms(coldRich)))
          PlaybackShowNotes 500 warm:     \(fmtMs(ms(warmRich)))
        """)
    }

    /// (b) Row display / date+duration formatting / playlist membership & state lookup across 2,000 rows.
    @MainActor
    @Test func benchmarkRowDisplayFormattingAndLookups() throws {
        let clock = ContinuousClock()

        // Build 2,000 episodes across 200 subscriptions and 20 playlists
        let subCount = 200
        let epCount = 2_000
        let baseMillis: Int64 = 1_735_689_600_000 // 2025-01-01 00:00:00 UTC
        let subscriptions = (0..<subCount).map { i in
            Subscription(id: "sub-\(i)", feedUrl: "https://feeds.example.test/\(i)", title: "Podcast Show \(i)",
                         author: "Author \(i)", description: "Description \(i)", artwork: nil,
                         subscribedAt: 1, unsubscribedAt: nil, playedThreshold: nil, playbackSettings: .init())
        }
        let episodes = (0..<epCount).map { i in
            Episode(id: "ep-\(i)", subscriptionId: "sub-\(i % subCount)", guid: "guid-\(i)",
                    title: "Episode \(i): Deep Dive Into Architecture",
                    description: "Plain notes for episode \(i)",
                    // Spread across ~180 days (several episodes share each calendar day)
                    published: baseMillis - Int64((i / 11) * 86_400_000 + (i % 11) * 1_800_000),
                    duration: Double(900 + (i % 7200)),
                    audioUrl: "https://cdn.example.test/audio/\(i).mp3",
                    artwork: nil, chapters: [], audioUpdatedAt: 1)
        }
        var state = State.initial()
        state.playlists = (0..<20).map { p in
            let entries = (0..<100).map { j in
                let epIdx = (p * 100 + j) % epCount
                return Entry(episodeId: "ep-\(epIdx)", position: Double((j % 10) * 120), positionAt: 1)
            }
            return Playlist(id: p == 0 ? defaultPlaylistId : "pl-\(p)", name: "Playlist \(p)",
                            isDefault: p == 0, clearOnPlayed: false, entries: entries,
                            cursor: entries.first?.episodeId, history: [], timeline: [])
        }
        state.trash = (0..<10).map { t in
            TrashedPlaylist(playlist: Playlist(id: "trash-\(t)", name: "Trashed \(t)", isDefault: false,
                                               clearOnPlayed: false, entries: [], cursor: nil, history: [], timeline: []),
                            deletedAt: baseMillis)
        }
        for i in stride(from: 0, to: epCount, by: 3) {
            state.episodeStates["ep-\(i)"] = EpisodeState(episodeId: "ep-\(i)",
                                                          played: i.isMultiple(of: 6) ? Played(at: 1, source: .user) : nil,
                                                          starred: i.isMultiple(of: 9))
        }
        let library = LibraryModel(fixture: .init(state: state, subscriptions: subscriptions, episodes: episodes),
                                   deviceID: "bench", now: baseMillis)

        // (b1) Duration formatting: 2,000 rows × 5 passes = 10,000 calls
        var timeBytes = 0
        let durationTime = clock.measure {
            for _ in 0..<5 {
                for ep in episodes {
                    timeBytes &+= Presentation.time(ep.duration ?? 0).utf8.count
                }
            }
        }
        #expect(timeBytes > 0)
        #expect(Presentation.time(65) == "1:05")
        #expect(Presentation.time(3661) == "1:01:01")

        // (b2) Timeline date formatting: 2,000 timestamps
        var timelineBytes = 0
        let timelineTime = clock.measure {
            for ep in episodes {
                timelineBytes &+= Presentation.timelineDate(ep.published).utf8.count
            }
        }
        #expect(timelineBytes > 0)

        // (b3) AppKit NativeEpisodeTable scroll + cell configuration across 2,000 rows
        let rows = episodes.enumerated().map { idx, ep in
            library.row(ep.id, detail: EpisodeDetail(episode: ep, websiteURL: nil, chaptersURL: nil),
                        entry: nil, cursor: nil, ordinal: idx + 1, playlistID: nil)
        }
        let projection = EpisodeListProjection(rows)
        let hostWindow = NSWindow(contentRect: CGRect(x: 0, y: 0, width: 900, height: 600),
                                  styleMask: .titled, backing: .buffered, defer: false)
        hostWindow.isReleasedWhenClosed = false
        defer { hostWindow.close() }
        let coordinator = NativeEpisodeTable.Coordinator()
        let scroll = NativeEpisodeScrollView(podcast: false)
        hostWindow.contentView = scroll
        coordinator.attach(to: scroll)
        defer { coordinator.detach() }
        let table = scroll.table
        let downloaded: Set<String> = Set((0..<200).map { "ep-\($0 * 10)" })
        let config = NativeEpisodeTable(rows: projection, layout: EpisodeTableLayout(width: 900),
                                        selection: .constant(["ep-0"]), anchor: .constant(nil),
                                        activate: { _ in }, contextMenu: { _ in nil },
                                        rowAction: { _, _ in },
                                        isDownloaded: { downloaded.contains($0) })
        coordinator.apply(config, to: scroll)
        scroll.layoutSubtreeIfNeeded()

        let clip = scroll.contentView
        let maxScrollY = max(0, table.bounds.height - clip.bounds.height)
        let scrollSteps = 100
        let scrollTime = clock.measure {
            for step in 0..<scrollSteps {
                let y = maxScrollY * CGFloat(step) / CGFloat(scrollSteps - 1)
                clip.scroll(to: NSPoint(x: 0, y: y))
                scroll.reflectScrolledClipView(clip)
                scroll.layoutSubtreeIfNeeded()
            }
        }

        // Direct cell configuration across 500 rows (cold cell creation + date/badge/ink config)
        let columns = table.tableColumns
        var cellCount = 0
        let cellConfigTime = clock.measure {
            for rowIndex in 0..<500 {
                for column in columns {
                    if let _ = coordinator.tableView(table, viewFor: column, row: rowIndex) {
                        cellCount &+= 1
                    }
                }
            }
        }
        #expect(cellCount == 500 * columns.count)

        // (b4) Memberships & state lookups across 2,000 rows (including episodes not in any playlist)
        var membershipSum = 0
        let lookupTime = clock.measure {
            for i in 0..<epCount {
                membershipSum &+= library.memberships("ep-\(i)").count
            }
            // Also 2,000 episodes with NO playlist memberships
            for i in 0..<epCount {
                membershipSum &+= library.memberships("non-member-\(i)").count
            }
        }
        #expect(membershipSum == 2_000)

        // (b5) WindowContext.reconciled across 200 reconciliations (e.g. search typing / list switches)
        let ctx = WindowContext(destination: .subscriptions, search: "", selection: [],
                                subscriptionSelection: ["sub-0", "sub-1"])
        var reconciledCount = 0
        let reconcileTime = clock.measure {
            for _ in 0..<200 {
                let r = ctx.reconciled(in: library)
                reconciledCount &+= r.subscriptionSelection.count
            }
        }
        #expect(reconciledCount == 400)

        print("""
        [MacUIPerf] (b) Row Display & Lookups (2,000 rows):
          Presentation.time 10,000 calls:         \(fmtMs(ms(durationTime)))
          Presentation.timelineDate 2,000 calls:  \(fmtMs(ms(timelineTime)))
          NativeTable 100-step scroll (2k rows):  \(fmtMs(ms(scrollTime)))
          NativeTable cell config (500 × 4 cols): \(fmtMs(ms(cellConfigTime)))
          LibraryModel.memberships (4k lookups):  \(fmtMs(ms(lookupTime)))
          WindowContext.reconciled (200 calls):   \(fmtMs(ms(reconcileTime)))
        """)
    }

    /// (c) Artwork decode & thumbnail downsampling:
    ///     20× 1500×1500 PNG/JPEG cold decode + 200× warm cache hits.
    @MainActor
    @Test func benchmarkArtworkDecodeAndCaching() async throws {
        let clock = ContinuousClock()
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("mac-ui-perf-art-\(UUID())", isDirectory: true)
        defer { try? FileManager.default.removeItem(at: directory) }

        // Pre-build 20 realistic 1500×1500 artwork originals (mix of JPEG & opaque PNG) outside timing.
        let urls: [URL] = (0..<20).map { URL(string: "https://cdn.example.test/art-\($0).jpg")! }
        let jpegSample = makeJPEGData(width: 1500, height: 1500, seed: 120)
        let pngSample = makeOpaquePNGData(width: 1500, height: 1500, seed: 80)
        var payloads: [URL: Data] = [:]
        for (i, url) in urls.enumerated() {
            payloads[url] = i.isMultiple(of: 2) ? jpegSample : pngSample
        }

        // Case 1: Server-supplied / disk-stored 1500×1500 image decode to thumbnail (128px)
        let serverDir = directory.appendingPathComponent("server", isDirectory: true)
        let serverImages = ArtworkImages(directory: serverDir, publisher: BenchPublisher(payloads),
                                         server: { url in
                                             // Return full-size payload (e.g. unresized or large image) to test decode & downsample
                                             jpegSample
                                         })
        serverImages.origin = URL(string: "https://podlist.example")!

        var decodedColdCount = 0
        var maxDecodedPixels = 0
        let coldServerDecode = await clock.measure {
            for url in urls {
                if let img = await serverImages.image(url, size: .thumbnail) {
                    decodedColdCount += 1
                    if let rep = img.representations.first {
                        maxDecodedPixels = max(maxDecodedPixels, max(rep.pixelsWide, rep.pixelsHigh))
                    }
                }
            }
        }
        #expect(decodedColdCount == 20)
        #expect(maxDecodedPixels == ArtworkImages.Size.thumbnail.rawValue)

        // Warm memory cache hits (200 lookups) via synchronous cachedImage
        var warmHitCount = 0
        let warmHits = clock.measure {
            for i in 0..<200 {
                if serverImages.cachedImage(urls[i % 20], size: .thumbnail) != nil {
                    warmHitCount += 1
                }
            }
        }
        #expect(warmHitCount == 200)

        // Case 2: Standalone downscale + disk store + decode (20× 1500×1500 originals -> 128px)
        let standaloneDir = directory.appendingPathComponent("standalone", isDirectory: true)
        let standaloneImages = ArtworkImages(directory: standaloneDir, publisher: BenchPublisher(payloads))
        var standaloneCount = 0
        let coldStandalone = await clock.measure {
            for url in urls {
                if await standaloneImages.image(url, size: .thumbnail) != nil {
                    standaloneCount += 1
                }
            }
        }
        #expect(standaloneCount == 20)

        print("""
        [MacUIPerf] (c) Artwork Decode & Downsampling (20× 1500×1500):
          Cold decode + thumbnail (20×):          \(fmtMs(ms(coldServerDecode))) (max decoded px: \(maxDecodedPixels))
          Warm memory cache hits (200×):          \(fmtMs(ms(warmHits)))
          Standalone downscale+store+decode (20×): \(fmtMs(ms(coldStandalone)))
        """)
    }

    /// (d) Selection / playback / list update MainActor invalidation count & elapsed time on a 500-entry playlist.
    @MainActor
    @Test func benchmarkPlaylistSelectionAndInvalidations() async throws {
        let clock = ContinuousClock()
        let entryCount = 500
        let episodes = (0..<entryCount).map { i in
            episode("pl-ep-\(i)", subscriptionID: "s", title: "Playlist Episode \(i)",
                    published: 1_735_689_600_000 - Int64(i) * 3_600_000, duration: 1800)
        }
        var state = fixtureState()
        state.playlists[0].entries = episodes.map { Entry(episodeId: $0.id, position: 0, positionAt: 0) }
        state.playlists[0].cursor = episodes.first?.id

        let db = try LocalDatabase(path: ":memory:", standalone: true)
        try await db.saveState(state)
        try await db.upsertLibrary(subscriptions: [subscription()], episodes: episodes)

        let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false, databaseFactory: { _ in db })
        await app.startStandalone()
        await app.playback?.settle()
        let library = try #require(app.library)

        let rows = episodes.enumerated().map { idx, ep in
            library.row(ep.id, detail: EpisodeDetail(episode: ep, websiteURL: nil, chaptersURL: nil),
                        entry: state.playlists[0].entries[idx], cursor: state.playlists[0].cursor,
                        ordinal: idx + 1, playlistID: defaultPlaylistId)
        }
        let projection = EpisodeListProjection(rows)

        let window = NSWindow(contentRect: CGRect(x: 0, y: 0, width: 900, height: 600),
                              styleMask: .titled, backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        defer { window.close() }

        let scroll = NativeEpisodeScrollView(podcast: false)
        window.contentView = scroll
        let coordinator = NativeEpisodeTable.Coordinator()
        coordinator.attach(to: scroll)
        defer { coordinator.detach() }

        var selected: Set<String> = ["pl-ep-0"]
        var rowDownloadChecks = 0
        let selectionBinding = Binding<Set<String>>(get: { selected }, set: { selected = $0 })
        let makeConfig = {
            NativeEpisodeTable(rows: projection, layout: EpisodeTableLayout(width: 900), playlist: true,
                               selection: selectionBinding, anchor: .constant(nil),
                               activate: { _ in }, contextMenu: { _ in nil },
                               rowAction: { _, _ in },
                               isDownloaded: { [app] id in
                                   rowDownloadChecks += 1
                                   return app.isDownloaded(id)
                               })
        }
        coordinator.apply(makeConfig(), to: scroll)
        scroll.layoutSubtreeIfNeeded()
        // Let cell observations start
        try await Task.sleep(for: .milliseconds(20))
        rowDownloadChecks = 0

        // (d1) 100 selection changes on 500-entry playlist table
        let selectionTime = clock.measure {
            for i in 0..<100 {
                let row = (i * 5) % entryCount
                scroll.table.selectRowIndexes(IndexSet(integer: row), byExtendingSelection: false)
            }
        }
        #expect(selected.count == 1)

        // (d2) 50 download progress ticks on an UNRELATED episode while visible rows & inspector watch downloads
        @MainActor final class DownloadInvalidationProbe {
            var count = 0
            private var active = true
            private let read: @MainActor () -> DownloadPhase?
            init(read: @escaping @MainActor () -> DownloadPhase?) {
                self.read = read
                arm()
            }
            func stop() { active = false }
            private func arm() {
                guard active else { return }
                withObservationTracking {
                    _ = read()
                } onChange: { [weak self] in
                    Task { @MainActor [weak self] in
                        guard let self, self.active else { return }
                        self.count += 1
                        self.arm()
                    }
                }
            }
        }
        let watchedID = "pl-ep-1"
        let probe = DownloadInvalidationProbe { app.downloadStatus(for: watchedID)?.phase }
        defer { probe.stop() }

        let downloadTickTime = await clock.measure {
            for step in 1...50 {
                let status = DownloadStatus(phase: .transferring, manual: true,
                                            received: Int64(step * 100_000), total: 10_000_000, error: nil)
                await app.receiveDownloadStatuses(["unrelated-downloading-ep": status])
                await Task.yield()
            }
        }
        // Let any queued MainActor observation callbacks flush
        await Task.yield()
        await Task.yield()
        let unrelatedDownloadInvalidations = probe.count
        #expect(unrelatedDownloadInvalidations == 0)
        #expect(rowDownloadChecks == 0)

        // Verify the watched episode DOES receive updates when its own download state changes
        let watchedStored = DownloadStatus(phase: .stored, manual: true, received: 100, total: 100, error: nil)
        await app.receiveDownloadStatuses([watchedID: watchedStored])
        await Task.yield()
        await Task.yield()
        #expect(probe.count == 1)
        #expect(app.isDownloaded(watchedID))

        // (d3) 50 table apply() passes when only selection changed (must NOT trigger full reloadData)
        var reloads = 0
        let applyTime = clock.measure {
            for i in 0..<50 {
                selected = ["pl-ep-\(i)"]
                if coordinator.apply(makeConfig(), to: scroll) { reloads += 1 }
            }
        }
        #expect(reloads == 0)

        await app.shutdownPlayback()

        print("""
        [MacUIPerf] (d) Playlist Selection & Invalidations (500 entries):
          100 table selection changes:            \(fmtMs(ms(selectionTime)))
          50 download progress ticks:             \(fmtMs(ms(downloadTickTime))) (unrelated invalidations: \(unrelatedDownloadInvalidations), row checks: \(rowDownloadChecks))
          50 selection-only apply() passes:       \(fmtMs(ms(applyTime))) (reloads: \(reloads))
        """)
    }
}
#endif

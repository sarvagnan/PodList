#if os(macOS)
import AppKit
import Foundation
@testable import PodListData
import PodListDomain
import Synchronization
import Testing
@testable import PodListUI

@MainActor private func makeTestWindow(width: CGFloat = 400, height: CGFloat = 100) -> NSWindow {
    let window = NSWindow(contentRect: CGRect(x: 0, y: 0, width: width, height: height),
                          styleMask: .titled, backing: .buffered, defer: false)
    window.isReleasedWhenClosed = false
    return window
}

@Test func dateCacheHandlesNewYorkDSTTransitionBetweenJuneAndJanuary() throws {
    let ny = try #require(TimeZone(identifier: "America/New_York"))
    let locale = Locale(identifier: "en_US")
    let cache = Presentation.DateCache(locale: locale, timeZone: ny, observeSystemChanges: false)

    // 2025-06-01T12:00:00Z (EDT, UTC-4)
    let june1Ms: Int64 = 1_748_779_200_000
    // 2025-01-15T04:30:00Z (EST, UTC-5 -> 2025-01-14 23:30 local!)
    let jan15_0430ZMs: Int64 = 1_736_915_400_000
    // 2025-01-15T05:30:00Z (EST, UTC-5 -> 2025-01-15 00:30 local!)
    let jan15_0530ZMs: Int64 = 1_736_919_000_000

    var expectedShort = Date.FormatStyle(date: .abbreviated, time: .omitted, locale: locale, timeZone: ny)
    expectedShort.timeZone = ny
    var expectedPublished = Date.FormatStyle.dateTime.day().month(.abbreviated).year().locale(locale)
    expectedPublished.timeZone = ny
    var expectedTimeline = Date.FormatStyle(date: .abbreviated, time: .shortened, locale: locale, timeZone: ny)
    expectedTimeline.timeZone = ny

    // Prime the cache in EDT (June 1, 2025) first — this previously poisoned the offset window across winter!
    _ = cache.shortDate(june1Ms)
    _ = cache.tablePublishedDate(june1Ms)
    _ = cache.timelineDate(june1Ms)

    for ms in [jan15_0430ZMs, jan15_0530ZMs] {
        let date = Date(timeIntervalSince1970: Double(ms) / 1000.0)
        #expect(cache.shortDate(ms) == date.formatted(expectedShort))
        #expect(cache.tablePublishedDate(ms) == date.formatted(expectedPublished))
        #expect(cache.timelineDate(ms) == date.formatted(expectedTimeline))
    }
    #expect(cache.shortDate(jan15_0430ZMs) != cache.shortDate(jan15_0530ZMs))
    #expect(cache.tablePublishedDate(jan15_0430ZMs) != cache.tablePublishedDate(jan15_0530ZMs))
}

@Test func dateCacheHandlesInt64MinMaxAndLocaleInvalidation() {
    let utc = TimeZone(secondsFromGMT: 0)!
    let cache = Presentation.DateCache(locale: Locale(identifier: "en_US"), timeZone: utc, observeSystemChanges: false)

    // Floor division must never overflow on Int64.min / Int64.max.
    #expect(Presentation.DateCache.floorDiv(Int64.min, 1000) == -9_223_372_036_854_776)
    #expect(!cache.shortDate(Int64.min).isEmpty)
    #expect(!cache.shortDate(Int64.max).isEmpty)
    #expect(!cache.tablePublishedDate(Int64.min).isEmpty)
    #expect(!cache.timelineDate(Int64.min).isEmpty)

    // Locale invalidation must clear cached dates & ordinals immediately.
    let sampleMs: Int64 = 1_736_919_000_000
    let enDate = cache.shortDate(sampleMs)
    let enOrdinal = cache.ordinal(5)
    #expect(enOrdinal == "5")

    cache.invalidate(locale: Locale(identifier: "ar_EG"), timeZone: utc)
    let arOrdinal = cache.ordinal(5)
    #expect(arOrdinal == 5.formatted(IntegerFormatStyle<Int>(locale: Locale(identifier: "ar_EG"))))
    #expect(arOrdinal != enOrdinal)

    cache.invalidate(locale: Locale(identifier: "fr_FR"), timeZone: utc)
    let frDate = cache.shortDate(sampleMs)
    #expect(frDate != enDate)
}

@MainActor @Test func recyclingNativeEpisodeCellLeavesZeroLeakedObserversAndFiresOnce() {
    let window = makeTestWindow()
    defer { window.close() }
    let cell = NativeEpisodeCell(column: .state)
    window.contentView?.addSubview(cell)

    // Recycle across 100 distinct LibraryValues: detached values must have 0 retained observers.
    var values: [LibraryValue<String>] = []
    for i in 0..<100 {
        let value = LibraryValue("row-\(i)")
        values.append(value)
        cell.observe({ value.value }) { cell, text in
            cell.present(text)
        }
    }
    for i in 0..<99 {
        #expect(values[i].explicitObserverCount == 0)
    }
    #expect(values[99].explicitObserverCount == 1)

    // Re-bind the same cell to the same LibraryValue 100 times and verify only 1 callback fires on mutation.
    let shared = LibraryValue("initial")
    var callbacks = 0
    for _ in 0..<100 {
        cell.observe({ shared.value }) { cell, text in
            callbacks += 1
            cell.present(text)
        }
    }
    #expect(shared.explicitObserverCount == 1)
    callbacks = 0
    shared.set("updated")
    #expect(callbacks == 1)
    #expect(cell.label.stringValue == "updated")

    // prepareForReuse removes the observer immediately in O(1).
    cell.prepareForReuse()
    #expect(shared.explicitObserverCount == 0)
    shared.set("after-reuse")
    #expect(callbacks == 1)
}

private final class SinglePayloadPublisher: PublisherReader, Sendable {
    let data: Data
    let requests = Mutex(0)
    let offline = Mutex(false)
    init(_ data: Data) { self.data = data }
    func readFeed(_ url: URL, etag: String?, lastModified: String?) async throws -> PublisherResponse { throw URLError(.badURL) }
    func read(_ url: URL) async throws -> Data {
        requests.withLock { $0 += 1 }
        if offline.withLock({ $0 }) { throw URLError(.notConnectedToInternet) }
        return data
    }
}

private func makeSolidPNG(width: Int, height: Int) -> Data {
    let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: width, pixelsHigh: height, bitsPerSample: 8,
                               samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
                               bytesPerRow: 0, bitsPerPixel: 0)!
    memset(rep.bitmapData!, 200, rep.bytesPerRow * height)
    return rep.representation(using: .png, properties: [:])!
}

@MainActor @Test func directArtworkPreviewDoesNotPreventOfflineLibraryPersistence() async throws {
    let dir = FileManager.default.temporaryDirectory.appendingPathComponent("podlist-art-preview-\(UUID())", isDirectory: true)
    defer { try? FileManager.default.removeItem(at: dir) }
    let publisher = SinglePayloadPublisher(makeSolidPNG(width: 400, height: 400))
    let images = ArtworkImages(directory: dir, publisher: publisher)
    let url = URL(string: "https://publisher.example/cover.png")!

    // 1. Direct preview loads in memory only (no disk persistence).
    let preview = await images.directImage(url, size: .standard)
    #expect(preview != nil)
    #expect(images.cachedImage(url, size: .standard, direct: true) != nil)
    #expect(images.cachedImage(url, size: .standard, direct: false) == nil)
    let diskFile = ArtworkImages.file(dir, image: url, suffix: "256")
    #expect(!FileManager.default.fileExists(atPath: diskFile.path))

    // 2. Subscribing loads through library image(_:size:), which MUST NOT short-circuit on the direct preview
    // and MUST persist the cover to disk for offline use.
    let libraryImg = await images.image(url, size: .standard)
    #expect(libraryImg != nil)
    #expect(FileManager.default.fileExists(atPath: diskFile.path))

    // 3. Relaunch offline: persisted cover loads from disk with zero network calls.
    publisher.offline.withLock { $0 = true }
    let relaunched = ArtworkImages(directory: dir, publisher: publisher)
    let offlineImg = await relaunched.image(url, size: .standard)
    #expect(offlineImg != nil)
}

@Test func svgArtworkRasterizesWithinRequestedBounds() throws {
    let svg = """
    <svg xmlns="http://www.w3.org/2000/svg" width="100" height="100" viewBox="0 0 100 100">
      <rect width="100" height="100" fill="#1e88e5"/>
      <circle cx="50" cy="50" r="30" fill="#ffffff"/>
    </svg>
    """
    let decoded = try #require(ArtworkImages.decodeImage(Data(svg.utf8), maxShortSide: 128))
    #expect(decoded.width == 128)
    #expect(decoded.height == 128)
}

private final class CancellablePublisher: PublisherReader, Sendable {
    let started = Mutex<CheckedContinuation<Void, Never>?>(nil)
    let cancelled = Mutex(false)
    let payload: Data

    init(_ payload: Data) { self.payload = payload }

    func waitUntilStarted() async {
        await withCheckedContinuation { cont in
            started.withLock { $0 = cont }
        }
    }

    func readFeed(_ url: URL, etag: String?, lastModified: String?) async throws -> PublisherResponse { throw URLError(.badURL) }

    func read(_ url: URL) async throws -> Data {
        started.withLock { cont in
            let current = cont
            cont = nil
            return current
        }?.resume()
        do {
            try await Task.sleep(for: .seconds(10))
            return payload
        } catch {
            cancelled.withLock { $0 = true }
            throw error
        }
    }
}

@MainActor @Test func cancellingLastArtworkWaiterCancelsDetachedWorker() async throws {
    let publisher = CancellablePublisher(makeSolidPNG(width: 200, height: 200))
    let images = ArtworkImages(directory: nil, publisher: publisher)
    let url = URL(string: "https://publisher.example/slow.png")!

    let waiter = Task { await images.directImage(url, size: .thumbnail) }
    await publisher.waitUntilStarted()
    waiter.cancel()
    let result = await waiter.value
    #expect(result == nil)

    // Give the detached worker a moment to observe cancellation.
    for _ in 0..<20 {
        if publisher.cancelled.withLock({ $0 }) { break }
        try await Task.sleep(for: .milliseconds(10))
    }
    #expect(publisher.cancelled.withLock { $0 })
}

@Test func playbackShowNotesHandlesBareWWWAndNBSPAndUnicodeTimestampBoundaries() {
    let text = "Visit www.example.org/notes and https://example.org/page\u{00A0}after. Skip 第1:23章 but seek （2:34）!"
    let attributed = PlaybackShowNotes.prepare(text, duration: 600)
    var links: [(String, URL)] = []
    for run in attributed.runs {
        if let url = run.link {
            links.append((String(attributed[run.range].characters), url))
        }
    }
    #expect(links.contains { $0.0 == "www.example.org/notes" && $0.1 == URL(string: "https://www.example.org/notes")! })
    #expect(links.contains { $0.0 == "https://example.org/page" && $0.1 == URL(string: "https://example.org/page")! })
    #expect(!links.contains { $0.0.contains("1:23") })
    #expect(links.contains { $0.0 == "2:34" && $0.1 == URL(string: "podlist-seek://position/154")! })
}

@Test func showNotesScanningStaysLinearOnAdversarialInputs() {
    let clock = ContinuousClock()
    let elapsed = clock.measure {
        let angles = String(repeating: "<", count: 50_000)
        #expect(Presentation.stripShowNotesMarkup(angles) == angles)

        let unclosedScripts = String(repeating: "<script>", count: 5_000)
        #expect(Presentation.stripScriptAndStyleBlocks(unclosedScripts) == unclosedScripts)
        #expect(Presentation.stripShowNotesMarkup(unclosedScripts).isEmpty)

        let unclosedStyles = String(repeating: "<style>", count: 5_000)
        #expect(Presentation.stripScriptAndStyleBlocks(unclosedStyles) == unclosedStyles)

        let parensURL = "https://example.org/a" + String(repeating: ")", count: 20_000)
        let notes = PlaybackShowNotes.prepare(parensURL, duration: 600)
        let found = notes.runs.compactMap(\.link).first
        #expect(found == URL(string: "https://example.org/a")!)
    }
    #expect(elapsed < .seconds(2))
}

@MainActor @Test func nativeEpisodeCellTitleContainerMirrorsRTLAndClampsNarrowBadge() {
    let window = makeTestWindow()
    defer { window.close() }
    let cell = NativeEpisodeTitleCell()
    window.contentView?.addSubview(cell)

    let ep = Episode(
        id: "e1", subscriptionId: "s1", guid: "g1", title: "Episode Title",
        description: "", published: 0, duration: 600,
        audioUrl: "https://example.test/a.mp3", artwork: nil, chapters: [], audioUpdatedAt: nil
    )
    let row = EpisodeRow(
        id: "e1", episode: ep, shareURL: nil, title: "Episode Title", podcast: "Podcast Name",
        artworkURL: nil, published: 0, length: 600, badge: EpisodeBadge(),
        positionSource: nil, initialPosition: 0, isCursor: true, ordinal: 1,
        available: true, hasChapters: false
    )
    cell.present(row, podcast: "Podcast Name", podcastPage: false, inPlaylist: true,
                 showsPlaybackMark: false, selected: false, isDownloaded: nil)

    // Narrow width: every subview in the text container must stay clamped within container bounds.
    cell.frame = NSRect(x: 0, y: 0, width: 120, height: 44)
    cell.layoutSubtreeIfNeeded()
    let stack = cell.subviews.first as? NSStackView
    let container = stack?.arrangedSubviews[1]
    #expect(container != nil)
    if let container {
        for subview in container.subviews where !subview.isHidden {
            #expect(subview.frame.minX >= -0.5)
            #expect(subview.frame.maxX <= container.bounds.width + 0.5)
        }

        // RTL layout: podcast label sits at the trailing (right) side, badge icon & text to its left.
        container.userInterfaceLayoutDirection = .rightToLeft
        container.frame = NSRect(x: 0, y: 0, width: 300, height: 44)
        container.layout()
        let subviews = container.subviews.filter { !$0.isHidden }
        let podcastLabel = subviews[1]
        let iconView = subviews[2]
        let badgeLabel = subviews[3]
        #expect(podcastLabel.frame.maxX >= container.bounds.width - 1)
        #expect(iconView.frame.maxX <= podcastLabel.frame.minX)
        #expect(badgeLabel.frame.maxX <= iconView.frame.minX)
        #expect(badgeLabel.frame.minX >= 0)
    }
}

@MainActor @Test func downloadCellsStayBoundedOnScrollAndDeliverPostResetUpdates() async throws {
    let dir = FileManager.default.temporaryDirectory.appendingPathComponent("podlist-dl-cells-\(UUID())", isDirectory: true)
    try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: dir) }
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false)

    let window = makeTestWindow()
    defer { window.close() }
    let cell = NativeEpisodeTitleCell()
    window.contentView?.addSubview(cell)

    // Scroll 1,000 rows through a single recycled cell: downloadCells must not accumulate.
    for i in 0..<1_000 {
        let id = "ep-\(i)"
        let row = EpisodeRow(
            id: id, episode: nil, shareURL: nil, title: "Title \(i)", podcast: "Podcast",
            artworkURL: nil, published: 0, length: 600, badge: EpisodeBadge(),
            positionSource: nil, initialPosition: 0, isCursor: false, ordinal: nil,
            available: true, hasChapters: false
        )
        cell.present(row, podcast: "Podcast", podcastPage: false, inPlaylist: false,
                     showsPlaybackMark: false, selected: false, isDownloaded: { [app] id in app.isDownloaded(id) })
    }
    #expect(app.downloadCellCountForTesting <= 1)

    // Post-reset update delivery: cell watching "ep-999" before disconnect/reset MUST observe updates after reset.
    await app.disconnect()
    let stored = DownloadStatus(phase: .stored, manual: true, received: 100, total: 100, error: nil)
    await app.receiveDownloadStatuses(["ep-999": stored])
    #expect(app.isDownloaded("ep-999"))
    // The attached cell should have rebound and updated its downloaded icon to visible.
    let stack = cell.subviews.first as? NSStackView
    let downloadedView = stack?.arrangedSubviews[3]
    #expect(downloadedView?.isHidden == false)
}

@MainActor @Test func directInspectorPreviewUsesRetinaLargeResolution() {
    let url = URL(string: "https://publisher.example/cover.jpg")!
    let preview = ArtworkView(url: url, title: "Podcast", size: 180, direct: true)
    #expect(preview.effectiveResolution == .large)
    let compact = ArtworkView(url: url, title: "Podcast", size: 44, direct: true)
    #expect(compact.effectiveResolution == .thumbnail)
}
#endif

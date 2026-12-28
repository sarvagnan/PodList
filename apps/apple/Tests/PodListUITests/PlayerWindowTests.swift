#if os(macOS) && DEBUG
import AppKit
import Foundation
import class SwiftUI.NSHostingController
import Testing
import PodListData
import PodListDomain
@testable import PodListUI

@MainActor @Test func nowPlayingLibraryWindowGeometry() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    var state = State.initial()
    var row = episode(title: "The long life of a shipping container")
    row.chapters = []
    var rows = (0..<81).map { episode("entry-\($0)", title: "Episode \($0)") }
    rows[40] = row
    state.playlists[0].entries = rows.map { Entry(episodeId: $0.id, position: 0, positionAt: 0) }
    state.playlists[0].cursor = row.id
    var sub = subscription(title: "Market Hours")
    sub.artwork = nil
    try await db.saveState(state)
    try await db.upsertLibrary(subscriptions: [sub], episodes: rows)
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false, databaseFactory: { _ in db })
    await app.start()
    await app.startStandalone()
    let player = PlaybackController(database: db, origin: URL(string: "https://example.com")!,
                                    audio: FakeAudio(), clock: FakePlayerClock().clock, systemIntegration: false)
    player.refresh()
    await player.settle()
    app.installPlaybackForTesting(player)
    let model = WindowModel()
    let root = PodListWindow(app: app, initialDestination: .subscriptions, window: model)
        .environment(\.nowPlayingLayoutProbes, true)
    let host = NSHostingController(rootView: root)
    let window = NSWindow(contentViewController: host)
    window.isReleasedWhenClosed = false
    window.styleMask.insert(.fullSizeContentView)
    window.toolbarStyle = .unified
    if window.toolbar == nil { window.toolbar = NSToolbar(identifier: "player.test") }
    window.toolbar?.isVisible = true
    HiddenTestWindows.orderIn(window)
    defer { HiddenTestWindows.close(window) }

    func descendants(_ view: NSView) -> [NSView] {
        view.subviews.flatMap { [$0] + descendants($0) }
    }
    func frame(_ region: NowPlayingLayoutBounds.Region) -> NSRect? {
        host.view.layoutSubtreeIfNeeded()
        let marker = descendants(host.view).first {
            $0 is NowPlayingLayoutProbe.Marker && $0.accessibilityIdentifier() == region.rawValue
        }
        return marker.map { $0.convert($0.bounds, to: nil) }
    }
    func settle(_ condition: () -> Bool, sourceLocation: SourceLocation = #_sourceLocation) async throws {
        let reached = try await waitForMainActor(budget: .seconds(4), poll: .milliseconds(20), condition)
        try #require(reached, sourceLocation: sourceLocation)
    }
    // Deliver events only to this invisible window. Calling the presentation model
    // directly would miss the title swallowing a click intended for the bar.
    func clickTitle(_ offset: CGFloat) throws {
        let rect = try #require(frame(.titles))
        let point = NSPoint(x: rect.midX, y: rect.midY + offset)
        for type in [NSEvent.EventType.leftMouseDown, .leftMouseUp] {
            let event = try #require(NSEvent.mouseEvent(with: type, location: point, modifierFlags: [],
                timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber,
                context: nil, eventNumber: 1, clickCount: 1, pressure: 1))
            window.sendEvent(event)
        }
    }
    func lists() -> [NSScrollView] {
        descendants(host.view).compactMap { $0 as? NSScrollView }.filter { $0.documentView is NSTableView }
    }

    for width in [1347, 760] {
        window.setContentSize(NSSize(width: width, height: 815))
        try await settle {
            frame(.bar)?.width == CGFloat(width - 28) && frame(.titles) != nil &&
                lists().count >= 2 && lists().contains { $0.contentInsets.top > 0 && $0.contentInsets.bottom > 0 }
        }
        let bar = try #require(frame(.bar))
        let libraryLists = lists()
        let sidebar = try #require(libraryLists.first { $0.contentInsets.top > 0 })
        let toolbarInset = sidebar.contentInsets.top
        func positions() -> [NSRect] {
            libraryLists.flatMap { [$0.convert($0.bounds, to: nil), $0.documentVisibleRect] }
        }
        let original = positions()
        try clickTitle(7)
        try await settle {
            model.nowPlaying.isOpen && frame(.bar)?.maxY == window.contentLayoutRect.maxY - 8
        }
        // The full playlist opens around the playing episode even after
        // the previous expansion was scrolled to the end.
        func queueTable() -> NSTableView? {
            lists().compactMap { $0.documentView as? NSTableView }.first { $0.numberOfRows == rows.count }
        }
        try await settle { queueTable() != nil }
        let table = try #require(queueTable())
        try await settle { abs(table.rect(ofRow: 40).midY - table.visibleRect.midY) < table.rect(ofRow: 40).height }
        table.scrollRowToVisible(0)
        try await settle { table.visibleRect.intersects(table.rect(ofRow: 0)) }
        player.refresh()
        await player.settle()
        #expect(table.visibleRect.intersects(table.rect(ofRow: 0)))
        model.nowPlaying.revealCurrentEpisode()
        try await settle { abs(table.rect(ofRow: 40).midY - table.visibleRect.midY) < table.rect(ofRow: 40).height }
        table.scrollRowToVisible(80)
        try await settle { table.visibleRect.intersects(table.rect(ofRow: 80)) }
        // Check while open. A before/after comparison alone misses the jump.
        #expect(sidebar.contentInsets.top == toolbarInset)
        #expect(positions() == original)
        try clickTitle(-8)
        try await settle { !model.nowPlaying.isOpen && frame(.bar) == bar && frame(.sections) == nil }
        #expect(positions() == original)
    }
}
#endif

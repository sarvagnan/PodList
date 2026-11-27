#if os(macOS)
import AppKit
import Foundation
import Observation
import PodListData
import SwiftUI
import Testing
@testable import PodListUI

@MainActor private func textSizeDefaults() -> (UserDefaults, String) {
    let suite = "PodListTextSizeTests-\(UUID().uuidString)"
    return (UserDefaults(suiteName: suite)!, suite)
}

@Test @MainActor func textSizeDefaultsToActualSizeAndSurvivesReopening() {
    let (defaults, suite) = textSizeDefaults()
    defer { defaults.removePersistentDomain(forName: suite) }
    let preference = MacTextSizePreference(defaults: defaults)
    #expect(preference.percent == 100)
    #expect(preference.scale == 1)
    #expect(!preference.canShrink)
    preference.bigger()
    #expect(preference.percent == 110)
    #expect(defaults.integer(forKey: MacTextSizePreference.key) == 110)
    #expect(MacTextSizePreference(defaults: defaults).percent == 110)
    preference.percent = 180 // The Settings picker uses this same property.
    #expect(MacTextSizePreference(defaults: defaults).scale == 1.8)
    preference.smaller()
    #expect(preference.percent == 170)
    preference.actualSize()
    #expect(MacTextSizePreference(defaults: defaults).percent == 100)
}

@Test @MainActor func textSizeCommandsAndSettingsCannotExceedBounds() {
    let (defaults, suite) = textSizeDefaults()
    defer { defaults.removePersistentDomain(forName: suite) }
    let preference = MacTextSizePreference(defaults: defaults)
    for _ in 0..<30 { preference.bigger() }
    #expect(preference.percent == 200)
    #expect(preference.scale == 2)
    #expect(!preference.canGrow)
    #expect(defaults.integer(forKey: MacTextSizePreference.key) == 200)
    for _ in 0..<30 { preference.smaller() }
    #expect(preference.percent == 100)
    #expect(!preference.canShrink)
    for invalid in [Int.min, -1, 0, 99, 201, Int.max] {
        preference.percent = invalid
        let expected = invalid < 100 ? 100 : 200
        #expect(preference.percent == expected)
        #expect(defaults.integer(forKey: MacTextSizePreference.key) == expected)
        #expect(MacTextSizePreference(defaults: defaults).percent == expected)
    }
}

@Test @MainActor func textSizeClampsPreviouslyStoredOutOfRangeValues() {
    let (defaults, suite) = textSizeDefaults()
    defer { defaults.removePersistentDomain(forName: suite) }
    for (stored, expected) in [(-100, 100), (0, 100), (150, 150), (1000, 200)] {
        defaults.set(stored, forKey: MacTextSizePreference.key)
        #expect(MacTextSizePreference(defaults: defaults).percent == expected)
    }
    defaults.set("invalid", forKey: MacTextSizePreference.key)
    #expect(MacTextSizePreference(defaults: defaults).percent == 100)
}

@Test @MainActor func macSemanticFontsNeedExplicitScalingInsteadOfDynamicType() {
    var environment = EnvironmentValues()
    for style in [Font.body, .caption, .headline, .title2] {
        let original = style.resolve(in: environment.fontResolutionContext).pointSize
        environment.dynamicTypeSize = .accessibility5
        #expect(style.resolve(in: environment.fontResolutionContext).pointSize == original)
        let enlarged = style.scaled(by: 2).resolve(in: environment.fontResolutionContext)
        #expect(abs(enlarged.pointSize - original * 2) < 0.01)
        environment.dynamicTypeSize = .large
    }
}

@Test @MainActor func readingRowsGrowAndWrapAtTwoHundredPercentWithoutAScreen() throws {
    @MainActor func height(scale: CGFloat, width: CGFloat) throws -> Int {
        let row = MacReadingRow {
            Text("An Episode title long enough to wrap across several lines in the reading layout")
                .macContentFont(.headline)
        } metadata: { "Published 15 Nov 2026 · Length 1:25:30 · Unplayed" }
        let renderer = ImageRenderer(content: row.macContentFont(.body)
            .environment(\.macTextScale, scale).frame(width: width))
        return try #require(renderer.cgImage).height
    }
    let actual = try height(scale: 1, width: 320)
    let enlarged = try height(scale: 2, width: 320)
    #expect(enlarged > actual * 2) // Bigger glyphs and additional wrapped lines.
    #expect(try height(scale: 2, width: 220) > enlarged)
}

private struct TextSizePodcastPublisher: PublisherReader {
    func read(_ url: URL) async throws -> Data {
        Data("<rss><channel><title>Science</title><item><guid>guid-a</guid><title>Alpha</title><enclosure url='https://example.com/a.mp3'/></item></channel></rss>".utf8)
    }
}

@MainActor @Observable private final class TextSizePodcastPresentation {
    var showsSettings = false
}

@Test @MainActor func podcastRowsKeepSelectionWhenTextSizeChangesOffscreen() async throws {
    struct Fixture: SwiftUI.View {
        @Bindable var window: WindowModel
        let presentation: TextSizePodcastPresentation
        let app: ApplicationModel
        let editor: LibraryEditingModel
        let preference: MacTextSizePreference

        var body: some SwiftUI.View {
            let podcast = subscription()
            ZStack {
                if let library = app.library {
                    PodcastPageScreen(feedURL: podcast.feedUrl, app: app, editor: editor, library: library,
                                      selection: $window.selection, search: $window.search, savedSort: $window.podcastSort,
                                      scrollAnchor: .constant(nil), displayed: { _ in })
                        .environment(\.libraryPlaybackBarInset, 108)
                        .disabled(presentation.showsSettings)
                    // An offscreen window cannot present a native sheet.
                    if presentation.showsSettings {
                        SubscriptionSettingsScreen(subscription: podcast, library: library, app: app, editor: editor)
                    }
                }
            }
            .macTextSize(preference)
        }
    }

    func firstView<View: NSView>(_ type: View.Type, in view: NSView) -> View? {
        (view as? View) ?? view.subviews.lazy.compactMap { firstView(type, in: $0) }.first
    }

    let (defaults, suite) = textSizeDefaults()
    defer { defaults.removePersistentDomain(forName: suite) }
    let preference = MacTextSizePreference(defaults: defaults)
    let db = try await fixtureDatabase()
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false, databaseFactory: { _ in db })
    await app.startStandalone()
    defer { app.disconnect() }
    let editor = LibraryEditingModel(database: db, source: PodcastLibrary(database: db, publisher: TextSizePodcastPublisher()),
                                     scope: "text-size-test", defaults: defaults)
    let model = WindowModel()
    let presentation = TextSizePodcastPresentation()
    let controller = NSHostingController(rootView: Fixture(window: model, presentation: presentation, app: app, editor: editor, preference: preference))
    let window = NSWindow(contentViewController: controller)
    window.isReleasedWhenClosed = false
    defer { window.close() }
    window.setContentSize(NSSize(width: 900, height: 552))
    let root = try #require(window.contentView)

    func layoutRows() async throws -> NSTableView {
        for _ in 0..<5 {
            root.layoutSubtreeIfNeeded()
            await Task.yield()
        }
        let native = try #require(firstView(NSTableView.self, in: root))
        for row in 0..<native.numberOfRows {
            for column in 0..<native.numberOfColumns {
                _ = native.view(atColumn: column, row: row, makeIfNecessary: true)
            }
        }
        return native
    }

    let actualSize = try await layoutRows()
    #expect(actualSize.numberOfColumns == 4)
    #expect(actualSize.numberOfRows == 2)
    let tableInteractions = try #require(firstView(MacRowScroll.Probe.self, in: root))

    model.search = "Alpha"
    #expect(try await layoutRows().numberOfRows == 1)
    model.search = ""
    model.selection = ["b"]
    presentation.showsSettings = true
    #expect(try await layoutRows() === actualSize)
    #expect(actualSize.selectedRow == 0)

    preference.bigger()
    let readingSize = try await layoutRows()
    #expect(readingSize !== actualSize)
    #expect(readingSize.numberOfRows == 3) // Sort header plus two Episodes.
    #expect(readingSize.selectedRow == 1)
    let listInteractions = try #require(firstView(MacRowScroll.Probe.self, in: root))
    #expect(listInteractions !== tableInteractions)

    model.selection = ["a"]
    for _ in 0..<9 {
        preference.bigger()
        let native = try await layoutRows()
        #expect(native === readingSize)
        #expect(native.selectedRow == 2)
        #expect(firstView(MacRowScroll.Probe.self, in: root) === listInteractions)
    }

    preference.actualSize()
    let restored = try await layoutRows()
    #expect(restored !== readingSize)
    #expect(restored.numberOfColumns == 4)
    #expect(restored.selectedRow == 1)
    #expect(model.selection == ["a"])
    #expect(!window.isVisible)
}
#endif

#if os(macOS)
import AppKit
import Foundation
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

@Test @MainActor func podcastRowsKeepSelectionWhenTextSizeChangesOffscreen() async throws {
    struct Fixture: SwiftUI.View {
        @Bindable var window: WindowModel
        let settings: PodcastSettingsPresentation
        let app: ApplicationModel
        let editor: LibraryEditingModel
        let preference: MacTextSizePreference

        var body: some SwiftUI.View {
            let podcast = subscription()
            Group {
                if let library = app.library {
                    PodcastPageScreen(feedURL: podcast.feedUrl, app: app, editor: editor, library: library,
                                      selection: $window.selection, search: $window.search,
                                      scrollAnchor: .constant(nil), displayed: { _ in }, settings: settings)
                        .environment(\.libraryPlaybackBarInset, 108)
                }
            }
            .macContentFont(.body)
            .macTextSize(preference)
            .frame(width: 900, height: 552)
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
    let settings = PodcastSettingsPresentation()
    let controller = NSHostingController(rootView: Fixture(window: model, settings: settings, app: app, editor: editor, preference: preference))
    let window = NSWindow(contentViewController: controller)
    window.isReleasedWhenClosed = false
    defer { HiddenTestWindows.close(window) }
    window.setContentSize(NSSize(width: 900, height: 552))
    HiddenTestWindows.orderIn(window)
    let root = try #require(window.contentView)

    func layoutRows() async throws -> NSTableView {
        for _ in 0..<8 {
            root.superview?.layoutSubtreeIfNeeded()
            root.layoutSubtreeIfNeeded()
            try await Task.sleep(for: .milliseconds(20))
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
    #expect(actualSize is NativeEpisodeNSTableView)
    #expect(actualSize.numberOfColumns == 4)
    #expect(actualSize.numberOfRows == 2)

    model.search = "Alpha"
    #expect(try await layoutRows().numberOfRows == 1)
    model.search = ""
    model.selection = ["b"]
    #expect(try await layoutRows() === actualSize)
    let openWindows = Set(NSApp.windows.map(ObjectIdentifier.init))
    settings.present(at: preference.scale)
    #expect(try await layoutRows() === actualSize)
    // NSHostingController can present the SwiftUI sheet as a separate window.
    let sheet = try #require(window.attachedSheet ?? NSApp.windows.first {
        $0.isVisible && !openWindows.contains(ObjectIdentifier($0))
    })
    #expect(sheet.alphaValue == 0, "HiddenTestWindows hides the sheet before AppKit attaches it")
    #expect(actualSize.selectedRow == 0)

    for _ in 0..<3 {
        preference.bigger()
        #expect(try await layoutRows() === actualSize)
    }
    preference.actualSize()
    #expect(try await layoutRows() === actualSize)
    settings.isPresented = false
    #expect(try await layoutRows() === actualSize)
    #expect(!sheet.isVisible)
    #expect(settings.pageTextScale == nil)

    preference.bigger()
    let readingSize = try await layoutRows()
    #expect(readingSize !== actualSize)
    #expect(readingSize.numberOfRows == 2)
    #expect(readingSize.selectedRow == 0)
    let listInteractions = try #require(firstView(MacRowScroll.Probe.self, in: root))
    #expect(firstView(NativeEpisodeNSTableView.self, in: root) == nil)

    model.selection = ["a"]
    for _ in 0..<9 {
        preference.bigger()
        let native = try await layoutRows()
        #expect(native === readingSize)
        #expect(native.selectedRow == 1)
        #expect(firstView(MacRowScroll.Probe.self, in: root) === listInteractions)
    }

    preference.actualSize()
    let restored = try await layoutRows()
    #expect(restored !== readingSize)
    #expect(restored is NativeEpisodeNSTableView)
    #expect(restored.numberOfColumns == 4)
    #expect(restored.selectedRow == 1)
    #expect(model.selection == ["a"])
    #expect(window.alphaValue == 0)
}
#endif

import AppKit
import Foundation
import QuartzCore
import XCTest
import XCUIAutomation

/// `PODLIST_UI_SHARED_LIBRARY=0 ui-tour.sh` leaves a marker in the guest, and the app then runs on Swift's engine.
private func usesSharedLibrary(in run: URL) -> Bool {
    !FileManager.default.fileExists(atPath: run.appendingPathComponent("no-shared-library").path)
}
func sharedLibraryArguments(in run: URL) -> [String] {
    // Nothing is passed for the shared engine, so that this checks the app's own default.
    usesSharedLibrary(in: run) ? [] : ["-useSharedLibrary", "NO"]
}
/// The app falls back to its own engine without saying so on screen, and then the run would prove nothing.
func assertLibraryEngine(in run: URL, data: URL, file: StaticString = #filePath, line: UInt = #line) throws {
    let lent = try FileManager.default.contentsOfDirectory(atPath: data.path).contains { $0.hasSuffix(".sqlite.rust") }
    XCTAssertEqual(lent, usesSharedLibrary(in: run), "The Library is on the wrong engine", file: file, line: line)
}

/// A foreground tour using public UI routes and tour-only operation delays.
@MainActor
final class PodListUITour: XCTestCase {
    private var app: XCUIApplication!
    private var appearance = ""
    private var entryUndoInput: String?
    private var library: XCUIElement {
        // The scene identifier stays the same when the sidebar is hidden.
        app.windows.matching(NSPredicate(format: "identifier BEGINSWITH %@", "library-AppWindow-")).firstMatch
    }

    private var nowPlayingClose: XCUIElement { library.buttons["nowPlaying.close"] }
    private var playerBar: XCUIElement {
        library.descendants(matching: .any).matching(identifier: "library.player").firstMatch
    }
    private var nowPlayingSheet: XCUIElement {
        library.descendants(matching: .any).matching(identifier: "nowPlaying.sheet").firstMatch
    }

    func testLight() throws { try tour("Light") }
    func testDark() throws { try tour("Dark") }
    func testBordersLight() throws { try tour("Light", showBorders: true) }
    func testBordersDark() throws { try tour("Dark", showBorders: true) }
    /// ui-tour.sh --timings: only the response-timing runs, for quick performance checks.
    func testTimingsLight() throws { try tour("Light", timingsOnly: true) }
    /// ui-tour.sh --drags: only the checks that drag Episodes, so nothing earlier in the tour can hide them.
    func testDragsLight() throws { try tour("Light", dragsOnly: true) }

    private func tour(_ style: String, showBorders: Bool = false, timingsOnly: Bool = false, dragsOnly: Bool = false) throws {
        continueAfterFailure = false
        appearance = (showBorders ? "borders-" : "") + style.lowercased()
        let env = ProcessInfo.processInfo.environment
        let runDirectory = try XCTUnwrap(env["PODLIST_UI_RUN_DIRECTORY"])
        guard FileManager.default.fileExists(atPath: URL(fileURLWithPath: runDirectory).appendingPathComponent("uitour-vm").path) else {
            throw NSError(domain: "PodListUITour", code: 3, userInfo: [NSLocalizedDescriptionKey: "UI tours require a throwaway VM; use PODLIST_UI_VM with ui-tour.sh"])
        }
        // AppKit implements this getter on macOS 27, but the SDK does not declare it.
        let workspace = NSWorkspace.shared
        let key = "accessibilityDisplayShouldShowBorders"
        if workspace.responds(to: NSSelectorFromString(key)) {
            let actual = try XCTUnwrap(workspace.value(forKey: key) as? Bool, "Could not read Show Borders in the guest")
            XCTAssertEqual(actual, showBorders, "Guest Show Borders must be \(showBorders ? "on" : "off") before \(appearance) captures")
        } else {
            XCTAssertFalse(showBorders, "Show Borders verification requires NSWorkspace.\(key) in the guest")
        }
        let root = URL(fileURLWithPath: runDirectory, isDirectory: true)
        let fixture = root.appendingPathComponent(appearance, isDirectory: true)
        let origin: String
        if timingsOnly || dragsOnly {
            origin = try XCTUnwrap(env["PODLIST_UI_SERVER_ORIGIN"])
        } else {
            origin = try String(contentsOf: fixture.appendingPathComponent("origin"), encoding: .utf8)
        }
        let data = fixture.appendingPathComponent("data", isDirectory: true)
        let timings = data.appendingPathComponent("response-timings-\(UUID()).tsv")
        try launch(from: root, copy: appearance, style: style, origin: origin, timings: showBorders ? nil : timings,
                   delayEntryUndo: !showBorders && !timingsOnly && !dragsOnly,
                   delayOperations: style == "Light" && !showBorders && !timingsOnly && !dragsOnly)
        defer { app.terminate() }
        try ready(library)
        try ready(library.buttons["Open Market Hours, Subscription"])
        try ready(library.buttons["Open Now Playing"])
        try assertLibraryEngine(in: root, data: data)
        if timingsOnly {
            // A fresh VM and app are cold; the full tour times them about ten minutes in.
            try recordResponseTimings(from: timings, warmUpRuns: 3, includePlayback: true)
            return
        }
        if dragsOnly {
            try checkEpisodeDrag(count: 1, into: "Commute")
            try checkEpisodeDrag(count: 2, into: "Commute")
            try checkReorderDrags()
            return
        }
        if showBorders {
            try captureShowBorders()
            return
        }
        try captureLibrary(timings: timings, style: style, origin: origin)
        app.terminate()
        try captureLargeSidebar(from: root, style: style)
    }

    private func launch(from root: URL, copy: String, style: String, origin: String, timings: URL? = nil,
                        delayEntryUndo: Bool = false, delayOperations: Bool = false) throws {
        let bundleURL = root.appendingPathComponent(copy + "/PodList.app")
        let info = try NSDictionary(contentsOf: bundleURL.appendingPathComponent("Contents/Info.plist"), error: ())
        let identifier = try XCTUnwrap(info["CFBundleIdentifier"] as? String)
        // Fail before launching if invoked directly with the production app or server.
        guard identifier.hasPrefix("app.podlist.uitour.") else {
            throw NSError(domain: "PodListUITour", code: 1,
                          userInfo: [NSLocalizedDescriptionKey: "Refusing to launch a production bundle identity"])
        }
        let icon = try XCTUnwrap(info["CFBundleIconFile"] as? String)
        XCTAssertEqual(icon, "PodList.icns")
        let resources = bundleURL.appendingPathComponent("Contents/Resources", isDirectory: true)
        XCTAssertTrue(FileManager.default.fileExists(atPath: resources.appendingPathComponent(icon).path))
        let server = try XCTUnwrap(URLComponents(string: origin))
        guard server.scheme == "http", server.host == "127.0.0.1", server.port != nil,
              server.path.isEmpty, server.user == nil, server.password == nil,
              server.query == nil, server.fragment == nil else {
            throw NSError(domain: "PodListUITour", code: 2,
                          userInfo: [NSLocalizedDescriptionKey: "Refusing to launch against a non-demo server origin"])
        }
        let data = root.appendingPathComponent(copy + "/data", isDirectory: true)
        XCTAssertTrue(FileManager.default.fileExists(atPath: data.path))
        app = XCUIApplication(url: bundleURL)
        app.launchEnvironment["PODLIST_UI_DATA_DIRECTORY"] = data.path
        app.launchEnvironment["PODLIST_UI_WATCHDOG"] = "1"
        if let timings { app.launchEnvironment["PODLIST_UI_TIMINGS_FILE"] = timings.path }
        if delayEntryUndo {
            let token = UUID().uuidString
            entryUndoInput = "app.podlist.uitour.entry-undo.\(token)"
            app.launchEnvironment["PODLIST_UI_DELAY_ENTRY_UNDO"] = token
        } else {
            entryUndoInput = nil
        }
        if delayOperations { app.launchEnvironment["PODLIST_UI_DELAY_OPERATIONS"] = "1" }
        app.launchArguments = ["-PodList.serverOrigin", origin, "-PodList.appearance", style,
                               "-PodList.mcpEnabled", "NO", "-PodList.cliEnabled", "NO",
                               "-AppleKeyboardUIMode", "3",
                               "-ApplePersistenceIgnoreState", "YES"] + sharedLibraryArguments(in: root)
        app.launch()
    }

    private func captureLibrary(timings: URL, style: String, origin: String) throws {
        let sidebar = library.outlines["Sidebar"]
        try ready(sidebar)
        XCTAssertGreaterThanOrEqual(sidebar.frame.width, 180, "The first-launch sidebar must respect its minimum width")
        let libraryStatus = library.descendants(matching: .any).matching(identifier: "library.status").firstMatch
        try ready(libraryStatus)
        XCTAssertTrue(sidebarItem("Commute").exists, "The appearance must start with a freshly seeded Commute")
        XCTAssertFalse(sidebarItem("Commute edited").exists, "This appearance inherited another pass’s rename")
        XCTAssertGreaterThan(libraryStatus.frame.height, 0)
        XCTAssertLessThanOrEqual(libraryStatus.frame.height, 33, "Sync and edit feedback must share one compact row")
        XCTAssertFalse(sidebar.images["Clear on Played on"].exists, "Clear on Played must not repeat the Add to a Playlist glyph")
        // A combined sidebar row exposes its description as a static text value.
        let defaultRow = sidebar.descendants(matching: .any).matching(identifier: "sidebar.Default").firstMatch
        XCTAssertTrue((defaultRow.label + " " + String(describing: defaultRow.value ?? "")).contains("Clear on Played on"),
                      "Removing the glyph must retain Clear on Played in the row's accessibility description")
        XCTAssertFalse(library.buttons["Pause"].exists, "The restored player must be paused")
        try capture("01-subscriptions")
        try ready(text("The long life of a shipping container", in: playerBar))
        XCTAssertFalse(playerBar.buttons["player.chapter"].exists)
        try capture("player-bar-no-chapters")
        try click(playerBar.buttons["player.title"])
        try waitForNowPlayingToExpand()
        try click(playerBar.buttons["player.title"])
        try waitForNowPlayingToClose()
        try checkOPMLOpenShortcut()

        try openNewThisWeek()
        try checkViewHeaderSort()
        let firstEpisodeTitle = "Who sets the price of rice?"
        let initialFirstRowOffset = try firstEpisodeOffset(title: firstEpisodeTitle)
        let leadingTitleX = library.staticTexts["New this week"].firstMatch.frame.minX
        XCTAssertFalse(library.toolbars.buttons["New View…"].exists)
        XCTAssertGreaterThanOrEqual(library.frame.width, 950)
        assertLibraryPanes(sidebar: true, inspector: false, after: "opening a View with no selection")
        let playerTop = library.buttons["Open Now Playing"].frame.minY
        let fullyVisibleRows = episodeRows.allElementsBoundByIndex.filter {
            $0.frame.height > 4 && $0.frame.minY >= episodeList.frame.minY && $0.frame.maxY <= playerTop
        }
        XCTAssertGreaterThanOrEqual(fullyVisibleRows.count, min(8, episodeRows.count), "At least eight Episodes should fit when available")
        try capture("02-new-this-week")
        try searchLibraryWithShortcut()
        assertLibraryPanes(sidebar: true, inspector: false, after: "opening Library Search at default width")
        try openNewThisWeek()
        try selectFirstEpisode()
        try assertInspectorActionTargets()
        try assertUnplayedEpisode()
        try capture("03-episode-inspector")
        XCTAssertGreaterThanOrEqual(episodeList.frame.width, 450, "The Inspector must leave room for the list")
        try hideInspector()
        try navigate("Subscriptions")
        try ready(library.buttons["Open Market Hours, Subscription"])
        try openNewThisWeek()
        XCTAssertEqual(try firstEpisodeOffset(title: firstEpisodeTitle), initialFirstRowOffset, accuracy: 1,
                       "Returning to a short View must keep its first row below the column header")
        let restoredSelection = XCTNSPredicateExpectation(predicate: NSPredicate { [self] _, _ in
            episodeRows.firstMatch.exists && episodeRows.firstMatch.isSelected
        }, object: nil)
        XCTAssertEqual(XCTWaiter.wait(for: [restoredSelection], timeout: 5), .completed,
                       "Returning to the View must restore selection")
        XCTAssertFalse(episodeInspector.exists, "Restored selection must respect the hidden Inspector")
        // A click, even on the restored row, is an explicit request to show the Episode.
        try firstEpisodePoint().click()
        try ready(text(firstEpisodeTitle, in: episodeInspector))
        XCTAssertFalse(episodeInspector.buttons["Show in Window"].exists)
        app.typeKey("i", modifierFlags: [.command, .option])
        XCTAssertTrue(episodeInspector.waitForNonExistence(timeout: 5))
        episodeList.typeKey(.downArrow, modifierFlags: [])
        XCTAssertTrue(episodeRows.element(boundBy: 1).wait(for: \.isSelected, toEqual: true, timeout: 5))
        try ready(episodeInspector)
        try focusListSearch()
        app.typeText("no matching tour episode")
        try ready(text("No Matching Episodes"))
        assertLibraryPanes(sidebar: true, inspector: false, after: "clearing the selection through Search")
        app.typeKey(.escape, modifierFlags: [])
        try selectFirstEpisode()
        try ready(episodeInspector)
        app.typeText("jo")
        let joinery = episodeRows.containing(.staticText, identifier: "Joinery without screws").firstMatch
        try ready(joinery)
        XCTAssertTrue(joinery.isSelected, "Type-select must select the Episode by title")
        XCTAssertTrue(library.frame.contains(joinery.frame), "Type-select must reveal the match")
        try ready(text("Joinery without screws", in: episodeInspector))
        try navigate("Starred")
        try capture("04-starred")
        let overview = library.descendants(matching: .any).matching(identifier: "views.list").firstMatch
        let overviewRow = sidebar.outlineRows.containing(.staticText, identifier: "sidebar.All Views").firstMatch
        try ready(overviewRow)
        XCTAssertFalse(overviewRow.isSelected)
        try menuCommand("Saved Views", "Show All Views", until: overview)
        XCTAssertTrue(overviewRow.wait(for: \.isSelected, toEqual: true, timeout: 5))
        try capture("05-all-views")
        try focusListSearch()
        app.typeText("starred")
        try ready(text("Starred", in: overview))
        XCTAssertFalse(text("New this week", in: overview).exists)
        app.typeKey("a", modifierFlags: .command)
        app.typeText("view name that does not exist")
        try ready(text("No Matching Views"))
        app.typeKey(.escape, modifierFlags: [])
        try ready(text("New this week", in: overview))
        try navigate("Starred")
        try navigate("All Views")
        try ready(overview)
        XCTAssertTrue(overviewRow.wait(for: \.isSelected, toEqual: true, timeout: 5))

        try navigate("Default")
        try ready(episodeList)
        XCTAssertEqual(library.staticTexts["Default"].firstMatch.frame.minX, leadingTitleX, accuracy: 1,
                       "The Playlist title must retain the library's leading title position")
        assertLibraryPanes(sidebar: true, inspector: false, after: "opening a Playlist with no selection")
        let searchField = librarySearchField
        try ready(searchField)
        XCTAssertEqual(searchField.label, "Search this list")
        XCTAssertGreaterThan(searchField.frame.width, 80, "Search must leave room for typing beside its scope")
        try capture("06-default-playlist")
        let closedHeader = playlistHeaderFrames
        try assertPlaylistToolbarActions(hasSelection: false)
        XCTAssertFalse(library.toolbars.buttons["New Playlist…"].exists)
        let firstEntry = episodeRows.firstMatch
        let firstEntryPoint = try firstEpisodePoint()
        let clickLocation = firstEntryPoint.screenPoint
        let firstEntryBefore = firstEntry.frame
        firstEntryPoint.click()
        assertLibraryPanes(sidebar: true, inspector: true, after: "selecting the first Entry")
        XCTAssertTrue(firstEntry.isSelected)
        XCTAssertTrue(firstEntry.frame.contains(clickLocation), "The clicked point must remain inside the selected Entry")
        XCTAssertEqual(firstEntry.frame.minY, firstEntryBefore.minY, accuracy: 1, "Opening the Inspector moved the selected Entry vertically")
        try assertPlaylistToolbarActions(hasSelection: true)
        let openHeader = playlistHeaderFrames
        assertPlaylistHeader(openHeader)
        XCTContext.runActivity(named: "Inspector open: Playlist section dx \(openHeader.section.minX - closedHeader.section.minX) pt, Play dx \(openHeader.play.minX - closedHeader.play.minX) pt, Inspector toggle dx \(openHeader.inspector.minX - closedHeader.inspector.minX) pt, clicked Entry width \(firstEntryBefore.width) to \(firstEntry.frame.width) pt") { _ in }
        try assertInspectorActionTargets()
        try capture("07-entry-inspector")
        if style == "Light" { try assertMoveMenus(up: false, down: true) }
        let firstInspectorTitle = episodeInspector.staticTexts.matching(identifier: "inspector.episodeTitle").firstMatch
        let firstInspectorValue = firstInspectorTitle.value as? String
        let inspector = episodeInspector
        let inspectorScroll = inspector.elementType == .scrollView ? inspector : inspector.scrollViews.firstMatch
        let notes = inspectorScroll.staticTexts.matching(NSPredicate(
            format: "value == %@ OR label == %@", "Show Notes", "Show Notes")).firstMatch
        try ready(inspectorScroll)
        inspectorScroll.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.4)).hover()
        try reveal(notes, in: inspectorScroll, requireVisibleFrame: true)

        let secondEntry = episodeRows.element(boundBy: 1)
        try ready(secondEntry)
        secondEntry.coordinate(withNormalizedOffset: CGVector(dx: 0.12, dy: 0.5)).click()
        XCTAssertTrue(secondEntry.isSelected)
        assertLibraryPanes(sidebar: true, inspector: true, after: "selecting another Entry")
        let titleReset = Date().addingTimeInterval(10)
        while Date() < titleReset {
            if firstInspectorTitle.exists, firstInspectorTitle.value as? String != firstInspectorValue,
               episodeInspector.frame.contains(firstInspectorTitle.frame) { break }
            Thread.sleep(forTimeInterval: 0.2)
        }
        XCTAssertNotEqual(firstInspectorTitle.value as? String, firstInspectorValue)
        XCTAssertTrue(episodeInspector.frame.contains(firstInspectorTitle.frame), "A new selection must reset the Inspector to its title")
        assertPlaylistHeader(openHeader)
        if style == "Light" {
            let lastEntry = episodeRows.allElementsBoundByIndex.last
            let row = try XCTUnwrap(lastEntry)
            row.coordinate(withNormalizedOffset: CGVector(dx: 0.12, dy: 0.5)).click()
            XCTAssertTrue(row.wait(for: \.isSelected, toEqual: true, timeout: 5))
            try assertMoveMenus(up: true, down: false)
        }

        try segment("History")
        assertLibraryPanes(sidebar: true, inspector: false, after: "opening History without a selection")
        XCTAssertTrue(searchField.waitForNonExistence(timeout: 5), "History has no This list filter")
        assertPlaylistHeader(openHeader)
        let historyHeader = playlistHeaderFrames
        try capture("08-history")
        let historyDescription = text("Manual Played marks do not create History")
        try ready(historyDescription)
        try ready(library.buttons["playlist.history.play"])
        XCTAssertLessThanOrEqual(historyDescription.frame.maxY, library.buttons["Open Now Playing"].frame.minY - 22,
                                 "History must fit above the player at the default window size")
        try segment("Listening Timeline")
        try ready(library.descendants(matching: .any).matching(identifier: "Listening Timeline").firstMatch)
        assertLibraryPanes(sidebar: true, inspector: false, after: "opening Listening Timeline")
        XCTAssertTrue(searchField.waitForNonExistence(timeout: 5), "Listening Timeline has no This list filter")
        assertPlaylistHeader(historyHeader)
        XCTAssertFalse(inspectorButton.isEnabled)
        try capture("09-listening-timeline")
        let rewindButtons = library.buttons.matching(identifier: "timeline.rewind")
        let rewind = rewindButtons.firstMatch
        XCTAssertFalse(rewind.exists, "An unselected Timeline must have no row Rewind button")
        try ready(episodeRows.firstMatch)
        let timelineFrame = episodeList.frame
        let rows = episodeRows.allElementsBoundByIndex
        var selectedIndex: Int?
        for (index, row) in rows.enumerated() {
            guard row.frame.height > 4, timelineFrame.minY <= row.frame.midY,
                  row.frame.midY < min(timelineFrame.maxY, library.buttons["Open Now Playing"].frame.minY) else { continue }
            // The title side is a row target regardless of how macOS exposes the List.
            row.coordinate(withNormalizedOffset: CGVector(dx: 0.12, dy: 0.5)).click()
            XCTAssertTrue(row.isSelected, "Clicking a Timeline row must select it")
            if rewind.waitForExistence(timeout: 1) {
                selectedIndex = index
                break
            }
        }
        try ready(rewind)
        XCTAssertTrue(rewind.label.hasSuffix("…"), "Rewind opens a preview and needs an ellipsis")
        XCTAssertEqual(rewindButtons.count, 1, "Only the selected Timeline row can show Rewind")
        try capture("34a-timeline-rewind-button")
        if let selectedIndex, selectedIndex + 1 < rows.count {
            episodeList.typeKey(.downArrow, modifierFlags: [])
            XCTAssertTrue(rows[selectedIndex + 1].isSelected, "Down Arrow must select the next Timeline row")
            episodeList.typeKey(.upArrow, modifierFlags: [])
            XCTAssertTrue(rows[selectedIndex].isSelected)
        }
        try click(rewind)
        try sheet("Rewind Playlist")
        try capture("34-rewind-summary", in: library, expectsSheet: true)
        try dismissSheet("Cancel") // Preview only; do not change the Library.

        try navigate("Commute")
        try capture("10-commute")
        let commuteHeader = playlistHeaderFrames
        let entryColumn = episodeList.buttons["Entry"].firstMatch.frame
        // Every toolbar control needs its own accessible name (round 9: a pull-down was announced
        // by its symbol name).
        for control in library.toolbars.descendants(matching: .any).matching(NSPredicate(format: "elementType IN %@", [XCUIElement.ElementType.button.rawValue, XCUIElement.ElementType.menuButton.rawValue, XCUIElement.ElementType.popUpButton.rawValue])).allElementsBoundByIndex {
            XCTAssertFalse(control.label.isEmpty, "Toolbar control \(control.identifier) \(control.title) has no accessible name")
        }
        try click(library.descendants(matching: .any).matching(identifier: "playlist.settings").firstMatch)
        try sheet("Playlist Settings")
        try capture("11-playlist-settings", expectsSheet: true)
        try assertSheetCheckboxSpace()
        let renameField = library.sheets.textFields["Playlist Name"]
        try click(renameField)
        app.typeKey("a", modifierFlags: .command)
        app.typeKey(.delete, modifierFlags: [])
        XCTAssertFalse(library.sheets.buttons["Save"].isEnabled, "An empty Playlist name cannot be saved")
        app.typeText("Default")
        XCTAssertFalse(library.sheets.buttons["Save"].isEnabled, "Playlist names must be unique")
        app.typeKey("a", modifierFlags: .command)
        app.typeText("Commute edited")
        XCTAssertTrue(library.sheets.buttons["Save"].isEnabled)
        XCTAssertFalse(library.sheets.buttons["Save Name"].exists)
        XCTAssertFalse(library.sheets.buttons["Cancel Rename"].exists)
        try capture("12-playlist-rename", expectsSheet: true)
        try dismissSheet("Cancel")
        try ready(library.descendants(matching: .any).matching(identifier: "sidebar.Commute").firstMatch)
        XCTAssertFalse(library.descendants(matching: .any).matching(identifier: "sidebar.Commute edited").firstMatch.exists)
        try click(library.descendants(matching: .any).matching(identifier: "playlist.settings").firstMatch)
        try sheet("Playlist Settings")
        XCTAssertEqual(library.sheets.textFields["Playlist Name"].value as? String, "Commute")
        try click(library.sheets.textFields["Playlist Name"])
        app.typeKey("a", modifierFlags: .command)
        app.typeText("Commute edited")
        try dismissSheet("Save")
        try ready(library.descendants(matching: .any).matching(identifier: "sidebar.Commute edited").firstMatch)
        app.typeKey("z", modifierFlags: .command)
        try ready(library.descendants(matching: .any).matching(identifier: "sidebar.Commute").firstMatch)
        try ready(library.buttons["Redo Settings for Commute"])
        assertPlaylistHeader(commuteHeader)
        XCTAssertEqual(episodeList.buttons["Entry"].firstMatch.frame.minY, entryColumn.minY, accuracy: 1)
        try openNewPlaylist()
        XCTAssertFalse(library.sheets.staticTexts["Enter a Playlist name."].exists)
        try capture("13-new-playlist", expectsSheet: true)
        let newPlaylistName = library.sheets.textFields["Playlist Name"]
        try click(newPlaylistName)
        let originalPlaylistName = newPlaylistName.value as? String
        app.typeText("Tour draft")
        XCTAssertEqual(newPlaylistName.value as? String, "Tour draft")
        app.typeKey("z", modifierFlags: .command)
        XCTAssertEqual(newPlaylistName.value as? String, originalPlaylistName, "Command-Z in a sheet text field must undo typing")
        app.typeKey("z", modifierFlags: [.command, .shift])
        XCTAssertEqual(newPlaylistName.value as? String, "Tour draft", "Shift-Command-Z must redo the field edit")
        try dismissSheet("Cancel")
        assertPlaylistHeader(commuteHeader)
        XCTAssertEqual(episodeList.buttons["Entry"].firstMatch.frame.minY, entryColumn.minY, accuracy: 1)

        try navigate("Trash")
        try ready(text("Trash is empty"))
        try capture("14-trash")
        try navigate("Search")
        try ready(library.buttons["Create View…"])
        try ready(libraryStatus)
        XCTAssertFalse(libraryStatus.buttons["Redo Settings for Commute"].exists)
        try menuCommand("Edit", "Redo Settings for Commute", until: sidebarItem("Commute edited"))
        XCTAssertFalse(libraryStatus.buttons["Undo Settings for Commute"].exists)
        // This is a Library Undo. Put the native list in focus before invoking
        // the command so a field editor cannot consume it as a text Undo.
        try firstEpisodePoint().click()
        XCTAssertFalse(searchField.value(forKey: "hasKeyboardFocus") as? Bool == true)
        try menuCommand("Edit", "Undo Settings for Commute", until: sidebarItem("Commute"))
        // The list click selected an Episode. Clear that selection before
        // capturing Search with no selection and no Inspector.
        try focusListSearch()
        app.typeText("no matching tour episode")
        try ready(text("No Matching Episodes"))
        assertLibraryPanes(sidebar: true, inspector: false, after: "clearing the Search selection")
        app.typeKey(.escape, modifierFlags: [])
        try ready(searchField)
        XCTAssertEqual(searchField.label, "Search Library")
        try focusListSearch()
        app.typeText("rice")
        try ready(text(firstEpisodeTitle, in: episodeList))
        assertSearchValue(searchField, "rice", "Clicking the toolbar field must route typing to Library Search")
        XCTAssertEqual(searchField.label, "Search Library", "Typing must preserve the Search field's name")
        assertLibraryPanes(sidebar: true, inspector: false, after: "filtering Search without selecting a result")
        try capture("15-search-rice")
        app.typeKey(.space, modifierFlags: [])
        assertSearchValue(searchField, "rice ", "Space must insert a character in toolbar Search")
        let inlineName = library.textFields["search.view-name"]
        try menuCommand("Saved Views", "Create View from Search…", until: inlineName, requiringFocus: true)
        app.typeKey("a", modifierFlags: .command)
        app.typeText("Tour")
        app.typeKey(.space, modifierFlags: [])
        app.typeText("View")
        assertSearchValue(inlineName, "Tour View", "Space must insert a character in the inline View name")
        try click(library.buttons["Cancel"])
        XCTAssertFalse(library.buttons["Pause"].exists, "Editing Search and the View name must keep playback paused")
        try focusListSearch()
        app.typeKey("a", modifierFlags: .command)
        app.typeKey(.delete, modifierFlags: [])

        try checkPlaylistSettingsTrash()
        try navigate("New this week")
        let viewHeader = episodeList.buttons["Episode"].firstMatch.frame
        try click(button("Edit View"))
        try sheet("Edit View")
        XCTAssertEqual(try firstEpisodeOffset(title: firstEpisodeTitle), initialFirstRowOffset, accuracy: 1,
                       "Returning from Search and Playlist Settings must preserve the first row's alignment")
        assertPopUpNames(["Published", "Podcasts", "Played", "Starred", "In a Playlist", "Sort"])
        try capture("16-edit-view", expectsSheet: true)
        let editSheet = library.sheets.firstMatch
        let days = editSheet.textFields["Last Days"]
        try click(days)
        app.typeKey("a", modifierFlags: .command)
        app.typeText("007")
        assertSearchValue(days, "007", "Edit View must display the number as typed")
        let mentions = editSheet.textFields["Mentions (optional)"]
        try click(mentions)
        app.typeText("unmatched tour draft text")
        try ready(text("0 matching Episodes", in: editSheet))
        try dismissSheet("Cancel")
        try ready(text(firstEpisodeTitle, in: episodeList))
        try click(button("Edit View"))
        try sheet("Edit View")
        XCTAssertEqual(days.value as? String, "7", "Cancel must discard the numeric draft")
        XCTAssertEqual(mentions.value as? String ?? "", "", "Cancel must discard the condition draft")
        let viewName = library.sheets.textFields["View Name"]
        try click(viewName)
        app.typeKey("a", modifierFlags: .command)
        app.typeKey(.delete, modifierFlags: [])
        XCTAssertFalse(library.sheets.buttons["Save"].isEnabled)
        app.typeText("Starred")
        XCTAssertFalse(library.sheets.buttons["Save"].isEnabled, "View names must be unique")
        app.typeKey("a", modifierFlags: .command)
        app.typeText("New this week edited")
        XCTAssertFalse(library.sheets.buttons["Rename…"].exists)
        XCTAssertFalse(library.descendants(matching: .any).matching(identifier: "sidebar.New this week edited").firstMatch.exists,
                       "A name stays a draft until the sheet Save")
        try dismissSheet("Save")
        try ready(library.descendants(matching: .any).matching(identifier: "sidebar.New this week edited").firstMatch)
        XCTAssertEqual(episodeList.buttons["Episode"].firstMatch.frame.minY, viewHeader.minY, accuracy: 1,
                       "Save feedback must not move a View’s list")
        app.typeKey("z", modifierFlags: .command)
        try ready(library.descendants(matching: .any).matching(identifier: "sidebar.New this week").firstMatch)
        XCTAssertEqual(episodeList.buttons["Episode"].firstMatch.frame.minY, viewHeader.minY, accuracy: 1,
                       "Undo feedback must not move a View’s list")
        app.typeKey("n", modifierFlags: .command)
        try sheet("New View")
        XCTAssertFalse(library.sheets.staticTexts["Enter a View name."].exists)
        XCTAssertFalse(library.sheets.buttons["Create View"].isEnabled)
        XCTAssertFalse(library.sheets.buttons["Done"].exists)
        for label in ["Mentions (optional)", "Minimum Length (optional)", "Maximum Length (optional)", "Episodes to Show (optional)"] {
            XCTAssertTrue(library.sheets.staticTexts[label].exists)
        }
        try capture("17-new-view", expectsSheet: true)
        try assertSheetAtBothTextSizes()
        try dismissSheet("Cancel")

        try navigate("Subscriptions")
        try click(library.buttons["Open Deep Field, Subscription"])
        try ready(library.staticTexts["Deep Field by Ines Okafor."])
        XCTAssertFalse(button("Show Description").exists, "A short description must not offer an expansion that changes nothing")
        try navigate("Subscriptions")
        try click(library.buttons["Open Market Hours, Subscription"])
        try ready(button("Show Description"))
        try ready(text("Who sets the price of rice?", in: episodeList))
        try assertPodcastWindowBounds()
        XCTAssertEqual(searchField.label, "Search Episodes")
        try focusListSearch()
        app.typeText("rice")
        XCTAssertEqual(searchField.value as? String, "rice")
        XCTAssertEqual(searchField.label, "Search Episodes")
        app.typeKey("a", modifierFlags: .command)
        app.typeKey(.delete, modifierFlags: [])
        let unfilteredCount = library.staticTexts.matching(NSPredicate(
            format: "identifier == %@ AND (value == %@ OR label == %@)", "podcast.episodeCount", "6 Episodes", "6 Episodes")).firstMatch
        try ready(unfilteredCount)
        let episodeHeading = episodeList.buttons["Episode"].firstMatch
        XCTAssertEqual(episodeHeading.frame.minX, unfilteredCount.frame.minX, accuracy: 8, "Podcast table and metadata must share a leading edge")
        let collapsedTable = try XCTUnwrap(podcastTableGeometry(in: try library.snapshot()))
        try capture("18-podcast-market-hours")
        XCTAssertEqual(collapsedTable.columns.count, 4, "The default-width Podcast must show all four columns")
        XCTAssertFalse(collapsedTable.hasScroller, "The collapsed Podcast table must have no horizontal overflow. \(collapsedTable)")
        let podcastPlayerTop = library.buttons["Open Now Playing"].frame.minY
        let headingBottom = episodeHeading.frame.maxY
        let visibleEpisodes = collapsedTable.rows.filter { frame in
            frame.height > 4 && frame.minY >= headingBottom && frame.maxY <= podcastPlayerTop
        }
        XCTAssertEqual(visibleEpisodes.count, 6, "All six collapsed Podcast Episodes must fit above the player")
        let collapsedDescription = library.staticTexts.matching(identifier: "podcast.description").firstMatch.frame
        try click(button("Show Description"))
        try ready(button("Hide Description"))
        let description = library.staticTexts.matching(identifier: "podcast.description").firstMatch
        XCTAssertGreaterThan(description.frame.height, collapsedDescription.height)
        XCTAssertLessThanOrEqual(description.frame.width, 521, "Podcast prose must have a readable line length")
        XCTAssertTrue(((description.value as? String) ?? description.label).hasSuffix("Thanks for listening to Market Hours."), "Expansion must retain the complete description")
        try assertPodcastWindowBounds()
        try assertExpandedPodcastControls()
        try assertPodcastColumnsMatch(collapsedTable)
        try capture("19-description-expanded")
        try click(button("Hide Description"))
        try ready(button("Show Description"))
        try assertPodcastColumnsMatch(collapsedTable, expectsNoScroller: true)
        let subscriptionFrame = library.buttons["Subscribed"].frame
        let shareFrame = library.buttons["Share Podcast"].frame
        try click(library.buttons["Subscribed"])
        // Keep the pointer on the control while capturing, then disarm with a click elsewhere
        // (pointer-exit disarming uses onHover, which XCUITest's synthesized hover doesn't reach).
        try ready(library.buttons["Unsubscribe"], timeout: 3)
        XCTAssertEqual(library.buttons["Unsubscribe"].frame, subscriptionFrame)
        XCTAssertEqual(library.buttons["Share Podcast"].frame, shareFrame)
        try capture("20-unsubscribe-armed")
        library.staticTexts.matching(identifier: "podcast.episodeCount").firstMatch.click()
        try ready(library.buttons["Subscribed"])
        XCTAssertFalse(library.buttons["Unsubscribe"].exists)
        XCTAssertEqual(library.buttons["Subscribed"].frame, subscriptionFrame)
        XCTAssertEqual(library.buttons["Share Podcast"].frame, shareFrame)
        try assertPodcastWindowBounds()
        try capture("21-unsubscribe-disarmed")
        try click(button("Subscription settings"))
        try sheet("Market Hours settings")
        XCTAssertFalse(library.sheets.buttons["Mark All Played"].exists)
        assertPopUpNames(["Downloads on This Mac", "Played Threshold", "Speed", "Skip Intro", "Skip Outro", "Volume Boost"])
        try capture("22-subscription-settings", expectsSheet: true)
        try assertSheetAtBothTextSizes()
        library.typeKey(.escape, modifierFlags: [])
        XCTAssertTrue(library.sheets.firstMatch.waitForNonExistence(timeout: 10))
        try click(button("Subscription Settings"))
        try sheet("Market Hours settings")
        library.typeKey(.return, modifierFlags: [])
        XCTAssertTrue(library.sheets.firstMatch.waitForNonExistence(timeout: 10))

        try openNewThisWeek()
        try selectFirstEpisode()
        try ready(episodeInspector)
        let add = episodeList.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Add ' AND label ENDSWITH ' to a Playlist'")).firstMatch
        try click(add)
        try sheet("to a Playlist")
        let addSheet = library.sheets.firstMatch
        try ready(addSheet.buttons["Add"])
        XCTAssertTrue(addSheet.buttons["Play Next"].exists)
        XCTAssertTrue(addSheet.buttons["Play Now"].exists)
        XCTAssertFalse(addSheet.buttons["Play Last"].exists, "The plain Add action appends without starting playback")
        try capture("23-add-to-playlist", expectsSheet: true)
        try dismissSheet("Cancel")
        try navigate("Subscriptions")
        app.typeKey("a", modifierFlags: [.command, .shift])
        let addPodcasts = app.windows.matching(NSPredicate(format: "title == %@", "Add Podcasts")).firstMatch
        try ready(addPodcasts)
        assertNoHistoryButtons(in: addPodcasts)
        XCTAssertFalse(addPodcasts.buttons["Close"].exists, "Utility panels close with standard window commands")
        XCTAssertFalse(library.sheets.firstMatch.exists)
        let podcastQuery = addPodcasts.textFields["addPodcasts.query"]
        assertKeyboardFocus(podcastQuery)
        XCTAssertEqual(podcastQuery.label, "Podcast name or feed address")
        try capture("24-add-podcasts", in: addPodcasts)
        podcastQuery.typeText("PodList")
        podcastQuery.typeKey(.space, modifierFlags: [])
        podcastQuery.typeText("tour draft")
        assertSearchValue(podcastQuery, "PodList tour draft", "Space must insert a character in Add Podcasts")
        XCTAssertEqual(podcastQuery.label, "Podcast name or feed address", "Typing must preserve the query field's name")
        let minimize = addPodcasts.buttons["_XCUI:MinimizeWindow"]
        let zoom = addPodcasts.buttons["_XCUI:ZoomWindow"]
        XCTAssertFalse(minimize.exists && minimize.isEnabled, "Add Podcasts is a utility panel")
        XCTAssertFalse(zoom.exists && zoom.isEnabled, "Add Podcasts must not offer a document window's zoom control")
        // Utility panels hide with their application and retain discovery state.
        XCUIApplication(bundleIdentifier: "com.apple.finder").activate()
        XCTAssertTrue(addPodcasts.waitForNonExistence(timeout: 10))
        app.activate()
        try ready(addPodcasts)
        XCTAssertEqual(podcastQuery.value as? String, "PodList tour draft")
        // Discovery stays open while Library is used and reopening brings it forward.
        try navigate("Default")
        XCTAssertTrue(addPodcasts.exists)
        try menuCommand("File", "Add Podcasts…", until: podcastQuery, requiringFocus: true)
        XCTAssertEqual(app.windows.matching(NSPredicate(format: "title == %@", "Add Podcasts")).count, 1)
        addPodcasts.typeKey("w", modifierFlags: .command)
        XCTAssertTrue(addPodcasts.waitForNonExistence(timeout: 10))
        app.typeKey("a", modifierFlags: [.command, .shift])
        try ready(addPodcasts)
        XCTAssertEqual(podcastQuery.value as? String, "PodList tour draft")
        assertKeyboardFocus(podcastQuery)
        podcastQuery.typeKey("a", modifierFlags: .command)
        podcastQuery.typeKey(.delete, modifierFlags: [])
        podcastQuery.typeText("Market Hours")
        podcastQuery.typeKey(.return, modifierFlags: [])
        let resultList = addPodcasts.descendants(matching: .any).matching(identifier: "addPodcasts.results").firstMatch
        let openPodcast = "Open Podcast page for Market Hours"
        let result = resultList.descendants(matching: .any).matching(NSPredicate(
            format: "elementType == %d OR elementType == %d",
            XCUIElement.ElementType.tableRow.rawValue, XCUIElement.ElementType.outlineRow.rawValue))
            .containing(.button, identifier: openPodcast).firstMatch
        try ready(result)
        // Click the row gap beyond its title button so the gesture exercises row activation.
        let selectResult = result.coordinate(withNormalizedOffset: CGVector(dx: 0.72, dy: 0.5))
        XCTAssertLessThan(result.buttons[openPodcast].frame.maxX, result.frame.minX + result.frame.width * 0.72)
        let back = library.buttons["Back to Library"]
        selectResult.click()
        XCTAssertTrue(result.wait(for: \.isSelected, toEqual: true, timeout: 5), "Single-click must select the result")
        XCTAssertFalse(back.exists, "Single-click on the row must leave the Podcast page closed")
        try menuCommand("Podcast", "Open Podcast Page", until: back, retryFocus: podcastQuery)
        try ready(text(firstEpisodeTitle, in: episodeList))
        try click(back)
        XCTAssertTrue(back.waitForNonExistence(timeout: 5))
        try click(podcastQuery)
        selectResult.click()
        addPodcasts.typeKey(.return, modifierFlags: [])
        try ready(back)
        try ready(text(firstEpisodeTitle, in: episodeList))
        try click(back)
        XCTAssertTrue(back.waitForNonExistence(timeout: 5), "Return to Library before testing double-click")
        // Opening the Podcast page made Library key. Give Add Podcasts focus again.
        try click(podcastQuery)
        selectResult.doubleClick()
        if !back.waitForExistence(timeout: 15) {
            // Record what was on screen before XCTest describes the failure;
            // run 16 lost this when describing the missing button threw.
            let prefix = "\(appearance)--double-click-failure"
            let screenshot = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
            screenshot.name = "\(prefix)-screen.png"
            screenshot.lifetime = .keepAlways
            self.add(screenshot)
            attach(app.windows.debugDescription, name: "\(prefix)-windows.txt")
            XCTFail("Double-clicking a result must open its Podcast page")
        }
        try ready(text(firstEpisodeTitle, in: episodeList))
        // Focus the panel again so Escape closes it after opening the Podcast page.
        try click(podcastQuery)
        podcastQuery.typeKey("a", modifierFlags: .command)
        podcastQuery.typeKey(.delete, modifierFlags: [])
        addPodcasts.typeKey(.escape, modifierFlags: [])
        XCTAssertTrue(addPodcasts.waitForNonExistence(timeout: 10))
        try navigate("Subscriptions")
        // The bulk editor needs a selection: select every Subscription first.
        try click(library.descendants(matching: .any).matching(identifier: "subscriptions.list").firstMatch)
        app.typeKey("a", modifierFlags: .command)
        try click(library.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Edit Download Rules for'")).firstMatch)
        try ready(library.sheets.firstMatch)
        assertPopUpNames(["Downloads on This Mac"])
        try capture("25-download-rules", expectsSheet: true)
        try dismissSheet("Cancel")

        // Playing in Now Playing records listening time and replaces the empty state.
        try checkEmptyListeningStats()
        try navigate("Default")
        try firstEpisodePoint().click()
        XCTAssertTrue(episodeRows.matching(NSPredicate(format: "selected == true")).firstMatch.exists,
                      "A collapsed player must let an Episode row receive mouse input")
        try navigate("Subscriptions")
        try ready(library.buttons["Open Market Hours, Subscription"])
        try navigate("Default")
        try openNowPlaying()
        XCTAssertFalse(library.outlines["Sidebar"].exists, "Covered browsing content must leave the accessibility tree")
        XCTAssertFalse(library.sheets.firstMatch.exists)
        XCTAssertFalse(app.windows["Now Playing"].exists, "Now Playing belongs to Library")
        for name in ["Open Now Playing", "Back 15 Seconds", "Play", "Forward 30 Seconds", "Playback Speed", "Sleep Timer", "Up Next"] {
            let control = playerBar.buttons[name]
            try ready(control)
            XCTAssertTrue(control.isHittable && library.frame.contains(control.frame),
                          "Playback controls must remain hittable above the sections")
        }

        let speed = playerBar.buttons["Playback Speed"]
        try assertPlayerStepTargets()
        try click(speed)
        assertValue("1.25×", of: speed)
        try click(playerBar.buttons["Decrease speed by 0.25×"])
        assertValue("1×", of: speed)
        let sleep = playerBar.buttons["Sleep Timer"]
        XCTAssertEqual(speed.frame.width, sleep.frame.width, accuracy: 1)
        XCTAssertEqual(speed.frame.height, sleep.frame.height, accuracy: 1)
        try click(sleep)
        XCTAssertTrue(playerBar.buttons["Remove 5 minutes"].wait(for: \.isEnabled, toEqual: true, timeout: 5))
        try click(playerBar.buttons["Add 5 minutes"])
        try click(playerBar.buttons["Remove 5 minutes"])
        for _ in 0..<3 { try click(playerBar.buttons["Remove 5 minutes"]) }
        assertValue("Off", of: sleep)
        XCTAssertFalse(playerBar.buttons["Remove 5 minutes"].isEnabled)

        try selectNowPlayingTab("Details")
        let addFromDetails = button("Add to a Playlist", in: nowPlayingSheet)
        try ready(addFromDetails)
        try ready(text("Show Notes", in: nowPlayingSheet))
        try capture("26-now-playing-details")
        let detailsTitle = nowPlayingSheet.staticTexts["nowPlaying.episodeTitle"]
        try ready(detailsTitle)
        let currentTitle = try XCTUnwrap(detailsTitle.value as? String, "Details must expose the episode title as its AX value")
        XCTAssertFalse(currentTitle.isEmpty)
        let barTitle = playerBar.buttons["player.title"]
        try ready(barTitle)
        try ready(text(currentTitle, in: playerBar))
        try click(addFromDetails)
        try sheet("to a Playlist")
        let addPicker = library.sheets.firstMatch.popUpButtons.firstMatch
        try click(addPicker)
        let workshop = addPicker.menuItems["Workshop"].firstMatch
        try click(workshop.exists ? workshop : app.menuItems["Workshop"].firstMatch)
        try dismissSheet("Add") // Add places the Episode last, without starting playback.
        try ready(addFromDetails)
        XCTAssertEqual(detailsTitle.value as? String, currentTitle, "Finishing Add must keep the same Episode and Details")
        try ready(barTitle)
        try ready(text(currentTitle, in: playerBar))

        let position = playerBar.sliders["Position"]
        try click(playerBar.buttons["Play"])
        try ready(playerBar.buttons["Pause"])
        playerBar.coordinate(withNormalizedOffset: .zero).withOffset(CGVector(dx: 10, dy: 8)).click()
        try waitForNowPlayingToClose()
        try ready(playerBar.buttons["Pause"])
        let afterClose = try XCTUnwrap(syncSeconds(position))
        let advanced = NSPredicate { _, _ in (self.syncSeconds(position) ?? 0) > afterClose }
        XCTAssertEqual(XCTWaiter.wait(for: [XCTNSPredicateExpectation(predicate: advanced, object: nil)], timeout: 10), .completed,
                       "Dismissing by the bar background must leave playback advancing")
        try click(playerBar.buttons["Pause"])
        try menuCommand("Edit", "Undo Play Last", waitForEnabled: true)
        try openNowPlaying()
        library.typeKey(.escape, modifierFlags: [])
        try waitForNowPlayingToClose()

        let settings = try openSettings()
        assertSettingsControlsNamed(in: settings)
        for label in ["Skip intro", "Skip outro"] { try ready(settings.textFields[label].firstMatch) }
        for label in ["Play puts an Episode", "Playing from a Playlist"] { try ready(settings.popUpButtons[label].firstMatch) }
        try capture("27-settings-playback", in: settings)
        // Settings sizes to its content; scroll only if the pane still scrolls.
        XCTAssertLessThanOrEqual(settings.frame.height, 680 + 120, "A long Settings pane must stop at a height that opens fully on screen, and scroll")
        try showSettings("Playlists and Podcasts", in: settings)
        try capture("28-settings-playlists", in: settings)
        try showSettings("Appearance", in: settings)
        try capture("28a-settings-appearance", in: settings)
        try showSettings("Help", in: settings)
        try capture("28b-settings-help", in: settings)
        try showSettings("Server", in: settings)
        try capture("29-settings-server", in: settings)
        try ready(button("Disconnect", in: settings))
        try ready(text("Server Address", in: settings))
        let mcp = try openAutomationSettings(in: settings)
        let automationScope = settings.staticTexts["This setting applies only to this Mac."].firstMatch
        try ready(automationScope)
        let cli = settings.descendants(matching: .any).matching(NSPredicate(
            format: "label == %@ OR title == %@", "Enable Command-Line Tool", "Enable Command-Line Tool")).firstMatch
        try ready(cli)
        XCTAssertEqual(String(describing: cli.value ?? ""), "0")
        let cliScope = settings.staticTexts.matching(NSPredicate(
            format: "label BEGINSWITH %@ OR value BEGINSWITH %@", "The podlist command", "The podlist command")).firstMatch
        try ready(cliScope)
        let compactAutomation = NSPredicate { _, _ in
            settings.frame.contains(cliScope.frame) && settings.frame.maxY - cliScope.frame.maxY < 100
        }
        XCTAssertEqual(XCTWaiter.wait(for: [XCTNSPredicateExpectation(predicate: compactAutomation, object: nil)], timeout: 10), .completed,
                       "MCP-off Automation must size to its content without a large empty band below it")
        assertSettingsControlsNamed(in: settings)
        try capture("30-settings-automation", in: settings)
        let automationOffHeight = settings.frame.height
        try click(mcp)
        let copyConfiguration = settings.buttons["Copy Configuration"]
        try ready(copyConfiguration)
        XCTAssertEqual(String(describing: cli.value ?? ""), "0", "MCP must not enable the command-line tool")
        assertSettingsControlsNamed(in: settings)
        let expandedAutomation = NSPredicate { _, _ in settings.frame.height > automationOffHeight + 80 }
        XCTAssertEqual(XCTWaiter.wait(for: [XCTNSPredicateExpectation(predicate: expandedAutomation, object: nil)], timeout: 10), .completed,
                       "Automation must grow to show enabled MCP configuration")
        let automationForm = settings.scrollViews.firstMatch
        if automationForm.exists { automationForm.scroll(byDeltaX: 0, deltaY: 1800) }
        try click(mcp)
        XCTAssertEqual(XCTWaiter.wait(for: [XCTNSPredicateExpectation(predicate: compactAutomation, object: nil)], timeout: 10), .completed,
                       "Automation must shrink again when MCP configuration disappears")
        try click(cli)
        let linkCommand = settings.buttons["Link podlist Command"]
        try ready(linkCommand)
        XCTAssertEqual(String(describing: mcp.value ?? ""), "0", "The command-line tool must not enable MCP")
        XCTAssertFalse(copyConfiguration.exists)
        assertSettingsControlsNamed(in: settings)
        try click(cli)
        XCTAssertTrue(linkCommand.waitForNonExistence(timeout: 5))
        settings.typeKey("w", modifierFlags: .command)
        XCTAssertTrue(settings.waitForNonExistence(timeout: 10))
        try ready(library)

        app.typeKey(",", modifierFlags: .command)
        try ready(settings)
        try click(settingsTab("Help", in: settings))
        try click(button("Getting Started", in: settings))
        let introduction = app.windows["Getting Started"].firstMatch
        try ready(introduction.buttons["Hide Getting Started"])
        XCTAssertFalse(settings.sheets.firstMatch.exists)
        try capture("32-getting-started", in: introduction)
        introduction.typeKey(.escape, modifierFlags: [])
        XCTAssertTrue(introduction.waitForNonExistence(timeout: 10))
        try menuCommand("Help", "Getting Started", until: introduction)
        try ready(introduction.buttons["Hide Getting Started"])
        introduction.typeKey(.return, modifierFlags: [])
        XCTAssertTrue(introduction.waitForNonExistence(timeout: 10))
        settings.typeKey("w", modifierFlags: .command)

        try openNewThisWeek()
        try selectFirstEpisode()
        let rowCount = episodeRows.count
        XCTAssertGreaterThan(rowCount, 1)
        episodeList.typeKey("a", modifierFlags: .command)
        let selectedRows = episodeRows.matching(NSPredicate(format: "selected == true"))
        let allSelected = NSPredicate { _, _ in selectedRows.count == rowCount }
        _ = XCTWaiter.wait(for: [XCTNSPredicateExpectation(predicate: allSelected, object: nil)], timeout: 5)
        let selectedCount = selectedRows.count
        XCTAssertEqual(selectedCount, rowCount, "Command-A selected \(selectedCount) of \(rowCount) Episode rows")
        let summary = library.descendants(matching: .any).matching(identifier: "library.episodeSelectionInspector").firstMatch
        XCTAssertTrue(summary.waitForExistence(timeout: 15), "Missing Inspector summary with \(selectedCount) Episode rows selected")
        try ready(button("Add to a Playlist"))
        try capture("33-multi-selection")
        if style == "Light" { try captureMenus() }
        try menuCommand("Controls", "Play", waitForEnabled: true)
        try ready(library.buttons["Pause"])
        try menuCommand("Controls", "Pause", waitForEnabled: true)
        try ready(library.buttons["Play"])
        XCTAssertTrue(library.buttons["Open Now Playing"].exists)
        XCTAssertTrue(library.buttons["Play"].exists)
        XCTAssertFalse(library.buttons["Pause"].exists, "Leave an Episode paused as after relaunch")

        // These drops and the edit below replace the redo stack. Run them after the
        // earlier Settings-for-Commute Redo and the menu inventory.
        try checkEpisodeTableInteractions()
        try navigate("Commute")
        try checkDelayedEntryUndo()
        try recordResponseTimings(from: timings)
        try captureChapterPlayer()

        // Resize only after the default-size captures and timings.
        // CRITIQUE step 1: the narrowest supported size, and content scrolled beneath the bars.
        try navigate("Starred")
        try openNewThisWeek()
        try selectFirstEpisode()
        try ready(episodeInspector)
        try ready(sidebar)
        try assertEpisodeTableLayout() // Exercise the Published-text overlap check before metadata gives way.
        try shrinkToMinimumSize(library)
        assertLibraryPanes(sidebar: true, inspector: false, after: "narrowing with an automatically shown Inspector")
        try firstEpisodePoint().click()
        assertLibraryPanes(sidebar: false, inspector: true, after: "selecting an Episode in a narrow window")
        let playbackState = episodeRows.containing(.staticText, identifier: firstEpisodeTitle).firstMatch
            .descendants(matching: .any).matching(identifier: "Playback State").firstMatch
        try ready(playbackState)
        XCTAssertEqual(playbackState.value as? String, "In progress")
        try capture("35-minimum-window")
        try assertEpisodeTableLayout()
        // All six tightly spaced rows can now fit at minimum height. Use the
        // complete Library table to exercise scrolling in the same narrow window.
        try searchLibraryWithShortcut()
        try selectFirstEpisode()
        assertLibraryPanes(sidebar: false, inspector: true, after: "opening full Library results for the scroll check")
        try scrollEpisodesBeneathBars()
        try capture("36-scrolled-under-bars")
        try checkNarrowPaneSwaps()
        // Revealing the sidebar can grow the window; return to the minimum width first.
        narrowLibraryForPaneSwap(sidebar: false)
        try assertClearSearchTarget(windowWidth: 760)
        try captureHalfDisplay()
        if style == "Light" {
            try checkNowPlayingAcrossLibraryWindows()
            try checkNowPlayingFollowUps()
            try checkFeedRefreshProgress()
            try checkDisconnectedSettingsAddress(reconnectTo: origin)
        }
    }

    private func checkEmptyListeningStats() throws {
        let stats = app.windows.matching(NSPredicate(format: "title == %@", "Listening Stats")).firstMatch
        try menuCommand("Window", "Listening Stats", until: stats)
        XCTAssertFalse(stats.scrollViews.staticTexts["Listening Stats"].exists, "The title bar already names the window")
        XCTAssertFalse(text("0:00 listened", in: stats).exists, "Sub-minute listening must display seconds")
        let statsHeading = text("No Listening Time Yet", in: stats)
        try ready(statsHeading)
        try ready(stats.buttons["Open Active Playlist"])
        try capture("31-listening-stats", in: stats)

        let activeEntry = text("The long life of a shipping container", in: episodeList)
        try navigate("Trash")
        try ready(text("Trash is empty"))
        try click(statsHeading)
        try menuCommand("Controls", "Open Active Playlist", until: activeEntry, retryFocus: statsHeading)
        try click(library.buttons["_XCUI:CloseWindow"])
        XCTAssertTrue(library.waitForNonExistence(timeout: 10))
        try click(statsHeading)
        try menuCommand("Controls", "Open Active Playlist", until: activeEntry, retryFocus: statsHeading)
        // The reopened Library covers Stats; bring Stats forward so its close button takes the click.
        try menuCommand("Window", "Listening Stats", until: stats)
        try click(stats.buttons["_XCUI:CloseWindow"])
        XCTAssertTrue(stats.waitForNonExistence(timeout: 10))
    }

    private func assertValue(_ expected: String, of element: XCUIElement, file: StaticString = #filePath, line: UInt = #line) {
        let matches = NSPredicate { _, _ in element.value as? String == expected }
        let result = XCTWaiter.wait(for: [XCTNSPredicateExpectation(predicate: matches, object: nil)], timeout: 5)
        XCTAssertEqual(result, .completed, "Expected \(element) to show \(expected)", file: file, line: line)
    }

    private func openNowPlaying() throws {
        try click(library.buttons["Open Now Playing"])
        try waitForNowPlayingToExpand()
    }

    private struct NowPlayingFrames {
        let library: CGRect
        let toolbar: CGRect
        let bar: CGRect
        let sections: CGRect
        let barAX: CGRect
        let sectionsAX: CGRect
        let playerCount: Int
        let barLayoutCount: Int
        let sectionsLayoutCount: Int

        static func layoutFrame(of node: XCUIElementSnapshot?, in window: CGRect) -> CGRect {
            guard let value = node?.value as? String else { return .null }
            let numbers = value.split(separator: ",").compactMap { Double($0) }
            guard numbers.count == 4, numbers.allSatisfy(\.isFinite), numbers[2] > 0, numbers[3] > 0 else { return .null }
            return CGRect(x: window.minX + numbers[0], y: window.minY + numbers[1],
                          width: numbers[2], height: numbers[3])
        }

        var meetsTheToolbarAndSections: Bool {
            guard playerCount == 1, barLayoutCount == 1, sectionsLayoutCount == 1,
                [library, toolbar, bar, sections].allSatisfy({ !$0.isEmpty && !$0.isInfinite
                && $0.minX.isFinite && $0.minY.isFinite && $0.maxX.isFinite && $0.maxY.isFinite }) else { return false }
            let toolbarGap = bar.minY - toolbar.maxY
            let seam = sections.minY - bar.maxY
            let window = library.insetBy(dx: -2, dy: -2)
            // The surface has an eight-point top inset. Allow two points for pixel rounding.
            return (0...10).contains(toolbarGap) && abs(seam) <= 2
                && abs(bar.minX - sections.minX) <= 2 && abs(bar.maxX - sections.maxX) <= 2
                && window.contains(bar) && window.contains(sections)
        }
    }

    private func waitForNowPlayingToExpand() throws {
        try ready(nowPlayingClose)
        try ready(nowPlayingSheet)
        let window = library
        var lastFrames: NowPlayingFrames?
        let reachedToolbar = NSPredicate { [self] _, _ in
            guard let snapshot = try? window.snapshot() else { return false }
            let nodes = descendants(snapshot)
            let bars = nodes.filter { $0.identifier == "library.player" }
            // Semantic group frames can differ from layout. Take both layout
            // leaves from the same snapshot so they describe one animation frame.
            let barLayout = nodes.filter { $0.identifier == "nowPlaying.layout.bar" }
            let sectionsLayout = nodes.filter { $0.identifier == "nowPlaying.layout.sections" }
            let sectionsAX = nodes.first { $0.identifier == "nowPlaying.sheet" }
            let frames = NowPlayingFrames(
                library: snapshot.frame, toolbar: nodes.first { $0.elementType == .toolbar }?.frame ?? .null,
                bar: NowPlayingFrames.layoutFrame(of: barLayout.first, in: snapshot.frame),
                sections: NowPlayingFrames.layoutFrame(of: sectionsLayout.first, in: snapshot.frame),
                barAX: bars.first?.frame ?? .null, sectionsAX: sectionsAX?.frame ?? .null,
                playerCount: bars.count, barLayoutCount: barLayout.count, sectionsLayoutCount: sectionsLayout.count)
            lastFrames = frames
            return frames.meetsTheToolbarAndSections
        }
        let result = XCTWaiter.wait(for: [XCTNSPredicateExpectation(predicate: reachedToolbar, object: nil)], timeout: 10)
        guard result != .completed else { return }

        let screenshot = XCTAttachment(screenshot: window.exists ? window.screenshot() : app.screenshot())
        screenshot.name = appearance + "--now-playing-geometry-failure.png"
        screenshot.lifetime = .keepAlways
        add(screenshot)
        let report = lastFrames.map { frames in
            """
            library=\(frames.library)
            toolbar=\(frames.toolbar)
            playerBar=\(frames.bar)
            nowPlayingSheet=\(frames.sections)
            playerBarAX=\(frames.barAX)
            nowPlayingSheetAX=\(frames.sectionsAX)
            toolbarGap=\(frames.bar.minY - frames.toolbar.maxY)
            sectionGap=\(frames.sections.minY - frames.bar.maxY)
            playerCount=\(frames.playerCount) barLayoutCount=\(frames.barLayoutCount) sectionsLayoutCount=\(frames.sectionsLayoutCount)
            """
        } ?? "The Library accessibility snapshot was unavailable."
        attach(report, name: appearance + "--now-playing-geometry-failure.txt")
        XCTFail("The single player bar and sections must meet just below the toolbar.\n\(report)")
    }

    private func waitForNowPlayingToClose() throws {
        XCTAssertTrue(nowPlayingClose.waitForNonExistence(timeout: 10))
        XCTAssertTrue(nowPlayingSheet.waitForNonExistence(timeout: 10))
        try ready(library.buttons["Open Now Playing"])
    }

    private func selectNowPlayingTab(_ title: String) throws {
        let tab = nowPlayingSheet.descendants(matching: .any).matching(NSPredicate(
            format: "label == %@ OR title == %@", title, title)).firstMatch
        try click(tab)
    }

    private func captureChapterPlayer() throws {
        try navigate("Default")
        let title = "The quiet edge of the solar system"
        try click(library.buttons["Play from Here: \(title)"])
        try ready(text(title, in: playerBar))
        try ready(playerBar.buttons["player.chapter"])
        try menuCommand("Controls", "Pause", until: playerBar.buttons["Play"], waitForEnabled: true)
        try capture("player-bar-chapters")
        try click(playerBar.buttons["player.chapter"])
        try waitForNowPlayingToExpand()
        try ready(nowPlayingSheet.buttons["Go to The question at 11:18"])
        try capture("now-playing-chapters")
        try click(nowPlayingClose)
        try waitForNowPlayingToClose()
    }

    private func checkNowPlayingAcrossLibraryWindows() throws {
        let firstID = library.identifier
        let first = app.windows[firstID]
        let firstBar = first.descendants(matching: .any).matching(identifier: "library.player").firstMatch
        let firstClose = first.buttons["nowPlaying.close"]
        let firstSheet = first.descendants(matching: .any).matching(identifier: "nowPlaying.sheet").firstMatch
        let firstSection = first.descendants(matching: .any).matching(identifier: "nowPlaying.section").firstMatch
        try menuCommand("Controls", "Now Playing", until: firstClose, waitForEnabled: true)
        XCTAssertTrue(waitForFocus(in: firstSection), "Controls must focus the sheet's section selector")

        let second = app.windows.matching(NSPredicate(format: "identifier BEGINSWITH %@ AND identifier != %@",
                                                      "library-AppWindow-", firstID)).firstMatch
        // ⌘N is New View; New Window lives in File.
        try menuCommand("File", "New Window", until: second)
        try ready(second)
        let secondClose = second.buttons["nowPlaying.close"]
        let secondSheet = second.descendants(matching: .any).matching(identifier: "nowPlaying.sheet").firstMatch
        XCTAssertFalse(secondClose.exists)
        XCTAssertFalse(secondSheet.exists)
        let secondBar = second.descendants(matching: .any).matching(identifier: "library.player").firstMatch
        let secondQueue = secondBar.buttons["Up Next"]
        try click(secondQueue)
        try ready(secondSheet)
        XCTAssertTrue(waitForFocus(in: second.buttons["nowPlaying.switchPlaylist"]), "The queue button must focus Up Next")
        second.typeKey(.escape, modifierFlags: [])
        XCTAssertTrue(secondClose.waitForNonExistence(timeout: 10))
        XCTAssertTrue(secondSheet.waitForNonExistence(timeout: 10))
        XCTAssertTrue(waitForFocus(in: secondQueue), "Escape must return focus to the queue button")
        XCTAssertTrue(firstSheet.exists, "The first Library still owns its open sheet")

        second.typeKey("w", modifierFlags: .command)
        XCTAssertTrue(second.waitForNonExistence(timeout: 10))
        try ready(firstClose)
        try ready(firstSheet)
        // Use AppKit’s window menu to put the first window in front before its pointer check.
        // The window's AX title is "Title – Subtitle"; the Window menu lists it as "Title (Subtitle)".
        let titleParts = first.title.components(separatedBy: " – ")
        let windowEntry = titleParts.count == 2 ? "\(titleParts[0]) (\(titleParts[1]))" : first.title
        try menuCommand("Window", windowEntry, until: firstClose)
        try click(firstClose)
        XCTAssertTrue(firstClose.waitForNonExistence(timeout: 10))
        XCTAssertTrue(firstSheet.waitForNonExistence(timeout: 10))
        XCTAssertTrue(waitForFocus(in: firstBar.buttons["Open Now Playing"]), "Controls uses Artwork as its return target")
    }

    private func checkNowPlayingFollowUps() throws {
        try navigate("Default")
        let title = "The quiet edge of the solar system"
        try click(library.buttons["Play from Here: \(title)"])
        try openNowPlaying()
        try selectNowPlayingTab("Chapters")
        try ready(text(title, in: playerBar))
        try ready(playerBar.buttons["Pause"])
        let position = playerBar.sliders["Position"]
        let initialPosition = try XCTUnwrap(syncSeconds(position))
        let advanced = NSPredicate { _, _ in (self.syncSeconds(position) ?? 0) > initialPosition }
        XCTAssertEqual(XCTWaiter.wait(for: [XCTNSPredicateExpectation(predicate: advanced, object: nil)], timeout: 20), .completed)
        try menuCommand("Controls", "Pause", until: playerBar.buttons["Play"], waitForEnabled: true)
        try click(nowPlayingSheet.buttons["Go to The question at 11:18"])
        let jumped = NSPredicate { _, _ in self.syncSeconds(position) == 678 }
        XCTAssertEqual(XCTWaiter.wait(for: [XCTNSPredicateExpectation(predicate: jumped, object: nil)], timeout: 10), .completed,
                       "The chapter row must jump to its named time")
        try click(nowPlayingClose)
        try waitForNowPlayingToClose()

        let seek = library.sheets.textFields["seek.position"].firstMatch
        try menuCommand("Controls", "Go to Time…", until: seek, waitForEnabled: true)
        try click(seek)
        seek.typeText("11:17")
        let go = library.sheets.buttons["Go"].firstMatch
        XCTAssertTrue(go.wait(for: \.isEnabled, toEqual: true, timeout: 5), "Go to Time must accept clock input")
        try click(go)
        XCTAssertTrue(seek.waitForNonExistence(timeout: 10))
        let sought = NSPredicate { _, _ in self.syncSeconds(position) == 677 }
        XCTAssertEqual(XCTWaiter.wait(for: [XCTNSPredicateExpectation(predicate: sought, object: nil)], timeout: 10), .completed,
                       "Go to Time must use the position entered while paused")

        try navigate("Trash")
        let stats = app.windows["Listening Stats"]
        try menuCommand("Window", "Listening Stats", until: stats)
        let populated = text("Time Listened", in: stats)
        try ready(populated)
        XCTAssertFalse(text("0:00 listened", in: stats).exists, "Sub-minute listening must display seconds")
        try menuCommand("Controls", "Open Active Playlist", until: text(title, in: episodeList), retryFocus: populated)
        try menuCommand("Window", "Listening Stats", until: stats)
        stats.typeKey("w", modifierFlags: .command)
        XCTAssertTrue(stats.waitForNonExistence(timeout: 10), "Listening Stats must close")

        try navigate("Trash")
        try ready(text("Trash is empty"))
        try menuCommand("Controls", "Now Playing", until: nowPlayingClose, waitForEnabled: true)
        try click(button("Open Active Playlist", in: nowPlayingSheet))
        try waitForNowPlayingToClose()
        try ready(text(title, in: episodeList))

        // Keep an Entry selected behind the sheet and choose a different one in Up Next.
        try firstEpisodePoint().click()
        let covered = episodeRows.matching(NSPredicate(format: "selected == true")).firstMatch
        let coveredTitle = title
        try ready(text(coveredTitle, in: covered))
        try click(playerBar.buttons["Up Next"])
        try waitForNowPlayingToExpand()
        let queue = nowPlayingSheet.descendants(matching: .any).matching(identifier: "nowPlaying.queue").firstMatch
        // The current row has a Resume control. Choose a different entry.
        let upNext = episodeRows(in: queue).containing(NSPredicate(format: "label BEGINSWITH %@", "Play from Here: ")).firstMatch
        try ready(upNext)
        // Artwork and Podcast metadata are also static text in the row.
        let playPrefix = "Play from Here: "
        let playUpcoming = upNext.buttons.matching(NSPredicate(format: "label BEGINSWITH %@", playPrefix)).firstMatch
        try ready(playUpcoming)
        let upcomingTitle = String(playUpcoming.label.dropFirst(playPrefix.count))
        XCTAssertFalse(upcomingTitle.isEmpty)
        XCTAssertNotEqual(coveredTitle, upcomingTitle)
        // Select the row away from its move and play controls.
        XCTAssertLessThan(upNext.frame.midX, playUpcoming.frame.minX)
        upNext.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5)).click()
        XCTAssertTrue(upNext.wait(for: \.isSelected, toEqual: true, timeout: 5))
        try menuCommand("Episode", "Remove from Playlist", waitForEnabled: true)
        XCTAssertTrue(text(upcomingTitle, in: queue).waitForNonExistence(timeout: 10))
        try click(nowPlayingClose)
        try waitForNowPlayingToClose()
        try ready(text(coveredTitle, in: episodeList))
        try menuCommand("Edit", "Undo Remove from Playlist", until: text(upcomingTitle, in: episodeList), waitForEnabled: true)

        try firstEpisodePoint().click()
        let entryCount = episodeRows.count
        XCTAssertGreaterThan(entryCount, 1, "Exercise Select All with more than one Entry")
        episodeList.typeKey("a", modifierFlags: .command)
        let selectedEntries = episodeRows.matching(NSPredicate(format: "selected == true"))
        let allSelected = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in selectedEntries.count == entryCount }, object: nil)
        XCTAssertEqual(XCTWaiter.wait(for: [allSelected], timeout: 10), .completed, "Library must receive Command-A and select all Entries")
        try menuCommand("Episode", "Remove from Playlist")
        try ready(text("No Entries"))
        XCTAssertTrue(playerBar.waitForNonExistence(timeout: 10))

        try navigate("Trash")
        try ready(text("Trash is empty"))
        try menuCommand("Controls", "Open Active Playlist", until: text("No Entries"), waitForEnabled: true)
    }

    private func checkFeedRefreshProgress() throws {
        let cancel = library.buttons["Cancel Feed Refresh"]
        try menuCommand("Podcast", "Refresh All Feeds", until: cancel, waitForEnabled: true)
        try ready(text("Refreshing 2 of", in: library))
        let menu = app.menuBars.menuBarItems["Podcast"]
        menu.click()
        let count = menu.menuItems.matching(NSPredicate(
            format: "title BEGINSWITH %@ OR label BEGINSWITH %@", "Refreshing 2 of", "Refreshing 2 of")).firstMatch
        try ready(count, timeout: 5)
        XCTAssertFalse(count.isEnabled)
        let cancelItem = menu.menuItems["Cancel Feed Refresh"].firstMatch
        XCTAssertTrue(cancelItem.wait(for: \.isEnabled, toEqual: true, timeout: 5))
        app.typeKey(.escape, modifierFlags: [])
        try menuCommand("Podcast", "Cancel Feed Refresh", waitForEnabled: true)
        try ready(text("Feed refresh cancelled.", in: library))
        XCTAssertTrue(cancel.waitForNonExistence(timeout: 5))
    }

    private func assertMoveMenus(up: Bool, down: Bool) throws {
        for name in ["Episode", "Playlist"] {
            let menu = app.menuBars.menuBarItems[name]
            menu.click()
            for (title, enabled) in [("Move Up", up), ("Move Down", down)] {
                let command = menu.menuItems[title].firstMatch
                try ready(command)
                XCTAssertTrue(command.wait(for: \.isEnabled, toEqual: enabled, timeout: 5),
                              "\(name) menu should show \(title) as \(enabled ? "available" : "dimmed")")
            }
            app.typeKey(.escape, modifierFlags: [])
        }
    }

    private func checkDisconnectedSettingsAddress(reconnectTo origin: String) throws {
        // Run after all steps that need this pass's demo connection.
        let settings = try openSettings()
        try click(settingsTab("Server", in: settings))
        let disconnect = button("Disconnect", in: settings)
        let form = settings.scrollViews.firstMatch
        if form.exists { try reveal(disconnect, in: form) }
        try click(disconnect)
        let address = settings.textFields["settings.serverAddress"].firstMatch
        try click(address)
        address.typeKey("a", modifierFlags: .command)
        address.typeText("https://podlist.example.com")
        XCTAssertEqual(address.value as? String, "https://podlist.example.com")
        XCTAssertEqual(address.label, "Server Address")
        let label = settings.staticTexts.matching(NSPredicate(
            format: "value == %@ OR label == %@", "Server Address", "Server Address")).firstMatch
        try ready(label)
        XCTAssertTrue(settings.frame.intersects(label.frame), "Server Address must stay visible while typing")
        XCTAssertLessThanOrEqual(label.frame.maxX, address.frame.minX)

        address.typeKey("a", modifierFlags: .command)
        address.typeText(origin)
        let connect = settings.buttons["Check and Connect"]
        if form.exists { try reveal(connect, in: form) }
        try click(connect)
        let progress = settings.descendants(matching: .any).matching(identifier: "settings.connectionProgress").firstMatch
        try ready(progress, timeout: 5)
        try ready(disconnect, timeout: 25)
        XCTAssertTrue(progress.waitForNonExistence(timeout: 15), "Checking Connection must finish after reconnect")
    }

    private func assertPlayerStepTargets() throws {
        for (pill, plus, minus) in [
            ("Sleep Timer", "Add 5 minutes", "Remove 5 minutes"),
            ("Playback Speed", "Increase speed by 0.25×", "Decrease speed by 0.25×")
        ] {
            let button = playerBar.buttons[pill]
            try ready(button)
            button.hover()
            for name in [plus, minus] {
                let step = playerBar.buttons[name]
                guard step.waitForExistence(timeout: 5) else {
                    XCTFail("Hovering over \(pill) must reveal \(name)")
                    continue
                }
                XCTAssertGreaterThanOrEqual(step.frame.width, 20)
                XCTAssertGreaterThanOrEqual(step.frame.height, 20)
                XCTAssertTrue(playerBar.frame.contains(step.frame))
            }
        }
    }

    private func checkDelayedEntryUndo() throws {
        let returning = "When a currency disappears"
        let retained = "Inflation, explained with sandwiches"
        let removedRow = episodeRows.containing(.staticText, identifier: returning).firstMatch
        let retainedRow = episodeRows.containing(.staticText, identifier: retained).firstMatch
        try ready(removedRow)
        removedRow.coordinate(withNormalizedOffset: CGVector(dx: 0.12, dy: 0.5)).click()
        XCTAssertTrue(removedRow.isSelected)
        episodeList.typeKey(.delete, modifierFlags: [])
        XCTAssertTrue(removedRow.waitForNonExistence(timeout: 10))
        let undo = library.buttons["Undo Remove from Playlist"]
        try ready(undo)
        try ready(retainedRow)
        retainedRow.coordinate(withNormalizedOffset: CGVector(dx: 0.12, dy: 0.5)).click()
        XCTAssertTrue(retainedRow.isSelected)
        let search = librarySearchField
        try ready(search)
        let searchPoint = search.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))

        try click(undo)
        searchPoint.click()
        app.typeText("Inflation")
        assertSearchValue(search, "Inflation", "Search must remain visible during Undo")
        assertKeyboardFocus(search)
        let play = retainedRow.buttons["Play from Here: Inflation, explained with sandwiches"]
        try ready(play)
        let pendingFrame = play.frame
        let progress = library.staticTexts["library.editProgress"]
        XCTAssertTrue(progress.waitForExistence(timeout: 3))
        XCTAssertTrue(text("Undoing…").exists)
        let input = try XCTUnwrap(entryUndoInput)
        // Undo can now finish and publish its transient completion notice. The
        // sandboxed runner can't share files with the app, so post a notification.
        DistributedNotificationCenter.default().postNotificationName(
            .init(input), object: nil, userInfo: nil, deliverImmediately: true)

        // An unchanged query at completion reveals the Entry immediately, so the
        // recovery action also proves that the edit arrived during the delay.
        let reveal = library.buttons["Show Restored Entries"]
        let completion = NSPredicate { [self] _, _ in
            guard let snapshot = try? library.snapshot(),
                  let status = descendants(snapshot).first(where: { $0.identifier == "library.status" }) else { return false }
            let feedback = descendants(status)
            return feedback.contains { $0.label == "Show Restored Entries" && $0.isEnabled } &&
                feedback.contains { ($0.value as? String ?? $0.label) == "Undone: Remove from Playlist" }
        }
        XCTAssertEqual(XCTWaiter.wait(for: [XCTNSPredicateExpectation(predicate: completion, object: nil)], timeout: 20), .completed,
                       "Entry Undo must announce completion and offer Show Restored Entries while the new query is active")
        XCTAssertEqual(search.value as? String, "Inflation")
        assertKeyboardFocus(search)
        XCTAssertFalse(progress.exists)
        XCTAssertEqual(play.frame.minX, pendingFrame.minX, accuracy: 2, "Undo moved the selected Entry's Play button")
        XCTAssertTrue(retainedRow.isSelected, "The later query and the selected matching Entry must survive Undo")
        XCTAssertFalse(removedRow.exists, "Undo must preserve the filter until the person asks to reveal the Entry")
        try capture("44-delayed-entry-undo")

        try menuCommand("Edit", "Show Restored Entries", until: removedRow)
        XCTAssertTrue(removedRow.isSelected, "Show Restored Entries must reveal and select the restored Entry")
        XCTAssertTrue(reveal.waitForNonExistence(timeout: 5))
        // Clear the restored selection so the tiled Commute capture starts
        // with the same empty selection as the first visit.
        try focusListSearch()
        app.typeText("no matching tour episode")
        XCTAssertTrue(removedRow.waitForNonExistence(timeout: 10))
        assertLibraryPanes(sidebar: true, inspector: false, after: "clearing the restored Entry selection")
        app.typeKey(.escape, modifierFlags: [])
        try ready(removedRow)
        XCTAssertFalse(removedRow.isSelected)
    }

    // MARK: AppKit Episode table

    /// What the hosted NSTableView must do that screenshots can't show: what
    /// VoiceOver reads, Share, the key-view loop, and dragging into a Playlist.
    private func checkEpisodeTableInteractions() throws {
        try openNewThisWeek()
        try checkEpisodeTableAccessibility()
        try checkEpisodeShare()
        try checkEpisodeTableFocusOrder()
        try checkEpisodeDrag(count: 1, into: "Commute")
        try checkEpisodeDrag(count: 2, into: "Commute")
    }

    private func checkEpisodeTableAccessibility() throws {
        try selectFirstEpisode()
        let table = episodeList
        XCTAssertEqual(table.label, "Episodes, resizable columns", "VoiceOver must name the Episode table")
        XCTAssertTrue(table.buttons["Episode"].exists, "VoiceOver must name the Episode column header")
        let snapshot = try table.snapshot()
        let visible = visibleEpisodeArea
        let rows = descendants(snapshot).filter {
            ($0.elementType == .tableRow || $0.elementType == .outlineRow) && $0.frame.height > 4 && visible.contains($0.frame)
        }
        XCTAssertGreaterThan(rows.count, 1, "The Episode table must expose its visible rows")
        var report: [String] = []
        for row in rows {
            let nodes = descendants(row)
            let texts = nodes.filter { $0.elementType == .staticText }.map(spokenText).filter { !$0.isEmpty }
            let title = episodeTitle(row)
            let name = title ?? "untitled row"
            XCTAssertNotNil(title, "Every Episode row must expose its title as text. Read: \(texts)")
            XCTAssertGreaterThanOrEqual(texts.count, 2, "\(name) must read its Podcast or date as well as its title. Read: \(texts)")
            let controls = nodes.filter { $0.elementType == .button || $0.elementType == .image }
            for control in controls {
                XCTAssertFalse(control.label.isEmpty, "\(name) has an unnamed \(roleName(control.elementType))")
            }
            let actions = controls.filter { $0.elementType == .button }.map(\.label)
            if let title, !actions.isEmpty {
                XCTAssertTrue(actions.contains("Add \(title) to a Playlist"), "\(name) row actions: \(actions)")
                XCTAssertTrue(actions.contains("Play Now: \(title)"), "\(name) row actions: \(actions)")
            }
            let marks = nodes.filter { $0.elementType == .image && $0.label == "Playback State" }
            for mark in marks {
                XCTAssertFalse(spokenText(mark) == mark.label, "\(name) Playback State must read its value")
            }
            report.append(([row.isSelected ? "selected" : ""] + texts + controls.map { "\($0.label) \(String(describing: $0.value ?? ""))" })
                .filter { !$0.isEmpty }.joined(separator: " | "))
        }
        attach(report.joined(separator: "\n"), name: appearance + "--episode-table-voiceover.txt")
    }

    private func checkEpisodeShare() throws {
        try selectFirstEpisode()
        try firstEpisodePoint().rightClick()
        // Closed menu bar menus also list their items, with empty frames.
        let items = app.menuItems.matching(NSPredicate(format: "title == %@", "Share Episode…"))
        func onScreen() -> XCUIElement? { items.allElementsBoundByIndex.first { $0.exists && !$0.frame.isEmpty } }
        let opened = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in onScreen() != nil }, object: nil)
        let result = XCTWaiter.wait(for: [opened], timeout: 10)
        if result != .completed {
            let screenshot = XCTAttachment(screenshot: library.screenshot())
            screenshot.name = appearance + "--episode-row-share-failure.png"
            screenshot.lifetime = .keepAlways
            add(screenshot)
            if let snapshot = try? library.snapshot() {
                attach(treeText(snapshot), name: appearance + "--episode-row-share-failure.txt")
            }
        }
        XCTAssertEqual(result, .completed, "The row menu must offer Share Episode…")
        let share = try XCTUnwrap(onScreen())
        XCTAssertTrue(share.isEnabled, "Share Episode… must be available for an Episode with a link")
        share.click()
        let closed = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in onScreen() == nil }, object: nil)
        XCTAssertEqual(XCTWaiter.wait(for: [closed], timeout: 5), .completed, "Choosing Share must close the row menu")
        let picker = app.popovers.firstMatch
        if !picker.waitForExistence(timeout: 10) {
            attach(treeText(try app.snapshot()), name: appearance + "--episode-table-share-missing.txt")
            XCTFail("Share Episode… must open the share picker")
            return
        }
        attach(treeText(try picker.snapshot()), name: appearance + "--episode-table-share.txt")
        app.typeKey(.escape, modifierFlags: [])
        XCTAssertTrue(picker.waitForNonExistence(timeout: 5), "Escape must close the share picker")
    }

    /// Tab and Shift-Tab follow one key-view loop through Search, the table and the Inspector.
    private func checkEpisodeTableFocusOrder() throws {
        let table = episodeList
        let inspector = episodeInspector
        try selectFirstEpisode()
        if !inspector.exists { try click(inspectorButton) }
        try ready(inspector)
        try firstEpisodePoint().click()
        XCTAssertTrue(waitForFocus(in: table), "Clicking a row must focus the Episode table")
        var path = ["Tab from the table:"]
        defer { attach(path.joined(separator: "\n"), name: appearance + "--episode-table-focus.txt") }

        let toInspector = try XCTUnwrap(tab(until: { self.hasFocus(in: inspector) }, path: &path),
                                        "Tab from the Episode table must reach the Inspector. Path: \(path)")
        for _ in 0..<toInspector { app.typeKey(.tab, modifierFlags: .shift) }
        XCTAssertTrue(waitForFocus(in: table), "\(toInspector) Shift-Tabs from the Inspector must return to the table. Now: \(focusedName())")

        let search = librarySearchField
        try focusListSearch()
        assertKeyboardFocus(search)
        path.append("Tab from Search:")
        let toTable = try XCTUnwrap(tab(until: { self.hasFocus(in: table) }, avoiding: inspector, path: &path),
                                    "Tab from Search must reach the Episode table before the Inspector. Path: \(path)")
        for _ in 0..<toTable { app.typeKey(.tab, modifierFlags: .shift) }
        XCTAssertTrue(waitForKeyboardFocus(search), "\(toTable) Shift-Tabs from the table must return to Search. Now: \(focusedName())")
        app.typeKey(.escape, modifierFlags: [])
    }

    /// Drags rows from New this week onto a sidebar Playlist, checks the new Entries
    /// are selected there, then undoes the drop.
    private func checkEpisodeDrag(count: Int, into playlist: String, undoing: Bool = true) throws {
        // A drop skips Episodes the Playlist already has, so drag only new ones.
        try navigate(playlist)
        try ready(episodeRows.firstMatch)
        // Every text in the Entry rows, so this holds whether or not a title names itself.
        let existing = Set(descendants(try episodeList.snapshot()).filter { $0.elementType == .tableRow || $0.elementType == .outlineRow }
            .flatMap { descendants($0) }.filter { $0.elementType == .staticText }.map(spokenText))
        XCTAssertFalse(existing.isEmpty, "\(playlist) must list its Entries before the drop")
        try openNewThisWeek()
        try ready(episodeRows.firstMatch)
        let visible = visibleEpisodeArea
        let rows = Array(episodeRows.allElementsBoundByIndex.filter {
            guard $0.frame.height > 4, visible.contains($0.frame), let title = try? episodeTitle($0.snapshot()) else { return false }
            return !existing.contains(title)
        }.prefix(count))
        XCTAssertEqual(rows.count, count, "New this week must show \(count) whole rows that \(playlist) lacks. It has: \(existing)")
        let points = rows.map { $0.coordinate(withNormalizedOffset: CGVector(dx: 0.08, dy: 0.5)) }
        points[0].click()
        for point in points.dropFirst() {
            XCUIElement.perform(withKeyModifiers: .command) { point.click() }
        }
        let selected = episodeRows.matching(NSPredicate(format: "selected == true"))
        let selectedAll = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in selected.count == count }, object: nil)
        XCTAssertEqual(XCTWaiter.wait(for: [selectedAll], timeout: 5), .completed, "Select \(count) rows before dragging")
        let titles = try rows.map { try XCTUnwrap(episodeTitle(try $0.snapshot()), "Dragged rows must expose titles") }

        let target = sidebarItem(playlist)
        try ready(target)
        points[count - 1].click(forDuration: 0.5, thenDragTo: target.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5)),
                                withVelocity: .slow, thenHoldForDuration: 0.5)
        let undo = "Undo Play Last"
        try ready(library.buttons[undo], timeout: 20)

        try navigate(playlist)
        let landed = XCTNSPredicateExpectation(predicate: NSPredicate { [self] _, _ in
            guard selected.count == count else { return false }
            let read = Set(selected.allElementsBoundByIndex.compactMap { try? $0.snapshot() }
                .flatMap { descendants($0) }.filter { $0.elementType == .staticText }.map(spokenText))
            return Set(titles).isSubset(of: read)
        }, object: nil)
        XCTAssertEqual(XCTWaiter.wait(for: [landed], timeout: 10), .completed,
                       "Dropping \(titles) on \(playlist) must add and select them there")
        let visibleEntries = visibleEpisodeArea
        for row in selected.allElementsBoundByIndex {
            XCTAssertTrue(visibleEntries.intersects(row.frame), "\(playlist) must scroll the dropped Entries into view")
        }

        guard undoing else { return }
        // Sidebar focus, so a field editor can't take the Undo.
        try menuCommand("Edit", undo)
        let undone = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in selected.count == 0 }, object: nil)
        XCTAssertEqual(XCTWaiter.wait(for: [undone], timeout: 10), .completed, "\(undo) must remove the dropped Entries")
    }

    /// Reorders the active Playlist in Up Next and on its own page.
    private func checkReorderDrags() throws {
        // Default has two Entries after the one that plays. Four are enough to drop between others.
        try checkEpisodeDrag(count: 2, into: "Default", undoing: false)
        let page = try titles(in: episodeList)
        try click(playerBar.buttons["Up Next"])
        try waitForNowPlayingToExpand()
        let queue = nowPlayingSheet.descendants(matching: .any).matching(identifier: "nowPlaying.queue").firstMatch
        try ready(episodeRows(in: queue).firstMatch)
        let start = queueTitles(queue)
        XCTAssertEqual(start, page, "Up Next keeps the earlier, current and upcoming entries in playlist order")
        guard start.count == 6 else { return }
        try ready(nowPlayingSheet.buttons["nowPlaying.currentEpisode"])
        let undo = "Undo Move Entries"
        let lastToNext = [start[0], start[1], start[5], start[2], start[3], start[4]]

        attach("start: \(start)", name: appearance + "--up-next-start.txt")
        try dragRow(5, before: 2, in: queue)
        try expect(lastToNext, "Dropping the last Entry just below the current episode") { [self] in queueTitles(queue) }
        attachWindow("up-next-last-to-top")
        try dragRow(2, before: nil, in: queue)
        try expect(start, "Dropping the first upcoming Entry below the last") { [self] in queueTitles(queue) }
        try dragRow(3, before: 5, in: queue)
        try expect([start[0], start[1], start[2], start[4], start[3], start[5]], "Dropping an Entry between two others") { [self] in queueTitles(queue) }
        attachWindow("up-next-between")
        try menuCommand("Edit", undo, waitForEnabled: true)
        try expect(start, undo) { [self] in queueTitles(queue) }
        try dragRow(5, before: 2, in: queue)
        try expect(lastToNext, "Dropping after the current episode following Undo") { [self] in queueTitles(queue) }

        try click(nowPlayingClose)
        try waitForNowPlayingToClose()
        try navigate("Default")
        try ready(episodeRows.firstMatch)
        // The first two are an earlier Entry and the one that plays, which a drop in Up Next never passes.
        let moved = [page[0], page[1], page[5], page[2], page[3], page[4]]
        try expect(moved, "The Playlist after dragging in Up Next") { [self] in (try? titles(in: episodeList)) ?? [] }
        // The two Entries added above are still selected, and a drag from a selected row takes them all.
        try firstEpisodePoint().click()
        try dragRow(2, before: nil, in: episodeList)
        try expect(page, "Dropping an Entry last on the Playlist's page") { [self] in (try? titles(in: episodeList)) ?? [] }
        try dragRow(5, before: 1, in: episodeList)
        try expect([page[0], page[5], page[1], page[2], page[3], page[4]], "Dropping an Entry second on the Playlist's page") { [self] in
            (try? titles(in: episodeList)) ?? []
        }
        attachWindow("playlist-page")
        try menuCommand("Edit", undo, waitForEnabled: true)
        try expect(page, undo + " on the Playlist's page") { [self] in (try? titles(in: episodeList)) ?? [] }
    }

    private func titles(in list: XCUIElement) throws -> [String] {
        try episodeRows(in: list).allElementsBoundByIndex.compactMap { episodeTitle(try $0.snapshot()) }
    }

    private func queueTitles(_ queue: XCUIElement) -> [String] {
        let prefixes = ["Play from Here: ", "Pause: ", "Resume: "]
        guard let tree = try? queue.snapshot() else { return [] }
        return descendants(tree).sorted { $0.frame.minY < $1.frame.minY }.compactMap { element in
            guard element.elementType == .button,
                  let prefix = prefixes.first(where: { element.label.hasPrefix($0) }) else { return nil }
            return String(element.label.dropFirst(prefix.count))
        }
    }

    /// Drops one row on the gap above another, or below the last row.
    private func dragRow(_ from: Int, before to: Int?, in list: XCUIElement) throws {
        let rows = episodeRows(in: list).allElementsBoundByIndex
        XCTAssertTrue(rows.indices.contains(from) && rows.indices.contains(to ?? 0), "Only \(rows.count) rows to drag")
        guard let last = rows.last, rows.indices.contains(from), rows.indices.contains(to ?? 0) else { return }
        let grip = rows[from].coordinate(withNormalizedOffset: CGVector(dx: 0.3, dy: 0.5))
        let gap = (to.map { rows[$0] } ?? last).coordinate(withNormalizedOffset: CGVector(dx: 0.3, dy: to == nil ? 0.95 : 0.05))
        grip.click(forDuration: 0.5, thenDragTo: gap, withVelocity: .slow, thenHoldForDuration: 0.5)
    }

    private func expect(_ order: [String], _ message: String, file: StaticString = #filePath, line: UInt = #line,
                        read: @escaping () -> [String]) throws {
        let reached = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in read() == order }, object: nil)
        let result = XCTWaiter.wait(for: [reached], timeout: 10)
        if result != .completed { attachWindow("wrong-order") }
        XCTAssertEqual(result, .completed, "\(message) must give \(order), not \(read())", file: file, line: line)
    }

    private func attachWindow(_ name: String) {
        let screenshot = XCTAttachment(screenshot: library.screenshot())
        screenshot.name = appearance + "--" + name + ".png"
        screenshot.lifetime = .keepAlways
        add(screenshot)
    }

    /// The table's own frame covers every row; this is the part on screen,
    /// below the column headers and above the player.
    private var visibleEpisodeArea: CGRect {
        let list = episodeList
        var top = list.frame.minY
        for title in ["Episode", "Entry"] where list.buttons[title].firstMatch.exists {
            top = max(top, list.buttons[title].firstMatch.frame.maxY)
        }
        let bottom = min(list.frame.maxY, library.frame.maxY, library.buttons["Open Now Playing"].frame.minY)
        return CGRect(x: list.frame.minX, y: top, width: list.frame.width, height: max(0, bottom - top)).insetBy(dx: -1, dy: -1)
    }

    private func tab(until reached: () -> Bool, avoiding other: XCUIElement? = nil, limit: Int = 30,
                     path: inout [String]) -> Int? {
        for count in 1...limit {
            app.typeKey(.tab, modifierFlags: [])
            if reached() { path.append("\(count): reached"); return count }
            path.append("\(count): \(focusedName())")
            if let other, hasFocus(in: other) { return nil }
        }
        return nil
    }

    /// AppKit can report focus on a table or on one of its rows.
    private func hasFocus(in element: XCUIElement) -> Bool {
        element.value(forKey: "hasKeyboardFocus") as? Bool == true ||
            element.descendants(matching: .any).matching(NSPredicate(format: "hasKeyboardFocus == true")).count > 0
    }

    private func waitForFocus(in element: XCUIElement) -> Bool {
        let focused = XCTNSPredicateExpectation(predicate: NSPredicate { [self] _, _ in hasFocus(in: element) }, object: nil)
        return XCTWaiter.wait(for: [focused], timeout: 5) == .completed
    }

    private func focusedName() -> String {
        let focused = library.descendants(matching: .any).matching(NSPredicate(format: "hasKeyboardFocus == true")).firstMatch
        guard focused.exists else { return "nothing in the Library window" }
        return [roleName(focused.elementType), focused.identifier, focused.label].filter { !$0.isEmpty }.joined(separator: " ")
    }

    /// The title is the first text that names itself; the Podcast name follows it.
    private func episodeTitle(_ row: any XCUIElementSnapshot) -> String? {
        descendants(row).first { $0.elementType == .staticText && !$0.identifier.isEmpty && $0.identifier == spokenText($0) }?.identifier
    }

    private func spokenText(_ node: any XCUIElementSnapshot) -> String {
        if let value = node.value as? String, !value.isEmpty { return value }
        return node.label
    }

    private func checkNarrowPaneSwaps() throws {
        try hideInspector()
        assertLibraryPanes(sidebar: false, inspector: false, after: "closing Inspector")

        // SwiftUI can grow the window when revealing the sidebar. Restore the
        // narrow width with the sidebar visible before exercising each open route.
        try showSidebar()
        narrowLibraryForPaneSwap()
        try click(inspectorButton)
        assertLibraryPanes(sidebar: false, inspector: true, after: "clicking the Inspector button")
        XCTAssertEqual(library.frame.width, 760, accuracy: 1, "Screen 43 must capture the minimum-width Library")
        let length = episodeList.buttons["Length"].firstMatch
        try ready(length)
        let layoutDeadline = Date().addingTimeInterval(5)
        while length.frame.maxX > episodeList.frame.maxX + 2 && Date() < layoutDeadline {
            Thread.sleep(forTimeInterval: 0.15)
        }
        XCTAssertLessThanOrEqual(length.frame.maxX, episodeList.frame.maxX + 2, "The Length column must fit in the Inspector-width viewport")
        XCTAssertLessThanOrEqual(episodeRows.firstMatch.frame.maxX, episodeList.frame.maxX + 2, "The table must not retain its pre-Inspector width")
        try capture("43-narrow-inspector-no-sidebar")

        try click(sidebarButton)
        assertLibraryPanes(sidebar: true, inspector: false, after: "showing the sidebar with the toolbar button")
        app.typeKey("s", modifierFlags: [.command, .control])
        assertLibraryPanes(sidebar: false, inspector: false, after: "hiding the sidebar with Control-Command-S")

        try showSidebar()
        assertLibraryPanes(sidebar: true, inspector: false, after: "showing the sidebar with Control-Command-S")
        narrowLibraryForPaneSwap()
        app.typeKey("i", modifierFlags: [.command, .option])
        assertLibraryPanes(sidebar: false, inspector: true, after: "opening Inspector with Option-Command-I")

        try showSidebar()
        narrowLibraryForPaneSwap()
        let openInspectorToggle = library.toolbars.buttons.matching(NSPredicate(
            format: "identifier == %@ AND label == %@", "library.inspector", "Hide Inspector")).firstMatch
        try menuCommand("View", "Show Inspector", until: openInspectorToggle)
        assertLibraryPanes(sidebar: false, inspector: true, after: "choosing View > Show Inspector")

        try showSidebar()
        assertLibraryPanes(sidebar: true, inspector: false, after: "showing the sidebar again")
        app.typeKey("s", modifierFlags: [.command, .control])
        assertLibraryPanes(sidebar: false, inspector: false, after: "hiding the sidebar with Control-Command-S")
    }

    private func narrowLibraryForPaneSwap(sidebar: Bool = true) {
        let window = library
        for inset in [-1.0, 2] where window.frame.width > 761 {
            let edge = window.coordinate(withNormalizedOffset: CGVector(dx: 1, dy: 0.5))
                .withOffset(CGVector(dx: inset, dy: 0))
            let target = window.coordinate(withNormalizedOffset: CGVector(dx: 0, dy: 0.5))
                .withOffset(CGVector(dx: 200, dy: 0))
            edge.click(forDuration: 0.3, thenDragTo: target)
        }
        XCTAssertEqual(window.frame.width, 760, accuracy: 1, "The pane swap must start at the minimum Library width")
        assertLibraryPanes(sidebar: sidebar, inspector: false, after: "resizing for the Inspector command")
    }

    private func assertLibraryPanes(sidebar: Bool, inspector: Bool, after action: String,
                                    file: StaticString = #filePath, line: UInt = #line) {
        let window = library
        // Read both panes from one tree. A failed element-specific wait can make
        // XCTest try to resolve the staged application URL again for diagnostics.
        let deadline = Date().addingTimeInterval(5)
        var summary = "Library snapshot unavailable"
        repeat {
            if let snapshot = try? window.snapshot() {
                let elements = descendants(snapshot)
                let hasSidebar = elements.contains { $0.elementType == .outline && $0.label == "Sidebar" }
                let hasInspector = elements.contains {
                    $0.label == "Episode Inspector" || $0.identifier == "library.episodeSelectionInspector"
                        || ($0.elementType == .staticText && $0.value as? String == "Select an Episode")
                }
                let inspectorToggle = elements.first { $0.identifier == "library.inspector" }?.label
                let sidebarToggles = elements.filter {
                    $0.elementType == .button && ["Hide Sidebar", "Show Sidebar"].contains($0.label)
                }
                let sidebarToggle = sidebarToggles.first { $0.identifier == "library.sidebar" }?.label
                if hasSidebar == sidebar, hasInspector == inspector,
                   sidebarToggles.count == 1, sidebarToggle == (sidebar ? "Hide Sidebar" : "Show Sidebar"),
                   inspectorToggle == (inspector ? "Hide Inspector" : "Show Inspector") { return }
                let toggleDescriptions = sidebarToggles.map { button in
                    "\(button.label) (identifier=\(button.identifier.isEmpty ? "<none>" : button.identifier))"
                }
                summary = "width \(snapshot.frame.width), sidebar \(hasSidebar), sidebar buttons \(toggleDescriptions), Inspector \(hasInspector), toggle \(inspectorToggle ?? "missing")"
            }
            Thread.sleep(forTimeInterval: 0.1)
        } while Date() < deadline
        XCTFail("Expected sidebar \(sidebar) and Inspector \(inspector) after \(action). Found \(summary).", file: file, line: line)
    }

    private func scrollEpisodesBeneathBars() throws {
        // Track the same two rows before and after scrolling. Overlay scrollers
        // are not always present in the Episode list's accessibility tree.
        let list = episodeList
        let table = try list.snapshot()
        let headerBottom = list.buttons["Episode"].firstMatch.frame.maxY
        let playerTop = library.buttons["Open Now Playing"].frame.minY - 22
        let rows = descendants(table).filter { [.tableRow, .outlineRow].contains($0.elementType) }
        let firstRow = try XCTUnwrap(rows.first)
        let underPlayer = try XCTUnwrap(rows.first { $0.frame.maxY > playerTop + 8 && $0.frame.minY < table.frame.maxY },
                                       "The Library results must include an Episode starting beneath the player")
        func row(matching snapshot: XCUIElementSnapshot) throws -> XCUIElement {
            let title = try XCTUnwrap(descendants(snapshot).first { $0.elementType == .staticText })
            return episodeRows.containing(.staticText, identifier: title.value as? String ?? title.label).firstMatch
        }
        let first = try row(matching: firstRow)
        let last = try row(matching: underPlayer)
        let startingBottom = underPlayer.frame.maxY
        XCTAssertGreaterThanOrEqual(firstRow.frame.minY, headerBottom - 1, "The first Episode starts below the column header")

        let listPoint = episodeList.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.4))
        let scrolled = NSPredicate { _, _ in
            guard let lastFrame = try? last.snapshot().frame, !lastFrame.isEmpty,
                  lastFrame.minY >= headerBottom - 1,
                  lastFrame.maxY < startingBottom - 8, lastFrame.maxY <= playerTop + 1 else { return false }
            guard let firstFrame = try? first.snapshot().frame else { return true }
            return firstFrame.isEmpty || firstFrame.minY < headerBottom - 4
        }
        for delta in [-160.0, -400.0] {
            listPoint.hover()
            episodeList.scroll(byDeltaX: 0, deltaY: delta)
            let moved = XCTNSPredicateExpectation(predicate: scrolled, object: nil)
            if XCTWaiter.wait(for: [moved], timeout: 5) == .completed { return }
        }
        XCTFail("Scrolling must move the first Episode beneath the column header and bring the overlapping Episode clear of the player")
    }

    private func checkPlaylistSettingsTrash() throws {
        try navigate("Commute")
        try ready(episodeRows.firstMatch)
        let entryCount = episodeRows.count
        let settings = library.descendants(matching: .any).matching(identifier: "playlist.settings").firstMatch
        try click(settings)
        try sheet("Playlist Settings")
        let panel = library.sheets.firstMatch
        let field = panel.textFields["Playlist Name"]
        let delete = panel.buttons["Delete Playlist"]
        let restore = panel.buttons["Restore Playlist"]
        let save = panel.buttons["Save"]
        let close = panel.buttons["Close"]
        let clearOnPlayed = panel.checkBoxes["Clear on Played"]
        try ready(clearOnPlayed)
        let savedClearOnPlayed = String(describing: try XCTUnwrap(clearOnPlayed.value))
        try click(field)
        app.typeKey("a", modifierFlags: .command)
        app.typeText("Morning")
        app.typeKey(.space, modifierFlags: [])
        app.typeText("Commute")
        assertSearchValue(field, "Morning Commute", "Space must insert a character in Playlist Settings")
        try click(clearOnPlayed)
        let stagedClearOnPlayed = String(describing: try XCTUnwrap(clearOnPlayed.value))
        XCTAssertNotEqual(stagedClearOnPlayed, savedClearOnPlayed)
        try click(delete)
        try ready(text("“Commute” is in the Trash.", in: panel))
        try ready(restore)
        try ready(close)
        XCTAssertFalse(save.exists)
        XCTAssertFalse(panel.buttons["Cancel"].exists)
        XCTAssertFalse(field.isEnabled)
        XCTAssertEqual(field.value as? String, "Morning Commute")
        XCTAssertTrue(sidebarItem("Commute").waitForNonExistence(timeout: 5))
        let trash = sidebarItem("Trash")
        let trashDescription = trash.label + " " + String(describing: trash.value ?? "")
        XCTAssertTrue(trashDescription.contains("1"), "The sidebar must count the deleted Playlist")
        XCTAssertTrue(library.title.hasPrefix("Commute"), "Keep the Playlist title behind its Settings sheet")
        XCTAssertTrue(library.title.contains("In the Trash"), "Mark the background Playlist as in the Trash")
        XCTAssertEqual(episodeRows.count, entryCount, "Keep the Playlist Entries visible behind Settings")
        try capture("11a-playlist-settings-deleted", expectsSheet: true)

        // The Restore command belongs to the deleted settings sheet from screen 11a.
        try menuCommand("Playlist", "Restore", until: save, retryFocus: text("Playlist Settings", in: panel))
        XCTAssertTrue(save.wait(for: \.isEnabled, toEqual: true, timeout: 10))
        try ready(sidebarItem("Commute"))
        XCTAssertTrue(field.isEnabled)
        XCTAssertEqual(field.value as? String, "Morning Commute")

        try click(delete)
        XCTAssertTrue(restore.wait(for: \.isEnabled, toEqual: true, timeout: 10))
        // Use the Edit command's shortcut while the sheet owns the key window.
        app.typeKey("z", modifierFlags: .command)
        XCTAssertTrue(save.wait(for: \.isEnabled, toEqual: true, timeout: 10))
        XCTAssertTrue(field.isEnabled)
        XCTAssertEqual(field.value as? String, "Morning Commute")
        try ready(sidebarItem("Commute"))

        for key: XCUIKeyboardKey? in [nil, .return, .escape] {
            try click(delete)
            XCTAssertTrue(close.wait(for: \.isEnabled, toEqual: true, timeout: 5))
            if let key { panel.typeKey(key, modifierFlags: []) } else { try click(close) }
            XCTAssertTrue(panel.waitForNonExistence(timeout: 10), "Close must dismiss with a click, Return and Escape")
            try ready(library.buttons["Open Market Hours, Subscription"])
            try navigate("Trash")
            try click(library.buttons["Restore Playlist Commute"])
            try navigate("Commute")
            try click(settings)
            try sheet("Playlist Settings")
            XCTAssertEqual(field.value as? String, "Morning Commute", "Close must preserve the draft name")
            XCTAssertEqual(String(describing: try XCTUnwrap(clearOnPlayed.value)), stagedClearOnPlayed,
                           "Close must preserve the draft Clear on Played setting")
        }
        try dismissSheet("Cancel")
        try click(settings)
        try sheet("Playlist Settings")
        XCTAssertEqual(field.value as? String, "Commute", "Editable Cancel must discard the draft name")
        XCTAssertEqual(String(describing: try XCTUnwrap(clearOnPlayed.value)), savedClearOnPlayed,
                       "Editable Cancel must discard the draft Clear on Played setting")
        try dismissSheet("Cancel")
    }

    private func captureLargeSidebar(from root: URL, style: String) throws {
        let origin = try String(contentsOf: root.appendingPathComponent("sidebar-origin"), encoding: .utf8)
        try launch(from: root, copy: "sidebar-" + appearance, style: style, origin: origin)
        let sidebar = library.outlines["Sidebar"]
        try ready(sidebarItem("Tour View 04"), timeout: 60)
        try ready(library.buttons["Open Now Playing"])
        let player = library.descendants(matching: .any).matching(identifier: "library.player").firstMatch
        try ready(player)
        try capture("40-large-sidebar")

        let last = sidebarItem("Search")
        let sidebarPoint = sidebar.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.4))
        // Poll in test code: XCUIElement queries inside an NSPredicate block can fail
        // mid-query in the VM (seen 18 Nov in Dark only).
        var reachedBottom = false
        for _ in 0..<6 where !reachedBottom {
            sidebarPoint.hover()
            sidebar.scroll(byDeltaX: 0, deltaY: -600)
            for _ in 0..<8 where !reachedBottom {
                if last.waitForExistence(timeout: 0.5) {
                    let frame = last.frame
                    reachedBottom = !frame.isEmpty && sidebar.frame.contains(frame) && frame.maxY <= player.frame.minY
                }
                if !reachedBottom { Thread.sleep(forTimeInterval: 0.25) }
            }
        }
        XCTAssertTrue(reachedBottom, "The last sidebar row must scroll above the player")
        try ready(sidebarItem("Tour Playlist 30"))
        try capture("41-large-sidebar-bottom")
        try captureSidebarFolding(in: sidebar)
    }

    private func captureSidebarFolding(in sidebar: XCUIElement) throws {
        let views = sidebar.staticTexts["Views"]
        let playlists = sidebar.staticTexts["Playlists"]
        let newView = sidebar.buttons["New View…"]
        let newPlaylist = sidebar.buttons["New Playlist…"]
        let selectedView = sidebarItem("New this week")
        let defaultPlaylist = sidebarItem("Default")

        func toggle(_ header: XCUIElement, named name: String) throws {
            try ready(header)
            header.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5)).hover()
            let disclosure = sidebar.outlineRows.containing(.staticText, identifier: name)
                .firstMatch.disclosureTriangles.firstMatch
            try click(disclosure.exists ? disclosure : header)
        }

        sidebar.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.4)).hover()
        try reveal(views, in: sidebar, scrollDelta: 600)
        try ready(newView)
        try openNewThisWeek()
        let viewWindow = app.windows.matching(NSPredicate(format: "title BEGINSWITH %@", "New this week")).firstMatch
        let viewEpisode = text("Who sets the price of rice?", in: episodeTable(in: viewWindow))
        try ready(viewEpisode)

        try toggle(views, named: "Views")
        XCTAssertTrue(selectedView.waitForNonExistence(timeout: 5), "Folding Views must hide the selected row")
        XCTAssertTrue(newView.waitForNonExistence(timeout: 5), "Folding Views must hide New View")
        XCTAssertTrue(viewEpisode.exists, "Folding the selected View must keep its detail visible")
        try toggle(views, named: "Views")
        try ready(selectedView)
        try ready(newView)

        try reveal(defaultPlaylist, in: sidebar)
        try ready(newPlaylist)
        try toggle(playlists, named: "Playlists")
        XCTAssertTrue(defaultPlaylist.waitForNonExistence(timeout: 5), "Folding Playlists must hide its rows")
        XCTAssertTrue(newPlaylist.waitForNonExistence(timeout: 5), "Folding Playlists must hide New Playlist")
        try capture("42-large-sidebar-playlists-folded")
        try toggle(playlists, named: "Playlists")
        try ready(defaultPlaylist)
        try ready(newPlaylist)
    }

    private func captureHalfDisplay() throws {
        let screenWidth = try XCTUnwrap(NSScreen.main, "The VM tour requires a display").frame.width
        var candidate: CGRect?
        var stableSince = ContinuousClock.now
        try tileLibraryOnLeft { frame in
            // macOS can inset a tile from the display edge and the centre divider.
            guard abs(frame.minX) <= 32 && abs(frame.width - screenWidth / 2) <= 32 else {
                candidate = nil
                return false
            }
            // An intermediate frame can satisfy the half-display bounds before
            // AppKit finishes the tile. Use the settled frame for restoration.
            if candidate != frame {
                candidate = frame
                stableSince = .now
            }
            return stableSince.duration(to: .now) >= .milliseconds(350)
        }
        XCTAssertFalse(library.outlines["Sidebar"].exists, "Widening must leave the sidebar hidden")
        let tiledFrame = try XCTUnwrap(candidate)
        func restoreTileIfNeeded() throws {
            try tileLibraryOnLeft { frame in
                abs(frame.minX - tiledFrame.minX) <= 1 && abs(frame.width - tiledFrame.width) <= 1
            }
        }
        try showSidebar()
        try restoreTileIfNeeded()

        try navigate("Subscriptions")
        try openNewThisWeek()
        try firstEpisodePoint().click()
        if !episodeInspector.exists {
            try menuCommand("Episode", "Show Episode Details", until: episodeInspector)
        }
        try restoreTileIfNeeded()
        try assertInspectorActionTargets()
        try capture("37-half-display-episode-inspector")
        try assertEpisodeTableLayout()

        if !library.outlines["Sidebar"].exists {
            try showSidebar()
            try restoreTileIfNeeded()
        }
        try navigate("Subscriptions")
        try click(library.buttons["Open Market Hours, Subscription"])
        try ready(text("Who sets the price of rice?", in: episodeList))
        for name in ["Share Podcast", "Copy Feed Address"] {
            let action = library.buttons[name]
            try ready(action)
            XCTAssertTrue(action.isHittable && library.frame.contains(action.frame))
        }
        assertLibraryPanes(sidebar: true, inspector: false, after: "opening the tiled Podcast page")
        try capture("38-half-display-podcast-market-hours")
        try assertEpisodeTableLayout(inPodcast: true)

        try navigate("Commute")
        try ready(episodeRows.firstMatch)
        let search = librarySearchField
        XCTAssertTrue(search.wait(for: \.label, toEqual: "Search this list", timeout: 15))
        assertLibraryPanes(sidebar: true, inspector: false, after: "opening tiled Commute without a selection")
        XCTAssertTrue(search.isHittable && library.frame.contains(search.frame), "Playlist Search must stay visible at half width")
        XCTAssertEqual(search.label, "Search this list")
        XCTAssertTrue(library.toolbars.firstMatch.frame.contains(search.frame))
        try capture("39-half-display-commute")
        try assertEpisodeTableLayout(inPlaylist: true)
        try assertClearSearchTarget(windowWidth: 960)
    }

    private func tileLibraryOnLeft(matching tile: (CGRect) -> Bool) throws {
        if tile(library.frame) { return }
        // Prefer the system Tile Left shortcut (Globe-Control-Left Arrow): snapshotting the
        // system-owned Move & Resize submenu intermittently crashes XCTest in the VM
        // ("Failed to determine bundle identifier"). The menu remains the fallback.
        library.typeKey(.leftArrow, modifierFlags: [.function, .control])
        let shortcutDeadline = Date().addingTimeInterval(5)
        repeat {
            if tile(library.frame) { return }
            Thread.sleep(forTimeInterval: 0.1)
        } while Date() < shortcutDeadline
        let windowMenu = app.menuBars.menuBarItems["Window"]
        let moveAndResize = windowMenu.menuItems["Move & Resize"].firstMatch
        let left = moveAndResize.menuItems["Left"].firstMatch
        // The VM sometimes needs a second attempt to open the submenu or apply the tile.
        for _ in 0..<3 {
            try click(windowMenu)
            if moveAndResize.waitForExistence(timeout: 5),
               let row = try? moveAndResize.snapshot(),
               let menu = try? windowMenu.snapshot(),
               let target = menuRowCoordinate(windowMenu, menu: menu.frame, row: row.frame) {
                target.hover()
                // Click the snapshot's position: if the submenu closes before the
                // click, XCTest's re-lookup would fail the test instead of retrying.
                if left.waitForExistence(timeout: 5), let item = try? left.snapshot(), item.isEnabled,
                   !item.frame.isEmpty {
                    let menuFrame = windowMenu.frame
                    windowMenu.coordinate(withNormalizedOffset: .zero)
                        .withOffset(CGVector(dx: item.frame.midX - menuFrame.minX, dy: item.frame.midY - menuFrame.minY))
                        .click()
                    let deadline = Date().addingTimeInterval(5)
                    repeat {
                        if tile(library.frame) { return }
                        Thread.sleep(forTimeInterval: 0.1)
                    } while Date() < deadline
                }
            }
            refocusLibraryAfterMenu()
        }
        XCTFail("Window > Move & Resize > Left must tile the Library to half the display. Found \(library.frame).")
    }

    private func recordResponseTimings(from output: URL, warmUpRuns: Int = 0, includePlayback: Bool = false) throws {
        let newThisWeek = sidebarItem("New this week")
        let episodeTitle = "Who sets the price of rice?"
        let listedEpisode = text(episodeTitle, in: episodeTable(in: library))
        let settings = settingsWindow
        let newPlaylist = library.sheets.firstMatch
        // The fixture has one match for "rice". Require the filtered count and the matching row.
        let filteredWindow = app.windows.matching(NSPredicate(format: "title BEGINSWITH %@", "New this week – 1 Episode")).firstMatch
        let filteredEpisode = text(episodeTitle, in: episodeTable(in: filteredWindow))
        let runCount = 5
        var recording = false
        var inputs: [String: [Range<TimeInterval>]] = [:]
        @discardableResult
        func perform(_ step: String, until result: XCUIElement, input: () -> Void) -> Bool {
            // These bounds identify the intended event in the app log, excluding
            // setup and screenshot captures. Both times in each delta come from the app.
            let start = CACurrentMediaTime()
            input()
            if recording { inputs[step, default: []].append(start..<CACurrentMediaTime()) }
            return result.exists || result.waitForExistence(timeout: 30)
        }

        // ui-tour-guest.sh starts an opt-in profiler when this step appears in the log.
        XCTContext.runActivity(named: "Begin response timing runs") { _ in }
        for run in 0..<(warmUpRuns + runCount) {
            recording = run >= warmUpRuns
            try navigate("Subscriptions")
            try ready(library.buttons["Open Market Hours, Subscription"])

            if perform("playlist", until: newPlaylist, input: { app.typeKey("n", modifierFlags: [.command, .shift]) }) {
                // Verify the initial editor really accepts input without a click.
                // Do not charge the automation delay to either in-app timing.
                let name = newPlaylist.textFields["Playlist Name"]
                try ready(name)
                app.typeKey("x", modifierFlags: [])
                assertValue("x", of: name)
                app.typeKey(.delete, modifierFlags: [])
                try dismissSheet("Cancel")
            }

            if perform("settings", until: settings, input: { app.typeKey(",", modifierFlags: .command) }) {
                settings.typeKey("w", modifierFlags: .command)
                XCTAssertTrue(settings.waitForNonExistence(timeout: 15), "Close Settings before the next task")
            }

            try ready(newThisWeek)
            guard perform("sidebar", until: listedEpisode, input: { newThisWeek.click() }) else { continue }
            if episodeInspector.exists {
                try focusListSearch()
                app.typeText("no matching tour episode")
                try ready(text("No Matching Episodes"))
                app.typeKey(.escape, modifierFlags: [])
                try ready(listedEpisode)
            }
            XCTAssertFalse(episodeInspector.exists, "Measure the first selection with a hidden Inspector")
            let episode = try firstEpisodePoint()
            XCTAssertTrue(perform("inspector", until: inspectorTitle(episodeTitle)) { episode.click() },
                          "The first selection must show its title in the Inspector at the default width")
            let second = episodeRows.element(boundBy: 1)
            try ready(second)
            let title = second.staticTexts.firstMatch
            let secondTitle = (title.value as? String) ?? title.label
            XCTAssertFalse(secondTitle.isEmpty, "Use the second row’s title for the open-Inspector timing")
            perform("inspector-open", until: inspectorTitle(secondTitle)) {
                second.coordinate(withNormalizedOffset: CGVector(dx: 0.08, dy: 0.5)).click()
            }

            try focusListSearch()
            app.typeText("ric")
            perform("filter", until: filteredEpisode) { app.typeKey("e", modifierFlags: []) }
            app.typeKey(.escape, modifierFlags: [])
        }

        if includePlayback {
            try openNewThisWeek()
            let player = library.descendants(matching: .any).matching(identifier: "library.player").firstMatch
            let paused = player.buttons["Play"]
            let playing = player.buttons["Pause"]
            let targets = [episodeTitle, "The quiet edge of the solar system"]
            let table = episodeTable(in: library)
            let started = CACurrentMediaTime()
            try click(paused)
            try ready(playing)
            defer { if playing.exists { playing.click() } }
            // Establish a different selection before timing the first click.
            try click(text(targets[1], in: table))
            try ready(inspectorTitle(targets[1]))
            recording = true
            for run in 0..<runCount {
                if run == 2 {
                    let report = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in
                        let log = (try? String(contentsOf: output, encoding: .utf8)) ?? ""
                        return log.split(separator: "\n").contains { line in
                            let fields = line.split(separator: "\t")
                            guard fields.count == 2, fields[0] == "position-report", let at = Double(fields[1]) else { return false }
                            return at >= started
                        }
                    }, object: nil)
                    XCTAssertEqual(XCTWaiter.wait(for: [report], timeout: 30), .completed,
                                   "A position report must commit during the playing timing runs")
                }
                let title = targets[run % targets.count]
                let row = text(title, in: table)
                try ready(row)
                XCTAssertTrue(perform("inspector-playing", until: inspectorTitle(title)) { row.click() })
                XCTAssertTrue(playing.exists, "Selecting another Episode must leave playback running")
            }
        }

        let log = (try? String(contentsOf: output, encoding: .utf8)) ?? ""
        let samples = log.split(separator: "\n").compactMap { line -> ResponseSample? in
            let fields = line.split(separator: "\t")
            guard fields.count == 4 || fields.count == 6,
                  let input = Double(fields[1]), let frame = Double(fields[2]), let ms = Double(fields[3]),
                  input.isFinite, ms.isFinite, ms >= 0 else { return nil }
            let selection = fields.count == 6 ? Double(fields[4]) : nil
            let body = fields.count == 6 ? Double(fields[5]) : nil
            return ResponseSample(step: String(fields[0]), input: input, frame: frame, ms: ms, selection: selection, body: body)
        }
        func summary(_ step: String, _ name: String, loggedAs: String? = nil, phases: Bool = false) -> String {
            let observed = inputs[step, default: []].compactMap { range in
                samples.first { $0.step == (loggedAs ?? step) && range.contains($0.input) }
            }
            let total = timingSummary(name, observed.map(\.ms).sorted(), runs: runCount)
            guard phases else { return total }
            let splits = observed.compactMap(\.inspectorPhases)
            return [
                total,
                timingSummary("  Input → selection handled", splits.map(\.handling).sorted(), runs: runCount),
                timingSummary("  Selection handled → Inspector shell body evaluated", splits.map(\.body).sorted(), runs: runCount),
                timingSummary("  Inspector shell body evaluated → first frame", splits.map(\.layoutAndFrame).sorted(), runs: runCount),
            ].joined(separator: "\n")
        }

        let process = ProcessInfo.processInfo
        let report = [
            "Appearance: \(appearance)",
            "VM hardware model: \(hardwareModel()) (\(process.processorCount) CPUs, \(process.physicalMemory / (1 << 30)) GiB RAM)",
            "macOS: \(process.operatingSystemVersionString)",
            "Method: input event to first presented frame, measured in-app in the VM. Ends at the target time of the first display-link frame after the result appears.",
            "Inspector results mark the selected title's first frame. Phase p75 values are independent percentiles. Deferred details are outside this interval.",
            "Default window size, local demo Library, p75 by nearest rank. RESP-01 target: p75 ≤ 200 ms over at least five samples.",
            "If sidebar navigation does not reach the Episode list, the selection and filter runs for that iteration are skipped.",
            "",
            summary("sidebar", "Sidebar → New this week Episode list"),
            summary("inspector", "Select Episode → Episode Inspector (pane opens)", phases: true),
            summary("inspector-open", "Select Episode → Episode Inspector (pane stays open)", loggedAs: "inspector", phases: true),
            summary("playlist", "Shift-Cmd-N → New Playlist sheet"),
            summary("playlist", "Shift-Cmd-N → editable Name field owns keyboard focus", loggedAs: "playlist-editor"),
            summary("settings", "Cmd-, → Settings window"),
            summary("filter", "Final e in rice → filtered Episode list"),
        ]
        let playback = includePlayback ? [
            summary("inspector-playing", "Select Episode → Episode Inspector while another Episode plays", loggedAs: "inspector", phases: true)
        ] : []
        attach((report + playback).joined(separator: "\n") + "\n", name: appearance + "--timings.txt")
    }

    private struct ResponseSample {
        let step: String
        let input: TimeInterval
        let frame: TimeInterval
        let ms: Double
        let selection: TimeInterval?
        let body: TimeInterval?

        var inspectorPhases: (handling: Double, body: Double, layoutAndFrame: Double)? {
            guard let selection, let body, selection >= input, body >= selection, frame >= body else { return nil }
            return ((selection - input) * 1_000, (body - selection) * 1_000, (frame - body) * 1_000)
        }
    }

    private func inspectorTitle(_ title: String) -> XCUIElement {
        episodeInspector.staticTexts.matching(NSPredicate(
            format: "identifier == %@ AND (value == %@ OR label == %@)", "inspector.episodeTitle", title, title)).firstMatch
    }

    private func timingSummary(_ name: String, _ observed: [Double], runs: Int) -> String {
        let coverage = "\(name): samples=\(observed.count)/\(runs)"
        guard observed.count == runs, let max = observed.last else {
            return coverage + ", unobserved (short sample count)"
        }
        let rank = Int(ceil(Double(observed.count) * 0.75))
        return coverage + String(format: ", p75=%.1f ms, max=%.1f ms", observed[rank - 1], max)
    }

    private func hardwareModel() -> String {
        var size = 0
        guard sysctlbyname("hw.model", nil, &size, nil, 0) == 0, size > 1 else { return "unavailable" }
        var bytes = [UInt8](repeating: 0, count: size)
        guard sysctlbyname("hw.model", &bytes, &size, nil, 0) == 0 else { return "unavailable" }
        return String(decoding: bytes.prefix { $0 != 0 }, as: UTF8.self)
    }

    private func captureShowBorders() throws {
        try openNewThisWeek()
        try ready(episodeRows.firstMatch)
        try capture("02-new-this-week")
        try selectFirstEpisode()
        try ready(episodeInspector)
        try capture("03-episode-inspector")
        try openNewPlaylist()
        try capture("13-new-playlist", expectsSheet: true)
        try dismissSheet("Cancel")
        let settings = try openSettings()
        try capture("27-settings-playback", in: settings)
        for (group, name) in [("Playlists and Podcasts", "28-settings-playlists"), ("Appearance", "28a-settings-appearance"),
                              ("Help", "28b-settings-help"), ("Server", "29-settings-server")] {
            try showSettings(group, in: settings)
            try capture(name, in: settings)
        }
        _ = try openAutomationSettings(in: settings)
        try capture("30-settings-automation", in: settings)
    }

    private func openNewThisWeek() throws {
        try navigate("New this week")
        // Search uses the same Episode table. Wait for the destination before
        // clicking a row so it cannot land in the outgoing Search results.
        let view = app.windows.matching(NSPredicate(
            format: "identifier == %@ AND (title == %@ OR title BEGINSWITH %@)",
            library.identifier, "New this week", "New this week – ")).firstMatch
        try ready(episodeTable(in: view))
    }

    private func episodeTable(in window: XCUIElement) -> XCUIElement {
        window.descendants(matching: .any).matching(NSPredicate(format: "label == %@", "Episodes, resizable columns")).firstMatch
    }

    private var librarySearchField: XCUIElement {
        library.toolbars.descendants(matching: .any).matching(identifier: "library.search").firstMatch
    }

    private func focusListSearch() throws {
        let search = librarySearchField
        try ready(search)
        search.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5)).click()
    }

    private func searchLibraryWithShortcut() throws {
        app.typeKey("f", modifierFlags: .command)
        try ready(library.buttons["Create View…"])
        let search = librarySearchField
        try ready(search)
        XCTAssertEqual(search.label, "Search Library")
    }

    private func assertSearchValue(_ field: XCUIElement, _ expected: String, _ message: String,
                                   file: StaticString = #filePath, line: UInt = #line) {
        // A synchronous AX snapshot can itself take longer than the polling
        // budget under load. Accept a matching first read immediately.
        if field.exists, field.value as? String == expected { return }
        let landed = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in
            field.exists && field.value as? String == expected
        }, object: nil)
        XCTAssertEqual(XCTWaiter.wait(for: [landed], timeout: 5), .completed,
                       "\(message). Value: \(String(describing: field.value))", file: file, line: line)
    }

    private func checkOPMLOpenShortcut() throws {
        // AppKit exposes the panel as a window, with its controls hosted by the
        // Open and Save Panel service. Its Open control has a title but no label.
        let chooser = app.windows.matching(identifier: "open-panel").firstMatch
        XCTAssertFalse(chooser.exists, "The OPML chooser must be closed before ⌘O")
        app.typeKey("o", modifierFlags: .command)
        try ready(chooser)
        try ready(text("Choose an OPML", in: chooser))
        app.typeKey(.escape, modifierFlags: [])
        XCTAssertTrue(chooser.waitForNonExistence(timeout: 5), "Escape must dismiss the OPML chooser")
        XCTAssertTrue(library.buttons["Open Market Hours, Subscription"].wait(for: \.isEnabled, toEqual: true, timeout: 5),
                      "The Library must be usable again after dismissing the chooser")
    }

    private func assertPopUpNames(_ names: [String], file: StaticString = #filePath, line: UInt = #line) {
        let popUps = library.sheets.firstMatch.popUpButtons
        for name in names {
            let popUp = popUps.matching(NSPredicate(format: "label == %@", name)).firstMatch
            if !popUp.waitForExistence(timeout: 5) {
                XCTFail("Expected a pop-up named \(name). Sheet pop-up labels: \(popUps.allElementsBoundByIndex.map(\.label))",
                        file: file, line: line)
            }
        }
    }

    private func firstEpisodeOffset(title: String) throws -> CGFloat {
        let table = episodeTable(in: library)
        let first = table.staticTexts.matching(NSPredicate(format: "value == %@ OR label == %@", title, title)).firstMatch
        let header = table.buttons["Episode"].firstMatch
        try ready(first)
        try ready(header)
        let offset = first.frame.minY - header.frame.maxY
        XCTAssertGreaterThanOrEqual(offset, 0, "The View's first row must be below the column header")
        return offset
    }

    private func openNewPlaylist() throws {
        // Use the documented File command to create a Playlist.
        app.typeKey("n", modifierFlags: [.command, .shift])
        try sheet("New Playlist")
    }

    private var settingsWindow: XCUIElement { app.windows.containing(.any, identifier: "Playlists and Podcasts").firstMatch }

    private func openSettings() throws -> XCUIElement {
        app.typeKey(",", modifierFlags: .command)
        let settings = settingsWindow
        try ready(settings)
        try click(settingsTab("Playback", in: settings))
        try ready(text("Speed", in: settings))
        try ready(settingsTab("Automation", in: settings))
        XCTAssertFalse(mcpSetting(in: settings).exists, "Only the Playback pane should be exposed")
        return settings
    }

    private func showSettings(_ group: String, in settings: XCUIElement) throws {
        try click(settingsTab(group, in: settings))
        XCTAssertTrue(mcpSetting(in: settings).waitForNonExistence(timeout: 5), "Only the \(group) pane should be exposed")
        assertSettingsControlsNamed(in: settings)
        if group == "Server" {
            let pairing = settings.secureTextFields["settings.pairingCode"]
            try ready(pairing)
            XCTAssertEqual(pairing.label, "Pairing Code or Link")
        }
    }

    private func openAutomationSettings(in settings: XCUIElement) throws -> XCUIElement {
        try click(settingsTab("Automation", in: settings))
        let mcp = mcpSetting(in: settings)
        try ready(mcp)
        XCTAssertEqual(String(describing: mcp.value ?? ""), "0", "MCP must remain off")
        return mcp
    }

    private func settingsTab(_ name: String, in settings: XCUIElement) -> XCUIElement {
        settings.toolbars.descendants(matching: .any).matching(identifier: name).firstMatch
    }

    private func mcpSetting(in settings: XCUIElement) -> XCUIElement {
        settings.descendants(matching: .any).matching(NSPredicate(
            format: "label == %@ OR title == %@", "Enable MCP Server", "Enable MCP Server")).firstMatch
    }

    private func assertEpisodeTableLayout(inPlaylist: Bool = false, inPodcast: Bool = false,
                                          file: StaticString = #filePath, line: UInt = #line) throws {
        let titleColumn = inPlaylist ? "Entry" : "Episode"
        let metadataColumn = inPlaylist ? "Position" : "Published"
        let heading = episodeList.buttons[titleColumn].firstMatch
        try ready(heading, file: file, line: line)
        XCTAssertGreaterThanOrEqual(heading.frame.width, 120, "\(titleColumn) header must remain readable", file: file, line: line)
        let row = try episodeRows.firstMatch.snapshot()
        let cells = row.children.filter { $0.elementType == .cell }
        let titleCell = try XCTUnwrap(cells.first, file: file, line: line)
        let content = descendants(titleCell)
        let buttons = content.filter { $0.elementType == .button }
        let podcastLinks = buttons.filter { $0.label.hasPrefix("Open ") && $0.label.hasSuffix(" in Subscriptions") }
        XCTAssertEqual(podcastLinks.count, inPodcast ? 0 : 1, "Only the Podcast page omits the Podcast link", file: file, line: line)
        XCTAssertEqual(buttons.count - podcastLinks.count, inPlaylist ? 1 : 2, "Check all \(titleColumn) row actions", file: file, line: line)
        // Playlist rows put their ordinal before the title.
        let title = try XCTUnwrap(content.filter { $0.elementType == .staticText }.dropFirst(inPlaylist ? 1 : 0).first,
                                  file: file, line: line)
        // The title can truncate inside its column; measure the cell separately.
        XCTAssertGreaterThanOrEqual(titleCell.frame.width, 180, "The \(titleColumn) column must keep room for titles", file: file, line: line)
        XCTAssertGreaterThanOrEqual(title.frame.width, 80, "Episode title text must remain readable", file: file, line: line)
        for button in buttons {
            XCTAssertFalse(button.frame.intersects(title.frame), "Row control overlaps the Episode title", file: file, line: line)
        }
        // Published or Position can give way at narrow widths. If shown, test its actual text
        // frames; also reject overlaps with any other metadata that remains visible.
        let metadata = cells.dropFirst().flatMap { descendants($0) }.filter { $0.elementType == .staticText }
        if episodeList.buttons[metadataColumn].firstMatch.exists {
            XCTAssertFalse(metadata.isEmpty, "A shown \(metadataColumn) column must expose its text", file: file, line: line)
        } else {
            XCTAssertEqual(cells.count, 1, "At the narrowest size metadata gives way to \(titleColumn)", file: file, line: line)
        }
        for button in buttons {
            XCTAssertGreaterThanOrEqual(button.frame.minX, titleCell.frame.minX, file: file, line: line)
            XCTAssertLessThanOrEqual(button.frame.maxX, titleCell.frame.maxX, "Row control must fit inside \(titleColumn)", file: file, line: line)
            for text in metadata {
                XCTAssertFalse(button.frame.intersects(text.frame), "Row control overlaps \(metadataColumn) or other metadata", file: file, line: line)
            }
        }
    }

    private func descendants(_ node: XCUIElementSnapshot) -> [XCUIElementSnapshot] {
        [node] + node.children.flatMap { descendants($0) }
    }

    /// Standard pointer input: drag the window's bottom-right corner past its minimum size,
    /// so AppKit clamps it to the minimum. Edges are tried if the corner misses the resize area.
    private func shrinkToMinimumSize(_ window: XCUIElement, file: StaticString = #filePath, line: UInt = #line) throws {
        let start = window.frame
        let origin = window.coordinate(withNormalizedOffset: .zero)
        let attempts: [(CGVector, CGVector)] = [
            (CGVector(dx: 1, dy: 1), CGVector(dx: -1, dy: -1)),
            (CGVector(dx: 1, dy: 1), CGVector(dx: 2, dy: 2)),
        ]
        for (anchor, offset) in attempts where window.frame.width > start.width - 100 {
            let corner = window.coordinate(withNormalizedOffset: anchor).withOffset(offset)
            corner.click(forDuration: 0.3, thenDragTo: origin.withOffset(CGVector(dx: 200, dy: 150)))
        }
        if window.frame.width > start.width - 100 {
            window.coordinate(withNormalizedOffset: CGVector(dx: 1, dy: 0.5)).withOffset(CGVector(dx: 2, dy: 0))
                .click(forDuration: 0.3, thenDragTo: origin.withOffset(CGVector(dx: 200, dy: start.height / 2)))
            window.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 1)).withOffset(CGVector(dx: 0, dy: 2))
                .click(forDuration: 0.3, thenDragTo: origin.withOffset(CGVector(dx: window.frame.width / 2, dy: 150)))
        }
        let shrunk = window.frame
        XCTAssertLessThan(shrunk.width, start.width - 100, "The window must resize to its minimum width", file: file, line: line)
        XCTAssertLessThan(shrunk.height, start.height - 100, "The window must resize to its minimum height", file: file, line: line)
        XCTAssertGreaterThanOrEqual(shrunk.width, 760, "The window must not shrink below its minimum width", file: file, line: line)
        XCTAssertGreaterThanOrEqual(shrunk.height, 500, "The window must not shrink below its minimum height", file: file, line: line)
    }

    private func ready(_ element: XCUIElement, timeout: TimeInterval = 15,
                       file: StaticString = #filePath, line: UInt = #line) throws {
        XCTAssertTrue(element.waitForExistence(timeout: timeout), "Missing \(element)", file: file, line: line)
    }

    private func click(_ element: XCUIElement, file: StaticString = #filePath, line: UInt = #line) throws {
        try ready(element, file: file, line: line)
        XCTAssertTrue(element.isEnabled, "Disabled \(element)", file: file, line: line)
        element.click()
    }

    private func assertPodcastWindowBounds(file: StaticString = #filePath, line: UInt = #line) throws {
        let firstHeader = library.outlines["Sidebar"].staticTexts["Views"]
        let play = library.buttons["Play"]
        for control in [firstHeader, play] {
            try ready(control, file: file, line: line)
            XCTAssertFalse(control.frame.isEmpty, "Control must have a visible frame", file: file, line: line)
            XCTAssertTrue(library.frame.contains(control.frame), "Podcast page pushed \(control) outside the window", file: file, line: line)
        }
    }

    private func assertExpandedPodcastControls(file: StaticString = #filePath, line: UInt = #line) throws {
        let rule = library.popUpButtons.matching(identifier: "downloadRule.mode").firstMatch
        let count = library.staticTexts.matching(identifier: "podcast.episodeCount").firstMatch
        for control in [rule, count] {
            try ready(control, file: file, line: line)
            XCTAssertTrue(library.frame.contains(control.frame), "Expanded description hid a page control", file: file, line: line)
            XCTAssertTrue(control.isHittable, "Page controls must be visible without scrolling", file: file, line: line)
        }
        for scroll in library.scrollViews.allElementsBoundByIndex {
            XCTAssertFalse(scroll.popUpButtons.matching(identifier: "downloadRule.mode").firstMatch.exists,
                           "Download Rule must be outside scrolling content", file: file, line: line)
            XCTAssertFalse(scroll.staticTexts.matching(identifier: "podcast.episodeCount").firstMatch.exists,
                           "Episode count must be outside scrolling content", file: file, line: line)
        }
        XCTAssertLessThan(rule.frame.maxY, count.frame.minY, file: file, line: line)
    }

    private struct PodcastTableGeometry {
        let columns: [String: CGRect]
        let rows: [CGRect]
        let viewport: CGRect
        let scrollers: [CGRect]
        var hasScroller: Bool { !scrollers.isEmpty }

        func matchesColumns(of original: Self) -> Bool {
            columns.keys == original.columns.keys && original.columns.allSatisfy { name, frame in
                guard let current = columns[name] else { return false }
                return abs(current.minX - frame.minX) <= 1 && abs(current.width - frame.width) <= 1
            }
        }
    }

    private func assertPodcastColumnsMatch(_ original: PodcastTableGeometry, expectsNoScroller: Bool = false) throws {
        var actual: PodcastTableGeometry?
        let stable = XCTNSPredicateExpectation(predicate: NSPredicate { [self] _, _ in
            guard let window = try? library.snapshot(), let table = podcastTableGeometry(in: window) else { return false }
            actual = table
            guard table.matchesColumns(of: original) else { return false }
            guard expectsNoScroller else { return true }
            return !table.hasScroller && abs(table.viewport.minY - original.viewport.minY) <= 1
                && abs(table.viewport.height - original.viewport.height) <= 1
        }, object: nil)
        XCTAssertEqual(XCTWaiter.wait(for: [stable], timeout: 3), .completed,
                       "Description changes must preserve column positions and widths. Before: \(original). After: \(String(describing: actual)).")
    }

    private func podcastTableGeometry(in window: XCUIElementSnapshot) -> PodcastTableGeometry? {
        guard let scroll = descendants(window).first(where: { node in
            node.elementType == .scrollView && node.children.contains { $0.label == "Podcast Episodes, resizable columns" }
        }), let table = scroll.children.first(where: { $0.label == "Podcast Episodes, resizable columns" }) else { return nil }
        let headings = ["Episode", "Published", "Length", "State"]
        let children = descendants(table)
        var frames: [String: CGRect] = [:]
        for button in children where button.elementType == .button && headings.contains(button.title) {
            frames[button.title] = button.frame
        }
        let rows = children.filter { [.outlineRow, .tableRow].contains($0.elementType) }.map(\.frame)
        let scrollers = scroll.children.filter { $0.elementType == .scrollBar && !$0.frame.isEmpty }.map(\.frame)
        return PodcastTableGeometry(columns: frames, rows: rows, viewport: scroll.frame, scrollers: scrollers)
    }

    private struct PlaylistHeaderFrames {
        var play: CGRect
        var section: CGRect
        var inspector: CGRect
    }

    private var playlistHeaderFrames: PlaylistHeaderFrames {
        let section = library.toolbars.descendants(matching: .any).matching(identifier: "playlist.section").firstMatch
        return PlaylistHeaderFrames(play: playlistPlayButton.frame, section: section.frame, inspector: inspectorButton.frame)
    }

    private func assertPlaylistHeader(_ expected: PlaylistHeaderFrames,
                                      file: StaticString = #filePath, line: UInt = #line) {
        let actual = playlistHeaderFrames
        let actualPlay = actual.play
        let actualSection = actual.section
        let toolbar = library.toolbars.firstMatch
        XCTAssertTrue(toolbar.frame.contains(actualSection), "The section switcher must be in the toolbar", file: file, line: line)
        XCTAssertTrue(toolbar.frame.contains(actualPlay), "The Playlist action must be in the toolbar", file: file, line: line)
        XCTAssertGreaterThan(actualPlay.minX, actualSection.maxX, "Play belongs in trailing actions, outside the switcher", file: file, line: line)
        // Compare positions at the same pane visibility. The open transition
        // is logged separately, and a second selection must leave controls fixed.
        XCTAssertEqual(actualPlay.width, expected.play.width, accuracy: 1, "Playlist action changed form", file: file, line: line)
        XCTAssertEqual(actualPlay.minY, expected.play.minY, accuracy: 1, "Playlist action moved", file: file, line: line)
        XCTAssertEqual(actualPlay.minX, expected.play.minX, accuracy: 1, "Playlist action moved horizontally", file: file, line: line)
        XCTAssertEqual(actualSection.minX, expected.section.minX, accuracy: 1, "Section control moved horizontally", file: file, line: line)
        XCTAssertEqual(actualSection.minY, expected.section.minY, accuracy: 1, "Section control moved", file: file, line: line)
        assertInspectorPosition(expected.inspector, file: file, line: line)
        XCTAssertLessThan(abs(actualPlay.midY - actualSection.midY), 8, "Controls must share a row", file: file, line: line)
    }

    private func sidebarItem(_ name: String) -> XCUIElement {
        library.descendants(matching: .any).matching(identifier: "sidebar." + name).firstMatch
    }

    private func navigate(_ name: String) throws {
        try click(sidebarItem(name))
    }

    /// The content list: a Table, or an Outline when its rows can be dragged; never the sidebar.
    private var episodeList: XCUIElement {
        library.descendants(matching: .any).matching(NSPredicate(format: "(elementType == %d OR elementType == %d) AND label != 'Sidebar'",
            XCUIElement.ElementType.table.rawValue, XCUIElement.ElementType.outline.rawValue)).firstMatch
    }
    private var episodeRows: XCUIElementQuery {
        episodeRows(in: episodeList)
    }

    private func episodeRows(in list: XCUIElement) -> XCUIElementQuery {
        list.descendants(matching: .any).matching(NSPredicate(format: "elementType == %d OR elementType == %d",
            XCUIElement.ElementType.tableRow.rawValue, XCUIElement.ElementType.outlineRow.rawValue))
    }

    private var episodeInspector: XCUIElement {
        library.descendants(matching: .any).matching(identifier: "Episode Inspector").firstMatch
    }

    private func firstEpisodePoint() throws -> XCUICoordinate {
        let list = episodeList
        try ready(episodeRows.firstMatch)
        let listFrame = list.frame
        var visibleTop = listFrame.minY
        for title in ["Episode", "Entry"] {
            let header = list.buttons[title].firstMatch
            if header.exists { visibleTop = max(visibleTop, header.frame.maxY) }
        }
        // When the list is partly scrolled, click the first row with an
        // exposed area below the sticky column headers.
        let point = episodeRows.allElementsBoundByIndex.lazy.compactMap { row -> XCUICoordinate? in
            let frame = row.frame
            let top = max(frame.minY, visibleTop)
            let bottom = min(frame.maxY, listFrame.maxY)
            guard bottom - top > 4 else { return nil }
            let y = ((top + bottom) / 2 - frame.minY) / frame.height
            return row.coordinate(withNormalizedOffset: CGVector(dx: 0.08, dy: y))
        }.first
        return try XCTUnwrap(point, "No Episode row has an exposed area below the column headers")
    }

    private func selectFirstEpisode() throws {
        try firstEpisodePoint().click()
        try ready(button("Add to a Playlist"))
    }

    private func segment(_ name: String) throws {
        // macOS 27 exposes segmented pickers as radio groups.
        try click(playlistSection(name))
    }

    private var inspectorButton: XCUIElement {
        library.toolbars.buttons.matching(identifier: "library.inspector").firstMatch
    }
    private var sidebarButton: XCUIElement {
        library.toolbars.buttons.matching(identifier: "library.sidebar").firstMatch
    }

    private func assertClearSearchTarget(windowWidth: CGFloat) throws {
        XCTAssertEqual(library.frame.width, windowWidth, accuracy: 1)
        let field = librarySearchField
        let scope = field.label
        try focusListSearch()
        app.typeText("rice")
        assertSearchValue(field, "rice", "The toolbar must leave room for the query")
        XCTAssertEqual(field.label, scope, "The field must retain its scope")
        XCTAssertGreaterThanOrEqual(field.frame.width, 40)
        let clear = library.toolbars.buttons.matching(identifier: "library.clearSearch").firstMatch
        try ready(clear)
        XCTAssertEqual(clear.label, "Clear Search")
        XCTAssertGreaterThanOrEqual(clear.frame.width, 20)
        XCTAssertGreaterThanOrEqual(clear.frame.height, 20)
        XCTAssertLessThanOrEqual(field.frame.maxX, clear.frame.minX)
        XCTAssertTrue(library.frame.contains(clear.frame))
        try click(clear)
        assertKeyboardFocus(field)
        XCTAssertTrue(clear.waitForNonExistence(timeout: 5))
    }

    private func hideInspector() throws {
        try ready(inspectorButton)
        if inspectorButton.label == "Hide Inspector" { try click(inspectorButton) }
        XCTAssertTrue(episodeInspector.waitForNonExistence(timeout: 5))
    }
    private func showSidebar() throws {
        app.typeKey("s", modifierFlags: [.command, .control])
        try ready(library.outlines["Sidebar"])
    }
    private func assertInspectorPosition(_ original: CGRect, file: StaticString = #filePath, line: UInt = #line) {
        let actual = inspectorButton.frame
        XCTAssertEqual(actual.minX, original.minX, accuracy: 1, "Selection moved the Inspector toggle", file: file, line: line)
        XCTAssertEqual(actual.minY, original.minY, accuracy: 1, file: file, line: line)
        let selectionActions = library.toolbars.buttons["Add to a Playlist"].firstMatch
        XCTAssertLessThan(selectionActions.frame.maxX, actual.minX, "Inspector must follow selection commands", file: file, line: line)
        let search = librarySearchField
        if search.exists && search.isHittable {
            XCTAssertLessThan(search.frame.maxX, actual.minX, "Inspector must follow Search", file: file, line: line)
        }
    }

    private var playlistPlayButton: XCUIElement { library.toolbars.buttons.matching(identifier: "toolbar.play").firstMatch }

    private func assertPlaylistToolbarActions(hasSelection: Bool) throws {
        XCTAssertEqual(playlistPlayButton.label, hasSelection ? "Play Now" : "Play This Playlist")
        XCTAssertTrue(playlistPlayButton.isEnabled)
        let toolbar = library.toolbars.firstMatch
        let add = toolbar.buttons.matching(identifier: "toolbar.add").firstMatch
        try ready(add)
        XCTAssertEqual(add.label, "Add to a Playlist")
        XCTAssertEqual(add.isEnabled, hasSelection)
        // macOS may expose the native menu as “More” with the command name in its title.
        let menus = toolbar.descendants(matching: .any).matching(NSPredicate(
            format: "elementType IN %@", [XCUIElement.ElementType.menuButton.rawValue, XCUIElement.ElementType.popUpButton.rawValue,
                                          XCUIElement.ElementType.button.rawValue]))
        let more = menus.matching(identifier: "toolbar.more").firstMatch
        try ready(more)
        XCTAssertTrue([more.label, more.title].contains { ["More Episode Actions", "Episode Actions"].contains($0) })
        XCTAssertEqual(more.isEnabled, hasSelection)
        XCTAssertEqual(toolbar.buttons.matching(identifier: "playlist.settings").firstMatch.label, "Playlist Settings…")
    }

    private func playlistSection(_ name: String) -> XCUIElement {
        library.toolbars.descendants(matching: .any).matching(NSPredicate(
            format: "(elementType == %d OR elementType == %d) AND label == %@",
            XCUIElement.ElementType.radioButton.rawValue, XCUIElement.ElementType.button.rawValue, name)).firstMatch
    }

    /// Sheet headings and button titles are matched case-insensitively by prefix, so title-case
    /// and trailing-ellipsis changes in the app don't break the tour.
    private func sheet(_ heading: String) throws {
        try ready(library.sheets.firstMatch)
        try ready(library.sheets.firstMatch.descendants(matching: .any).matching(NSPredicate(
            format: "label CONTAINS[c] %@ OR value CONTAINS[c] %@ OR title CONTAINS[c] %@", heading, heading, heading)).firstMatch)
        assertNoHistoryButtons(in: library.sheets.firstMatch)
    }

    private func assertNoHistoryButtons(in root: XCUIElement) {
        XCTAssertEqual(root.buttons.matching(NSPredicate(format: "label BEGINSWITH %@ OR label BEGINSWITH %@", "Undo", "Redo")).count, 0,
                       "Sheets and auxiliary windows must show status and errors without app-wide history buttons")
    }

    /// Any element showing the text, whether SwiftUI exposes it as label, value or title.
    private func text(_ string: String, in root: XCUIElement? = nil) -> XCUIElement {
        (root ?? library).descendants(matching: .any).matching(NSPredicate(
            format: "label CONTAINS[c] %@ OR value CONTAINS[c] %@ OR title CONTAINS[c] %@", string, string, string)).firstMatch
    }

    private func button(_ title: String, in root: XCUIElement? = nil) -> XCUIElement {
        // Link-styled buttons are exposed as links.
        (root ?? library).descendants(matching: .any).matching(NSPredicate(
            format: "(elementType == %d OR elementType == %d) AND (label BEGINSWITH[c] %@ OR title BEGINSWITH[c] %@)",
            XCUIElement.ElementType.button.rawValue, XCUIElement.ElementType.link.rawValue, title, title)).firstMatch
    }

    private func dismissSheet(_ button: String) throws {
        try click(library.sheets.buttons[button])
        XCTAssertTrue(library.sheets.firstMatch.waitForNonExistence(timeout: 10))
    }

    private func reveal(_ element: XCUIElement, in scroll: XCUIElement, scrollDelta: Double = -180,
                        requireVisibleFrame: Bool = false) throws {
        for attempt in 0...8 {
            if element.exists {
                let frame = element.frame
                // Glass action strips can report isHittable == false although the control is
                // visible. The Inspector regression specifically needs the notes in the viewport.
                if !frame.isEmpty && ((!requireVisibleFrame && element.isHittable)
                    || scroll.frame.contains(CGPoint(x: frame.midX, y: frame.midY))) { return }
            }
            if attempt < 8 { scroll.scroll(byDeltaX: 0, deltaY: scrollDelta) }
        }
        XCTFail("Could not reveal \(element)")
    }

    private func capture(_ name: String, in window: XCUIElement? = nil, expectsSheet: Bool = false) throws {
        let target = window ?? library
        try ready(target)
        if expectsSheet { try ready(target.sheets.firstMatch) }
        XCTContext.runActivity(named: appearance + "/" + name) { _ in
            let screenshot = XCTAttachment(screenshot: target.screenshot())
            screenshot.name = appearance + "--" + name + ".png"
            screenshot.lifetime = .keepAlways
            add(screenshot)
        }
        // Snapshot the window only: never enumerate other apps, the desktop or Apple menu.
        let tree = try target.snapshot()
        attach(treeText(tree), name: appearance + "--" + name + ".txt")
        // Capturing the armed state must not silently turn into a disarmed-state image.
        if name == "20-unsubscribe-armed" {
            XCTAssertTrue(target.buttons["Unsubscribe"].exists,
                          "Pointer or focus left the armed Unsubscribe control")
        }
    }

    private func attach(_ text: String, name: String) {
        let attachment = XCTAttachment(string: text)
        attachment.name = name
        attachment.lifetime = .keepAlways
        add(attachment)
    }

    private func treeText(_ node: any XCUIElementSnapshot, depth: Int = 0, menus: Bool = false) -> String {
        if menus && ["Services", "Apple", "\u{f8ff}"].contains(node.title.isEmpty ? node.label : node.title) { return "" }
        func quote(_ value: String) -> String {
            String(data: try! JSONSerialization.data(withJSONObject: [value]), encoding: .utf8)!
                .dropFirst().dropLast().description
        }
        let role = roleName(node.elementType)
        var line = String(repeating: "  ", count: depth) + "role=\(role)(\(node.elementType.rawValue))"
        line += " subrole=unavailable label=\(quote(node.label)) title=\(quote(node.title))"
        line += " value=\(quote(node.value.map { String(describing: $0) } ?? "")) identifier=\(quote(node.identifier))"
        line += " enabled=\(node.isEnabled) selected=\(node.isSelected) frame=\(node.frame)"
        if menus { line += " keyboardShortcut=unavailable" }
        return line + "\n" + node.children.map { treeText($0, depth: depth + 1, menus: menus) }.joined()
    }

    private func roleName(_ type: XCUIElement.ElementType) -> String {
        switch type {
        case .application: "application"
        case .window: "window"
        case .sheet: "sheet"
        case .dialog: "dialog"
        case .alert: "alert"
        case .group: "group"
        case .button: "button"
        case .radioButton: "radioButton"
        case .checkBox: "checkBox"
        case .popUpButton: "popUpButton"
        case .comboBox: "comboBox"
        case .menuButton: "menuButton"
        case .menu: "menu"
        case .menuItem: "menuItem"
        case .menuBar: "menuBar"
        case .menuBarItem: "menuBarItem"
        case .toolbar: "toolbar"
        case .table: "table"
        case .tableRow: "tableRow"
        case .tableColumn: "tableColumn"
        case .outline: "outline"
        case .outlineRow: "outlineRow"
        case .cell: "cell"
        case .tab: "tab"
        case .tabGroup: "tabGroup"
        case .segmentedControl: "segmentedControl"
        case .scrollView: "scrollView"
        case .scrollBar: "scrollBar"
        case .staticText: "staticText"
        case .textField: "textField"
        case .textView: "textView"
        case .searchField: "searchField"
        case .image: "image"
        case .slider: "slider"
        case .splitGroup: "splitGroup"
        case .splitter: "splitter"
        case .disclosureTriangle: "disclosureTriangle"
        case .progressIndicator: "progressIndicator"
        case .link: "link"
        case .other: "other"
        default: "XCUIElementType"
        }
    }

    private func menuCommand(_ menu: String, _ command: String, until result: XCUIElement? = nil,
                             requiringFocus: Bool = false, retryFocus: XCUIElement? = nil, waitForEnabled: Bool = false,
                             file: StaticString = #filePath, line: UInt = #line) throws {
        let menuItem = app.menuBars.menuBarItems[menu]
        let action = menuItem.menuItems.matching(NSPredicate(format: "title == %@ OR label == %@", command, command)).firstMatch
        guard menuItem.waitForExistence(timeout: 15) else {
            captureMenuFailure(menu, command, attempts: ["The menu bar item was unavailable"])
            XCTFail("Missing \(menu) menu. See the menu-failure attachments.", file: file, line: line)
            return
        }
        var clicked = false
        var attempts: [String] = []
        for attempt in 1...3 {
            menuItem.click()
            if menu == "View" {
                // AppKit can remove the tab and full-screen commands as the
                // pointer leaves the menu bar, shifting the Inspector row.
                // Enter the dropdown before reading the click coordinates.
                menuItem.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 1))
                    .withOffset(CGVector(dx: 0, dy: 12)).hover()
            }
            if waitForEnabled {
                // The transport control and menu can reflect the same playback change at different times.
                _ = action.wait(for: \.isEnabled, toEqual: true, timeout: 5)
            }
            if waitForEnabled || action.waitForExistence(timeout: 3), let snapshot = try? menuItem.snapshot() {
                let items = descendants(snapshot).filter { $0.elementType == .menuItem }
                attempts.append("Attempt \(attempt)\n" + menuItemDetails(items))
                if let item = items.first(where: { ($0.title == command || $0.label == command) && $0.isEnabled && !$0.frame.isEmpty }) {
                    let menuFrame = snapshot.frame
                    let frame = item.frame
                    if let target = menuRowCoordinate(menuItem, menu: menuFrame, row: frame) {
                        target.click()
                        clicked = true
                        guard let result else { return }
                        // Reopening an existing utility panel must give its field focus.
                        let reached = requiringFocus ? waitForKeyboardFocus(result) : result.waitForExistence(timeout: 5)
                        if reached { return }
                    } else {
                        attempts.append("No direct pointer path in \(menuFrame) to \(frame)")
                    }
                }
            } else {
                attempts.append("Attempt \(attempt): command or menu snapshot unavailable")
            }
            if attempt < 3 {
                if let retryFocus {
                    // Clicking inside a sheet closes the menu without sending Escape to the sheet.
                    retryFocus.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5)).click()
                } else { refocusLibraryAfterMenu() }
            }
        }
        captureMenuFailure(menu, command, attempts: attempts)
        if clicked, let result {
            XCTFail("\(menu) > \(command) did not \(requiringFocus ? "focus" : "show") \(result) after three attempts. See the menu-failure attachments.",
                    file: file, line: line)
        } else {
            XCTFail("\(menu) > \(command) was unavailable after three attempts. See the menu-failure attachments.", file: file, line: line)
        }
    }

    private func menuRowCoordinate(_ item: XCUIElement, menu: CGRect, row: CGRect) -> XCUICoordinate? {
        // Stay within the originating menu-bar item on the way down. Moving
        // diagonally toward the row's centre can open the neighbouring menu.
        let left = max(menu.minX, row.minX + 4)
        let right = min(menu.maxX, row.maxX - 4)
        guard !menu.isEmpty, !row.isEmpty, left.isFinite, right.isFinite,
              left < right, row.midY.isFinite else { return nil }
        return item.coordinate(withNormalizedOffset: .zero)
            .withOffset(CGVector(dx: (left + right) / 2 - menu.minX, dy: row.midY - menu.minY))
    }

    private func menuItemDetails(_ items: [XCUIElementSnapshot]) -> String {
        items.map { item in
            let title = item.title.isEmpty ? item.label : item.title
            return "\(title) · enabled=\(item.isEnabled) · \(item.frame)"
        }.joined(separator: "\n")
    }

    private func captureMenuFailure(_ menu: String, _ command: String, attempts: [String]) {
        let prefix = "\(appearance)--menu-failure"
        let screenshot = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
        screenshot.name = "\(prefix)-screen.png"
        screenshot.lifetime = .keepAlways
        add(screenshot)
        // Tab overview replaces the identifier and contents of the Library
        // window. Preserve the visible window tree even in that state.
        let window = library.exists ? library : app.windows.firstMatch
        let tree = window.exists ? window.debugDescription : "No Library window.\n\(app.windows.debugDescription)"
        attach(tree, name: "\(prefix)-library.txt")

        func menuDetails(_ name: String) -> String {
            let item = app.menuBars.menuBarItems[name]
            let items = (try? item.snapshot()).map { descendants($0).filter { $0.elementType == .menuItem } } ?? []
            return items.isEmpty ? "\(name) menu snapshot unavailable" : menuItemDetails(items)
        }
        attach((["\(menu) > \(command)"] + attempts + ["Final Edit menu\n\(menuDetails("Edit"))"]).joined(separator: "\n\n"),
               name: "\(prefix)-items.txt")
        if menu == "View" {
            attach((attempts + ["Final View menu\n\(menuDetails("View"))"]).joined(separator: "\n\n"),
                   name: "\(prefix)-view-items.txt")
        }
    }

    private func refocusLibraryAfterMenu() {
        app.typeKey(.escape, modifierFlags: [])
        app.typeKey(.escape, modifierFlags: [])
        library.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0)).withOffset(CGVector(dx: 0, dy: 8)).click()
    }

    private func captureMenus() throws {
        var capturedMenus = Set<String>()
        var text = "XCUITest public snapshots expose elementType, not AXRole/AXSubrole.\n"
        text += "Keyboard shortcuts are not exposed by XCUIElementAttributes in Xcode 27.2.\n"
        text += "Standard alternative: inspect NSMenuItem.keyEquivalent and keyEquivalentModifierMask in Xcode's LLDB debugger, or read the visible menus.\n\n"
        // AppKit's first menu is Apple. Never open it or the Services submenu.
        for item in app.menuBars.menuBarItems.allElementsBoundByIndex.dropFirst() {
            guard !["Apple", "\u{f8ff}", "Services"].contains(item.title.isEmpty ? item.label : item.title) else { continue }
            item.click()
            let snapshot = try item.snapshot()
            capturedMenus.insert(snapshot.title.isEmpty ? snapshot.label : snapshot.title)
            assertMenuOrganization(snapshot)
            text += treeText(snapshot, menus: true) + "\n"
            app.typeKey(.escape, modifierFlags: [])
        }
        let expectedMenus: Set<String> = ["PodList", "File", "Edit", "View", "Podcast", "Saved Views", "Episode", "Playlist", "Controls", "Window", "Help"]
        XCTAssertTrue(expectedMenus.isSubset(of: capturedMenus), "Missing menus: \(expectedMenus.subtracting(capturedMenus))")
        attach(text, name: "menus.txt")
    }

    private func assertSettingsControlsNamed(in settings: XCUIElement, file: StaticString = #filePath, line: UInt = #line) {
        let controls = settings.popUpButtons.allElementsBoundByIndex + settings.switches.allElementsBoundByIndex
            + settings.checkBoxes.allElementsBoundByIndex + settings.textFields.allElementsBoundByIndex
            + settings.sliders.allElementsBoundByIndex + settings.secureTextFields.allElementsBoundByIndex
        for control in controls {
            XCTAssertFalse(control.label.isEmpty && control.title.isEmpty,
                           "Every Settings pop-up, switch, checkbox, text field and slider needs an accessible name: \(control.elementType) \(control.identifier)",
                           file: file, line: line)
        }
    }

    private func assertSheetAtBothTextSizes(file: StaticString = #filePath, line: UInt = #line) throws {
        let sheet = library.sheets.firstMatch
        let width = sheet.frame.width
        // One accessibility snapshot per check; querying each field's frame separately
        // took most of the tour's time.
        func fields() throws -> [XCUIElementSnapshot] {
            var found: [XCUIElementSnapshot] = []
            func walk(_ node: XCUIElementSnapshot) {
                if [.textField, .popUpButton, .checkBox, .staticText].contains(node.elementType), !node.frame.isEmpty { found.append(node) }
                node.children.forEach(walk)
            }
            walk(try sheet.snapshot())
            return found
        }
        func assertHorizontalBounds() throws -> CGFloat {
            let snapshot = try fields()
            XCTAssertFalse(snapshot.isEmpty, file: file, line: line)
            for field in snapshot {
                XCTAssertGreaterThanOrEqual(field.frame.minX, sheet.frame.minX, "Clipped label or control: \(field.label)", file: file, line: line)
                XCTAssertLessThanOrEqual(field.frame.maxX, sheet.frame.maxX, "Clipped label or control: \(field.label)", file: file, line: line)
                if field.elementType != .staticText { XCTAssertFalse(field.label.isEmpty, "Every field needs an accessible name", file: file, line: line) }
            }
            return snapshot.filter { $0.elementType == .staticText }.map(\.frame.height).max() ?? 0
        }
        let textHeight = try assertHorizontalBounds()
        // View › Bigger is ⌘+ (menu path checked once in captureMenus); ten steps reach 200%.
        for _ in 0..<10 { app.typeKey("+", modifierFlags: .command) }
        XCTAssertEqual(sheet.frame.width, width, accuracy: 1, "Text Size must not widen the sheet", file: file, line: line)
        XCTAssertGreaterThan(try assertHorizontalBounds(), textHeight * 1.4, "⌘+ must enlarge sheet text", file: file, line: line)
        app.typeKey("0", modifierFlags: .command)
        XCTAssertEqual(sheet.frame.width, width, accuracy: 1, file: file, line: line)
    }

    private func assertSheetCheckboxSpace() throws {
        let checkbox = library.sheets.firstMatch.checkBoxes["Clear on Played"]
        try ready(checkbox)
        // Tab through the native key-view loop, without activating the checkbox
        // with a pointer. Keyboard navigation is enabled for this test app only.
        for _ in 0..<30 {
            if checkbox.value(forKey: "hasKeyboardFocus") as? Bool == true { break }
            app.typeKey(.tab, modifierFlags: [])
        }
        XCTAssertTrue(checkbox.value(forKey: "hasKeyboardFocus") as? Bool == true,
                      "Keyboard navigation must reach the sheet checkbox")
        // macOS reports a checkbox value as a number (0 or 1), not a string.
        let initial = String(describing: try XCTUnwrap(checkbox.value))
        XCTAssertFalse(library.buttons["Pause"].exists, "The current Episode must remain paused")
        app.typeKey(.space, modifierFlags: [])
        let toggled = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in
            checkbox.value.map { String(describing: $0) } != initial
        }, object: nil)
        XCTAssertEqual(XCTWaiter.wait(for: [toggled], timeout: 5), .completed,
                       "Space must toggle the focused checkbox")
        XCTAssertFalse(library.buttons["Pause"].exists, "Checkbox activation must not start playback")
        app.typeKey(.space, modifierFlags: [])
        let restored = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in
            checkbox.value.map { String(describing: $0) } == initial
        }, object: nil)
        XCTAssertEqual(XCTWaiter.wait(for: [restored], timeout: 5), .completed)
        XCTAssertFalse(library.buttons["Pause"].exists, "The tour must keep the Episode paused")
    }

    private func checkViewHeaderSort() throws {
        func sort(_ heading: String, first title: String) throws {
            try click(button(heading, in: episodeList))
            try ready(text(title, in: episodeRows.firstMatch))
            XCTAssertEqual(episodeRows.count, 6)
        }
        try sort("Published", first: "Inflation, explained with sandwiches")
        try sort("Published", first: "Who sets the price of rice?")
        try sort("Length", first: "Inflation, explained with sandwiches")
        try sort("Length", first: "The quiet edge of the solar system")
        try sort("Published", first: "Who sets the price of rice?")
    }

    private func assertUnplayedEpisode() throws {
        let played = episodeInspector.descendants(matching: .any).matching(identifier: "inspector.played").firstMatch
        try ready(played)
        XCTAssertEqual(played.label, "Played")
        XCTAssertFalse(played.isSelected)
        XCTAssertEqual(String(describing: played.value ?? ""), "0")
    }

    private func assertInspectorActionTargets(file: StaticString = #filePath, line: UInt = #line) throws {
        let inspector = episodeInspector
        try ready(button("Add to a Playlist", in: inspector), file: file, line: line)
        // Unlabelled, disabled buttons are the scroll view's own scroller parts.
        let buttons = inspector.buttons.allElementsBoundByIndex.filter { !$0.label.isEmpty }
        XCTAssertFalse(buttons.isEmpty, "Inspector actions must be exposed", file: file, line: line)
        for button in buttons {
            XCTAssertGreaterThanOrEqual(button.frame.width, 20, "\(button.label) is too narrow", file: file, line: line)
            XCTAssertGreaterThanOrEqual(button.frame.height, 20, "\(button.label) is too short", file: file, line: line)
        }
    }

    private func assertKeyboardFocus(_ element: XCUIElement, file: StaticString = #filePath, line: UInt = #line) {
        XCTAssertTrue(waitForKeyboardFocus(element),
                      "The search field must receive keyboard focus", file: file, line: line)
    }

    private func waitForKeyboardFocus(_ element: XCUIElement) -> Bool {
        let focused = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in
            element.exists && element.value(forKey: "hasKeyboardFocus") as? Bool == true
        }, object: nil)
        return XCTWaiter.wait(for: [focused], timeout: 5) == .completed
    }

    private func assertMenuOrganization(_ menu: any XCUIElementSnapshot) {
        let name = menu.title.isEmpty ? menu.label : menu.title
        func titles(_ node: any XCUIElementSnapshot) -> [String] {
            guard !["Apple", "\u{f8ff}", "Services"].contains(node.title) else { return [] }
            let own = node.elementType == .menuItem ? [node.title.isEmpty ? node.label : node.title] : []
            return own + node.children.flatMap { titles($0) }
        }
        let items = Set(titles(menu))
        if name == "View" {
            let inspectorItems = titles(menu).filter { $0 == "Show Inspector" || $0 == "Hide Inspector" }
            XCTAssertEqual(inspectorItems.count, 1, "View must have one Inspector command")
        }
        let removed: Set<String> = [
            "Current Dialog", "OPML Import", "Done", "Cancel", "Save", "Cancel Rename",
            "Create Playlist", "Create View", "Play Next", "Play Last", "Delete Permanently", "Apply", "Rewind", "Bring Over", "Not Now", "Go",
            "Import", "Choose a File…", "Hide Getting Started", "Resume Playback", "Pause Playback",
            "Show Notes in Window", "Show in Window", "Show Notes", "Search This List"
        ]
        XCTAssertTrue(items.isDisjoint(with: removed), "\(name) includes a sheet button or transient helper: \(items.intersection(removed))")
        let required: [String: Set<String>] = [
            "PodList": ["Settings…", "Connection", "Devices…", "Show Kept Files in Finder", "Check and Connect", "Start on This Mac", "Disconnect", "Bring Library from This Mac…", "Retry Bring Over", "Automation", "Open Shortcuts", "Link podlist Command", "Copy Configuration", "Retry MCP Server"],
            "File": ["New Window", "New View…", "New Playlist…", "Open in New Window", "Add Podcasts…", "Import OPML…", "Export OPML…", "Cancel Import", "Retry Failed Imports", "Show Import Results"],
            "Edit": ["Show Restored Entries", "Show Added Entries", "Search Library", "Clear Search", "Retry Failed Operation"],
            "View": ["Listening Stats", "Show Daily Table"],
            "Podcast": ["Show Subscriptions", "Open Subscription", "Refresh All Feeds", "Refresh Podcast", "Retry Feed Refresh", "Cancel Feed Refresh", "Back to Library", "Search Podcasts", "Mark All Played", "Subscription Settings…", "Edit Download Rules…"],
            "Saved Views": ["Open View", "Show All Views", "Create View from Search…", "Open Created View", "Edit View…", "Rename View…", "Delete View"],
            "Episode": ["Show Episode Details", "Open Podcast in Subscriptions", "Play Now", "Play Now In", "Play Next In", "Play Last In", "Add to a Playlist…", "Download", "Cancel Download", "Retry Download", "Remove Download", "Move Up", "Move Down", "Remove from Playlist", "Retry Selected Episode Drop", "Retry All Failed Episode Drops", "Remove Failed Episode Drops"],
            "Playlist": ["Show Trash", "Open Playlist", "Switch Playlist…", "Entries", "History", "Listening Timeline", "Move Up", "Move Down", "Clear on Played", "Restore", "Delete Permanently…", "Rewind to Here…", "Rename Playlist…", "Delete Playlist"],
            "Controls": ["Increase Speed by 0.25×", "Decrease Speed by 0.25×", "Cycle Speed", "Add 5 Minutes", "Remove 5 Minutes", "Cycle Sleep Timer", "Go to Time…", "Now Playing", "Back to Now Playing", "Playback Speed", "Sleep Timer", "Go to Chapter", "Open Active Playlist", "Retry Playback"],
            "Window": ["Listening Stats"],
            "Help": ["PodList Help", "Getting Started"]
        ]
        XCTAssertTrue(required[name, default: []].isSubset(of: items), "\(name) is missing persistent commands: \(required[name, default: []].subtracting(items))")
        if name == "Window" {
            XCTAssertFalse(items.contains("Now Playing"), "The Window menu lists Library windows")
        }
        if name == "PodList" {
            let configurationItems = titles(menu).filter { ["Settings…", "Connection", "Automation"].contains($0) }
            XCTAssertEqual(configurationItems, ["Settings…", "Connection", "Automation"])
        }
        if ["Playlist", "Podcast", "Saved Views"].contains(name) {
            XCTAssertTrue(items.isDisjoint(with: ["Trash", "Subscriptions", "All Views"]), "Navigation commands need Show verbs")
        }
        if name == "Podcast" {
            XCTAssertTrue(!items.isDisjoint(with: ["Subscribe", "Unsubscribe"]))
        }
        if name == "Controls" {
            XCTAssertEqual(titles(menu).filter { ["Play", "Pause"].contains($0) }.count, 1,
                           "Controls must offer one state-dependent Play/Pause command")
        }
        if name == "Episode" {
            XCTAssertFalse(items.contains("Retry Failed Episode Drop"))
            for title in ["Retry Selected Episode Drop", "Retry All Failed Episode Drops"] {
                let command = descendants(menu).first { ($0.title.isEmpty ? $0.label : $0.title) == title }
                XCTAssertEqual(command?.isEnabled, false, "\(title) must be dimmed when there are no failures")
            }
        }
        if name == "Edit" {
            let ordered = titles(menu)
            if let reveal = ordered.firstIndex(of: "Show Restored Entries"), reveal > 0 {
                XCTAssertTrue(ordered[reveal - 1].hasPrefix("Redo"), "Show Restored Entries belongs next to Undo and Redo")
            }
            let reveal = descendants(menu).first { ($0.title.isEmpty ? $0.label : $0.title) == "Show Restored Entries" }
            XCTAssertEqual(reveal?.isEnabled, false, "The recovery command is dimmed when there are no pending Entries")
        }
        if name == "View" {
            XCTAssertTrue(!items.isDisjoint(with: ["Show Description", "Hide Description"]))
            XCTAssertTrue(items.isDisjoint(with: ["Sort By", "Default Order", "Descending"]))
        }
        let owners = ["Connection": "PodList", "Refresh All Feeds": "Podcast", "Refresh Podcast": "Podcast", "Retry Feed Refresh": "Podcast", "Cancel Feed Refresh": "Podcast", "Add Podcasts…": "File",
                      "Back to Library": "Podcast", "Clear Search": "Edit", "Show Import Results": "File",
                      "Show Restored Entries": "Edit", "Show Added Entries": "Edit", "Open Created View": "Saved Views",
                      "Cancel Import": "File", "Retry Failed Imports": "File", "Retry Failed Operation": "Edit", "Retry Selected Episode Drop": "Episode", "Retry All Failed Episode Drops": "Episode",
                      "Retry Bring Over": "PodList", "Copy Configuration": "PodList", "Retry MCP Server": "PodList", "Retry Playback": "Controls",
                      "Show Description": "View", "Hide Description": "View", "Show Daily Table": "View"]
        for (command, owner) in owners where name != owner {
            XCTAssertFalse(items.contains(command), "\(command) belongs in \(owner), not \(name)")
        }
    }
}

// The cross-client phases run one at a time with the same disposable Library.
// Reuse the tour's native table, sidebar, sheet, player and app launch drivers.
extension PodListUITour {
    private var syncNotebook: String { "The workshop as a notebook" }
    private var syncChair: String { "Repairing a chair, twice" }
    private var syncJoinery: String { "Joinery without screws" }
    private var syncRice: String { "Who sets the price of rice?" }
    private var syncCurrency: String { "When a currency disappears" }
    private var syncLighthouses: String { "Lighthouses and public goods" }
    private var syncControl: URL {
        URL(fileURLWithPath: "/Volumes/My Shared Files/run/cross-sync-control", isDirectory: true)
    }

    func testCrossClientSync() throws {
        let root = URL(fileURLWithPath: try XCTUnwrap(ProcessInfo.processInfo.environment["PODLIST_UI_RUN_DIRECTORY"]))
        let fixture = root.appendingPathComponent("cross-sync")
        let phasePath = fixture.appendingPathComponent("phase")
        guard FileManager.default.fileExists(atPath: phasePath.path) else {
            throw XCTSkip("This test is selected by scripts/cross-client-sync/run.sh.")
        }
        XCTAssertTrue(FileManager.default.fileExists(atPath: root.appendingPathComponent("uitour-vm").path))
        continueAfterFailure = false
        let phase = try String(contentsOf: phasePath, encoding: .utf8)
        let origin = try String(contentsOf: fixture.appendingPathComponent("origin"), encoding: .utf8)
        // Read the server cursor before launch: a relaunched app sends queued edits at once.
        let deliveryStart = ["mac-edit", "offline-flush", "delete-undo", "android-to-mac", "web-to-mac"].contains(phase) ? syncServerCursor(origin) : nil
        try launch(from: root, copy: "cross-sync", style: "Light", origin: origin)
        defer {
            let screenshot = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
            screenshot.name = "cross-sync-\(phase)"
            screenshot.lifetime = .keepAlways
            add(screenshot)
            app.terminate()
        }
        try ready(library, timeout: 60)
        // XCUITest quits the app when the phase ends; edit phases first wait for the server
        // to accept the Mac's edits (cursor rises, then holds) so none are left queued.
        defer { if let deliveryStart { syncAwaitDelivery(origin, after: deliveryStart) } }
        switch phase {
        case "connect":
            try syncNavigate("Subscriptions")
            for name in ["Deep Field", "Market Hours", "Slow Build"] {
                try ready(library.buttons["Open \(name), Subscription"], timeout: 60)
            }
            for name in ["Default", "Commute", "Workshop"] {
                try ready(sidebarItem(name), timeout: 60)
            }
        case "web-check":
            try ready(sidebarItem("Commute Web"), timeout: 60)
            try syncNavigate("Starred")
            try ready(syncEpisodeRow(syncRice), timeout: 60)
            try syncSelectEpisode(syncCurrency)
            try ready(button("Mark Unplayed", in: episodeInspector), timeout: 60)
            try syncWorkshop("Workshop", [syncNotebook, syncChair, syncJoinery])
        case "mac-edit":
            try syncRename("Workshop", to: "Workshop Mac")
            try syncSelectEpisode(syncJoinery)
            try click(button("Star, Not starred", in: episodeInspector))
            try ready(button("Unstar, Starred", in: episodeInspector))
        case "android-check":
            try ready(sidebarItem("Commute Android"), timeout: 60)
            try syncNavigate("Starred")
            try ready(syncEpisodeRow(syncLighthouses), timeout: 60)
        case "offline-edit":
            // The app only notices it's offline when it next syncs; an edit triggers that.
            try syncRename("Workshop Mac", to: "Workshop Offline Mac")
            // FailureFeedback's visible button is "Retry"; "Retry Sync" is only its menu command.
            try ready(library.buttons["Retry"].firstMatch, timeout: 90)
            try syncPlayAndReport()
            try syncSelectEpisode(syncChair)
            try click(button("Add to a Playlist", in: episodeInspector))
            try sheet("to a Playlist")
            // Play from Here made Workshop active, the default target of this fresh chooser.
            let picker = library.sheets.popUpButtons.firstMatch
            try ready(picker)
            XCTAssertTrue(String(describing: picker.value ?? "").contains("Workshop Offline Mac"))
            try dismissSheet("Add")
            try syncWorkshop("Workshop Offline Mac", [syncNotebook, syncJoinery, syncChair])
        case "offline-flush":
            try ready(sidebarItem("Workshop Offline Mac"), timeout: 60)
            // A sync that failed before the relay reopened waits for the 60 s timer; retry it.
            let retry = library.buttons["Retry"].firstMatch
            if retry.waitForExistence(timeout: 10) { retry.click() }
            try ready(text("Synced"), timeout: 120)
        case "offline-check":
            try syncWorkshop("Workshop Offline Mac", [syncJoinery, syncNotebook, syncChair])
            let expected = try String(contentsOf: syncControl.appendingPathComponent("offline-position"), encoding: .utf8)
            let seconds = Int(try XCTUnwrap(Double(expected)))
            let clock = String(format: "%d:%02d", seconds / 60, seconds % 60)
            try ready(syncEpisodeRow(syncNotebook).staticTexts[clock], timeout: 60)
        case "android-to-mac", "web-to-mac":
            let expected = try String(contentsOf: syncControl.appendingPathComponent(phase), encoding: .utf8)
            try syncPlayAndReport(resume: XCTUnwrap(Double(expected)))
        case "finished", "rewound":
            try syncListening(phase)
        case "delete-undo":
            try syncDeleteAndUndo()
        case "subscription-check":
            try syncNavigate("Subscriptions")
            try ready(library.buttons["Open Long listening, Subscription"], timeout: 90)
            for title in ["Long Episode 001", "Long Episode 500"] { try syncSearch(title) }
        case "unsubscribe-check":
            try syncNavigate("Subscriptions")
            try ready(library.buttons["Open Market Hours, Subscription"], timeout: 60)
            XCTAssertTrue(library.buttons["Open Long listening, Subscription"].waitForNonExistence(timeout: 90))
        case "version-check":
            try ready(sidebarItem("Commute Protocol"), timeout: 60)
            try ready(sidebarItem("Workshop Offline Mac"), timeout: 60)
        default:
            XCTFail("Unknown Mac cross-client phase: \(phase)")
        }
    }

    private func syncServerCursor(_ origin: String) -> Int? {
        guard let url = URL(string: "\(origin)/api/sync/pull?since=0") else { return nil }
        var request = URLRequest(url: url, timeoutInterval: 10)
        request.setValue("7", forHTTPHeaderField: "x-podlist-protocol-version")
        let done = DispatchSemaphore(value: 0)
        var cursor: Int?
        URLSession.shared.dataTask(with: request) { data, _, _ in
            if let data, let body = try? JSONSerialization.jsonObject(with: data) as? [String: Any] {
                cursor = (body["cursor"] as? NSNumber)?.intValue
            }
            done.signal()
        }.resume()
        _ = done.wait(timeout: .now() + 12)
        return cursor
    }

    private func syncAwaitDelivery(_ origin: String, after start: Int) {
        let deadline = Date().addingTimeInterval(120)
        var last: Int?
        var steadySince = Date()
        while Date() < deadline {
            if let cursor = syncServerCursor(origin), cursor > start {
                if cursor == last {
                    if Date().timeIntervalSince(steadySince) >= 5 { return }
                } else {
                    last = cursor
                    steadySince = Date()
                }
            }
            Thread.sleep(forTimeInterval: 1)
        }
        XCTFail("The server did not receive this phase's Mac edits within 120 s")
    }

    private func syncWait(_ label: String, timeout: TimeInterval = 30, until: @escaping () -> Bool) {
        let expectation = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in until() }, object: nil)
        XCTAssertEqual(XCTWaiter.wait(for: [expectation], timeout: timeout), .completed, label)
    }

    private func syncNavigate(_ name: String) throws {
        try ready(sidebarItem(name), timeout: 60)
        try navigate(name)
    }

    private func syncEpisodeRow(_ title: String) -> XCUIElement {
        episodeRows.containing(.staticText, identifier: title).firstMatch
    }

    private func syncSearch(_ title: String) throws {
        try syncNavigate("Search")
        try focusListSearch()
        app.typeKey("a", modifierFlags: .command)
        app.typeText(title)
        try ready(syncEpisodeRow(title), timeout: 90)
    }

    private func syncSelectEpisode(_ title: String) throws {
        try syncSearch(title)
        let row = syncEpisodeRow(title)
        row.coordinate(withNormalizedOffset: CGVector(dx: 0.2, dy: 0.5)).click()
        // Wide windows open the Inspector on selection; toggling before it appears would close it.
        if !episodeInspector.waitForExistence(timeout: 5) { try click(inspectorButton) }
        try ready(text(title, in: episodeInspector))
    }

    private func syncSettings(_ name: String) throws -> XCUIElement {
        try syncNavigate(name)
        try click(library.descendants(matching: .any).matching(identifier: "playlist.settings").firstMatch)
        try sheet("Playlist Settings")
        return library.sheets.firstMatch
    }

    private func syncRename(_ old: String, to name: String) throws {
        let panel = try syncSettings(old)
        let field = panel.textFields["Playlist Name"]
        try click(field)
        app.typeKey("a", modifierFlags: .command)
        app.typeText(name)
        try dismissSheet("Save")
        try ready(sidebarItem(name), timeout: 60)
        XCTAssertTrue(sidebarItem(old).waitForNonExistence(timeout: 60))
    }

    private func syncWorkshop(_ name: String, _ titles: [String]) throws {
        try syncNavigate(name)
        syncWait("Workshop has exactly \(titles.joined(separator: ", "))", timeout: 60) {
            let rows = self.episodeRows.allElementsBoundByIndex
            return rows.count == titles.count && zip(rows, titles).allSatisfy { row, title in
                row.staticTexts[title].exists
            }
        }
    }

    private func syncOpenPlayer() throws -> XCUIElement {
        try openNowPlaying()
        return playerBar
    }

    private func syncSeconds(_ slider: XCUIElement) -> Double? {
        guard slider.exists, let value = slider.value else { return nil }
        let string = String(describing: value)
        if let seconds = Double(string) { return seconds }
        let parts = string.split(separator: ":")
        let time = parts.compactMap { Double($0) }
        guard (2...3).contains(parts.count), time.count == parts.count else { return nil }
        return time.reduce(0) { $0 * 60 + $1 }
    }

    private func syncListening(_ phase: String) throws {
        struct Expected: Decodable {
            let seconds: Double
            let days: [String]
            let position: Double
        }
        let expected = try JSONDecoder().decode(Expected.self, from: Data(contentsOf: syncControl.appendingPathComponent(phase)))
        try syncNavigate("Workshop Offline Mac")
        try segment("History")
        if phase == "finished" {
            try ready(syncEpisodeRow(syncNotebook), timeout: 60)
        } else {
            try ready(text("No History"), timeout: 60)
            try segment("Entries")
            let seconds = Int(expected.position)
            let clock = String(format: "%d:%02d", seconds / 60, seconds % 60)
            try ready(syncEpisodeRow(syncNotebook).staticTexts[clock], timeout: 60)
        }
        let stats = app.windows["Listening Stats"]
        try menuCommand("Window", "Listening Stats", until: stats)
        try ready(text("All time", in: stats))
        let seconds = Int(expected.seconds.rounded())
        let duration = expected.seconds < 60
            ? String(format: "%g second", (expected.seconds * 10).rounded() / 10)
            : String(format: "%d:%02d", seconds / 60, seconds % 60)
        let finished = phase == "finished" ? "1 Episode finished" : "0 Episodes finished"
        try ready(text(duration, in: stats))
        try ready(text(finished, in: stats))
        // Day keys belong to the recording devices. Evaluate the streak in the VM's local calendar.
        let calendar = Calendar.current
        let date = Date()
        let formatter = DateFormatter()
        formatter.locale = Locale(identifier: "en_US_POSIX")
        formatter.dateFormat = "yyyy-MM-dd"
        let heard = (0...(expected.days.count + 1)).map { offset in
            expected.days.contains(formatter.string(from: calendar.date(byAdding: .day, value: -offset, to: date)!))
        }
        let streak = heard.dropFirst(heard[0] ? 0 : 1).prefix(while: { $0 }).count
        try ready(text("Listening Streak: \(streak) day", in: stats))
        try click(stats.buttons["_XCUI:CloseWindow"])
    }

    private func syncPlayAndReport(resume: Double? = nil) throws {
        try syncNavigate("Workshop Offline Mac")
        if let resume {
            let clock = String(format: "%d:%02d", Int(resume) / 60, Int(resume) % 60)
            try ready(syncEpisodeRow(syncNotebook).staticTexts[clock], timeout: 60)
        }
        try click(library.buttons["Play from Here: \(syncNotebook)"])
        let player = try syncOpenPlayer()
        try ready(text(syncNotebook, in: player))
        let position = player.sliders["Position"]
        let expected = resume ?? 0
        syncWait("Notebook resumes from \(expected)", timeout: 60) {
            (self.syncSeconds(position) ?? -1) >= max(0, expected - 1)
        }
        let start = try XCTUnwrap(syncSeconds(position))
        XCTAssertLessThan(start, expected + 12)
        syncWait("Fixture audio advanced", timeout: 60) { (self.syncSeconds(position) ?? 0) >= start + 2 }
        try click(player.buttons["Forward 30 Seconds"])
        syncWait("Mac skipped forward 30 seconds") { (self.syncSeconds(position) ?? 0) >= start + 30 }
        try menuCommand("Controls", "Pause", until: player.buttons["Play"],
                        retryFocus: text(syncNotebook, in: player), waitForEnabled: true)
        library.typeKey(.escape, modifierFlags: [])
        try waitForNowPlayingToClose()
    }

    private func syncDeleteAndUndo() throws {
        let name = "Commute Android"
        let panel = try syncSettings(name)
        try click(panel.buttons["Delete Playlist"])
        try ready(text("“\(name)” is in the Trash.", in: panel))
        try dismissSheet("Close")
        XCTAssertTrue(sidebarItem(name).waitForNonExistence(timeout: 60))
        try syncNavigate("Trash")
        try ready(library.buttons["Restore Playlist \(name)"])
        // The sandboxed runner can't write a checkpoint file; the host waits for the server
        // to show this Delete in the Trash instead.

        let proceed = syncControl.appendingPathComponent("mac-undo").path
        let abort = syncControl.appendingPathComponent("mac-abort").path
        syncWait("Host signalled a peer Restore", timeout: 300) {
            FileManager.default.fileExists(atPath: proceed) || FileManager.default.fileExists(atPath: abort)
        }
        XCTAssertTrue(FileManager.default.fileExists(atPath: proceed), "A peer failed before Restore")
        try ready(sidebarItem(name), timeout: 90)
        XCTAssertTrue(library.buttons["Restore Playlist \(name)"].waitForNonExistence(timeout: 90))

        // Exercise Undo from an actual deletion. The peer Restore already applied
        // the inverse of the first deletion and cleared that Trash item.
        let reopened = try syncSettings(name)
        try click(reopened.buttons["Delete Playlist"])
        try ready(reopened.buttons["Restore Playlist"])
        app.typeKey("z", modifierFlags: .command)
        XCTAssertTrue(reopened.buttons["Save"].wait(for: \.isEnabled, toEqual: true, timeout: 60))
        try ready(sidebarItem(name))
    }
}

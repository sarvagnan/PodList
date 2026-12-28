import XCTest

/// iPad tour: the split view, pointer-free keyboard paths, multi-selection,
/// drag and drop and restoration. Uses the phone tour fixtures (215 Episodes in
/// Science and Design, the All Episodes View, Default and Walk Playlists).
@MainActor final class PadTourTests: XCTestCase {
    private let app = XCUIApplication()

    private func launch(_ mode: String, keepDefaults: Bool = false) {
        continueAfterFailure = false
        app.launchEnvironment["PODLIST_TOUR"] = mode
        if keepDefaults { app.launchEnvironment["PODLIST_TOUR_KEEP_DEFAULTS"] = "1" }
        // In portrait the app starts with the sidebar hidden and asks for a list.
        XCUIDevice.shared.orientation = .landscapeLeft
        app.launch()
        XCTAssertTrue(sidebar("All Episodes").waitForExistence(timeout: 12), app.debugDescription)
    }

    private func capture(_ name: String) {
        let image = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
        image.name = name
        image.lifetime = .keepAlways
        add(image)
        let tree = XCTAttachment(string: app.debugDescription)
        tree.name = name + " accessibility tree"
        tree.lifetime = .keepAlways
        add(tree)
    }

    private func element(_ text: String) -> XCUIElement {
        let item = app.descendants(matching: .any).matching(NSPredicate(format: "label CONTAINS[c] %@", text)).firstMatch
        XCTAssertTrue(item.waitForExistence(timeout: 5), app.debugDescription)
        return item
    }

    private func button(_ text: String) -> XCUIElement {
        let item = app.buttons.matching(NSPredicate(format: "label CONTAINS[c] %@", text)).firstMatch
        XCTAssertTrue(item.waitForExistence(timeout: 5), app.debugDescription)
        return item
    }

    /// Labels are on the elements in a cell. The cell itself has none on iPadOS 27.
    private func sidebar(_ text: String) -> XCUIElement {
        app.collectionViews.firstMatch.cells.containing(NSPredicate(format: "label CONTAINS[c] %@", text)).firstMatch
    }

    /// The sidebar can be hidden, so the list isn't always the second one.
    private var list: XCUIElement { app.collectionViews.matching(NSPredicate(format: "label != 'Sidebar'")).firstMatch }

    private func row(_ text: String) -> XCUIElement {
        let item = list.cells.containing(NSPredicate(format: "label CONTAINS[c] %@", text)).firstMatch
        XCTAssertTrue(item.waitForExistence(timeout: 5), app.debugDescription)
        return item
    }

    /// XCTest attaches a keyboard for each key and presses the key 1 ms later. After an app start without a keyboard,
    /// iPadOS learns the app's shortcuts only about 100 ms after one is attached, so a first Command-Z goes to the
    /// Home Screen instead. Shift attaches a keyboard and does nothing else.
    private func attachKeyboard() { app.typeKey(.shift, modifierFlags: []) }

    override func tearDown() {
        // XCTest tears down on the main thread.
        MainActor.assumeIsolated {
            if XCUIDevice.shared.orientation != .portrait { XCUIDevice.shared.orientation = .portrait }
        }
        super.tearDown()
    }

    func testPodcastPickerKeepsSubscriptionsOutOfTheSidebar() {
        launch("standalone")
        XCTAssertFalse(sidebar("Science").exists)
        XCTAssertFalse(sidebar("Design").exists)
        button("Podcasts").tap()
        let field = app.searchFields.firstMatch
        XCTAssertTrue(field.waitForExistence(timeout: 5), app.debugDescription)
        field.tap()
        field.typeText("sci")
        button("Science").tap()
        XCTAssertTrue(app.navigationBars["Science"].waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertTrue(row("The ice telescope").exists)
    }

    /// Sidebar, list and details show together and keep the selection across rotation.
    func testSidebarListAndDetailsSideBySide() {
        launch("standalone")
        sidebar("All Episodes").tap()
        row("The ice telescope").tap()
        XCTAssertTrue(button("Close Details").exists)
        XCTAssertTrue(sidebar("Walk").exists, "The sidebar stays beside the details at full width")
        capture("Landscape split view")
        XCUIDevice.shared.orientation = .portrait
        XCTAssertTrue(button("Close Details").waitForExistence(timeout: 5))
        XCTAssertTrue(row("The ice telescope").isSelected)
        capture("Portrait keeps the selection")
        button("Close Details").tap()
        XCTAssertTrue(element("No Episode Selected").exists)
    }

    /// Every section and Search are reachable with the keyboard alone.
    func testKeyboardNavigationAndSearch() {
        launch("standalone")
        app.typeKey("2", modifierFlags: .command)
        XCTAssertTrue(app.navigationBars["Default"].waitForExistence(timeout: 5) || app.navigationBars["Walk"].exists,
                      app.debugDescription)
        app.typeKey("1", modifierFlags: .command)
        XCTAssertTrue(app.navigationBars["All Episodes"].waitForExistence(timeout: 5), app.debugDescription)
        app.typeKey("f", modifierFlags: .command)
        let field = app.searchFields.firstMatch
        XCTAssertTrue(field.waitForExistence(timeout: 5))
        app.typeText("Saturn")
        XCTAssertTrue(row("Episode 215").waitForExistence(timeout: 8))
        capture("Command-F searches the Library")
        // Space types into the field instead of toggling playback.
        app.typeText(" rings")
        XCTAssertEqual(field.value as? String, "Saturn rings")
        app.typeKey("3", modifierFlags: .command)
        XCTAssertTrue(app.navigationBars["Science"].waitForExistence(timeout: 5)
                      || app.navigationBars["Design"].waitForExistence(timeout: 1), app.debugDescription)
        app.typeKey("f", modifierFlags: .command)
        XCTAssertEqual(app.searchFields.firstMatch.value as? String, "Saturn rings", "Search keeps its query")
    }

    /// Select adds checkmarks; the bar acts on the whole selection with one Undo step.
    func testTouchSelectionBatchAndUndo() {
        launch("standalone")
        attachKeyboard()
        sidebar("All Episodes").tap()
        button("Select").tap()
        row("The ice telescope").tap()
        row("Episode 2").tap()
        XCTAssertTrue(element("2 Selected").exists)
        XCTAssertTrue(element("2 Episodes Selected").exists, "Details summarise the selection")
        button("Episode Actions").tap()
        app.buttons["Star"].tap()
        XCTAssertTrue(button("Undo Star").waitForExistence(timeout: 5))
        capture("Batch Star")
        app.typeKey("z", modifierFlags: .command)
        XCTAssertTrue(button("Redo Star").waitForExistence(timeout: 5), "Command-Z undoes the batch")
    }

    /// Dragging a row onto a sidebar Playlist copies it once; a repeat drop adds nothing.
    func testDragEpisodeToPlaylistCopiesOnce() {
        launch("standalone")
        sidebar("All Episodes").tap()
        let walk = sidebar("Walk")
        XCTAssertTrue(walk.waitForExistence(timeout: 5))
        let episode = row("Episode 3")
        episode.press(forDuration: 1.0, thenDragTo: walk)
        sidebar("Walk").tap()
        XCTAssertTrue(row("Episode 3").waitForExistence(timeout: 6))
        capture("Dropped into Walk")
        XCTAssertTrue(button("Undo Add to Walk").waitForExistence(timeout: 5))
        sidebar("All Episodes").tap()
        row("Episode 3").press(forDuration: 1.0, thenDragTo: sidebar("Walk"))
        sidebar("Walk").tap()
        XCTAssertEqual(list.cells.containing(
            NSPredicate(format: "label CONTAINS[c] %@", "Episode 3")).count, 1, "A duplicate drop keeps one Entry")
    }

    /// Secondary click and long press offer the same commands as the toolbar.
    func testContextMenusOfferWindowAndListCommands() {
        launch("standalone")
        sidebar("Walk").press(forDuration: 1.2)
        XCTAssertTrue(button("Playlist Settings").waitForExistence(timeout: 5))
        XCTAssertTrue(button("History and Timeline").exists)
        XCTAssertTrue(button("Open in New Window").exists)
        capture("Playlist context menu")
        app.tap()
        sidebar("All Episodes").tap()
        row("The ice telescope").press(forDuration: 1.2)
        XCTAssertTrue(button("Add to Playlist").waitForExistence(timeout: 5))
        capture("Episode context menu")
    }

    /// A relaunch returns each window to its place.
    func testRelaunchRestoresPlace() {
        // A place belongs to its Device, so the second launch needs the same Library.
        launch("playback")
        sidebar("All Episodes").tap()
        row("Episode 5").tap()
        XCTAssertTrue(button("Close Details").exists)
        // Let the fallback navigation write settle.
        sleep(1)
        XCUIDevice.shared.press(.home)
        sleep(1)
        app.terminate()
        launch("resume", keepDefaults: true)
        XCTAssertTrue(app.navigationBars["All Episodes"].waitForExistence(timeout: 8), app.debugDescription)
        XCTAssertTrue(button("Close Details").waitForExistence(timeout: 8))
        capture("Relaunch restores the list and Episode")
    }

    /// Large text and dark mode keep controls reachable at 44 points.
    func testLargeTextAndDarkMode() {
        app.launchEnvironment["PODLIST_TOUR_APPEARANCE"] = "accessible"
        launch("standalone")
        sidebar("All Episodes").tap()
        XCTAssertTrue(row("The ice telescope").exists)
        capture("Dark large type")
        for name in ["Back 15 Seconds", "Forward 30 Seconds"] {
            let target = button(name)
            XCTAssertGreaterThanOrEqual(target.frame.width, 44, name)
            XCTAssertGreaterThanOrEqual(target.frame.height, 44, name)
        }
    }
}

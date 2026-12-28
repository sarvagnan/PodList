import XCTest

@MainActor final class PhoneTourTests: XCTestCase {
    private let app = XCUIApplication()

    private func launch(_ mode: String) {
        continueAfterFailure = false
        app.launchEnvironment["PODLIST_TOUR"] = mode
        app.launch()
        XCTAssertTrue(app.tabBars.firstMatch.waitForExistence(timeout: 12), app.debugDescription)
    }

    private func capture(_ name: String) {
        guard app.state == .runningForeground else {
            XCTFail("Tour host left the foreground at \(name)")
            return
        }
        // An application-element capture can crop the landscape window to
        // portrait bounds after rotation. Capture the simulator display.
        let screenshot = XCUIDevice.shared.orientation.isLandscape ? XCUIScreen.main.screenshot() : app.screenshot()
        let image = XCTAttachment(screenshot: screenshot)
        image.name = name
        image.lifetime = .keepAlways
        add(image)
        let tree = XCTAttachment(string: app.debugDescription)
        tree.name = name + " accessibility tree"
        tree.lifetime = .keepAlways
        add(tree)
    }

    private func button(_ text: String) -> XCUIElement {
        let item = app.buttons.matching(NSPredicate(format: "label CONTAINS[c] %@", text)).firstMatch
        XCTAssertTrue(item.waitForExistence(timeout: 5), app.debugDescription)
        return item
    }

    private func assertTapTarget(_ target: XCUIElement, file: StaticString = #filePath, line: UInt = #line) {
        XCTAssertGreaterThanOrEqual(target.frame.width, 44, target.label, file: file, line: line)
        XCTAssertGreaterThanOrEqual(target.frame.height, 44, target.label, file: file, line: line)
    }

    func testLandscapeSelectionSurvivesRotation() {
        launch("standalone")
        defer {
            if XCUIDevice.shared.orientation != .portrait { XCUIDevice.shared.orientation = .portrait }
        }
        button("All Episodes").tap()
        XCTAssertTrue(button("The ice telescope, Science").exists)
        XCUIDevice.shared.orientation = .landscapeLeft
        XCTAssertTrue(button("Hide Sidebar").exists)
        capture("Landscape lists")
        button("The ice telescope, Science").tap()
        XCTAssertTrue(button("Show Sidebar").exists)
        capture("Landscape detail")
        XCUIDevice.shared.orientation = .portrait
        XCTAssertTrue(button("Walk, Resume at 5:00").exists)
    }

    func testLargeTextAndDarkMode() {
        app.launchEnvironment["PODLIST_TOUR_APPEARANCE"] = "accessible"
        launch("standalone")
        button("All Episodes").tap()
        XCTAssertTrue(button("The ice telescope, Science").exists)
        capture("Dark large type")
        for name in ["Back 15 Seconds", "Forward 30 Seconds"] {
            assertTapTarget(button(name))
        }
    }

    func testSettingsAndDownloads() {
        launch("server")
        app.tabBars.buttons["Library"].tap()
        button("Settings").tap()
        let groups = ["Playback", "Playlists and Podcasts", "Appearance", "Server", "Automation", "Help"]
        for group in groups { XCTAssertTrue(button(group).waitForExistence(timeout: 5), group) }
        capture("Settings")
        for group in groups {
            button(group).tap()
            XCTAssertTrue(app.navigationBars[group].waitForExistence(timeout: 5), group)
            if group == "Playback" {
                XCTAssertTrue(app.buttons["Before the current Episode"].isSelected)
                XCTAssertTrue(app.buttons["At the top of the Playlist"].exists)
                XCTAssertTrue(app.buttons["Keeps the order"].isSelected)
            }
            capture("Settings " + group)
            app.navigationBars[group].buttons["Settings"].tap()
        }
        button("Playlists and Podcasts").tap()
        XCTAssertTrue(button("New Episode notifications").waitForExistence(timeout: 5))
        button("Downloads").tap()
        button("Storage and Transfers").tap()
        XCTAssertTrue(app.navigationBars["Storage and Transfers"].waitForExistence(timeout: 5), app.debugDescription)
        capture("Storage and Transfers")
    }

    private func openListeningStats() {
        app.tabBars.buttons["Library"].tap()
        button("Settings").tap()
        button("Help").tap()
        button("Listening stats").tap()
        XCTAssertTrue(app.navigationBars["Listening stats"].waitForExistence(timeout: 5))
    }

    func testEmptyListeningStats() {
        launch("standalone")
        openListeningStats()
        XCTAssertTrue(app.staticTexts["No Listening Yet"].waitForExistence(timeout: 5))
        capture("Empty listening stats with saved positions")
    }

    func testListeningStatsExcludeManuallyPlayed() {
        launch("stats")
        openListeningStats()
        let total = "1:30 listened · 1 Episode finished"
        for label in ["This week", "This month", "All time"] {
            XCTAssertTrue(app.staticTexts["\(label), \(total)"].waitForExistence(timeout: 5), app.debugDescription)
        }
        XCTAssertTrue(app.staticTexts["Listening Streak, 1 day"].exists)
        XCTAssertTrue(app.staticTexts["Science, 1:30"].exists)
        capture("Listening totals exclude manual Played")
    }

    func testExportedOPMLKeepsItsName() {
        launch("standalone")
        app.tabBars.buttons["Library"].tap()
        button("Settings").tap()
        button("Playlists and Podcasts").tap()
        button("Import and export (OPML)").tap()
        button("Export OPML").tap()
        // Files draws both sheets in its own process, which takes a while after the simulator starts.
        let save = app.buttons["Save"]
        XCTAssertTrue(save.waitForExistence(timeout: 40), app.debugDescription)
        save.tap()
        // Only if an earlier run left one there.
        let replace = app.buttons["Replace"]
        if replace.waitForExistence(timeout: 2) { replace.tap() }
        XCTAssertTrue(save.waitForNonExistence(timeout: 20))
        // The sheet for saving doesn't show the name, the one for opening does.
        button("Choose OPML File").tap()
        // Files says the name and then the extension: PodList.opml.xml would be "PodList.opml, xml".
        let file = { (kind: String) in self.app.cells.matching(NSPredicate(format: "label BEGINSWITH %@", "PodList.opml, " + kind)).firstMatch }
        XCTAssertTrue(file("opml").waitForExistence(timeout: 40), app.debugDescription)
        XCTAssertFalse(file("xml").exists)
        capture("Exported OPML in Files")
    }

    func testOPMLPreviewAndRetryOnlyFailedFeeds() {
        launch("opml")
        app.tabBars.buttons["Library"].tap()
        XCTAssertFalse(app.buttons["History"].exists)
        XCTAssertFalse(app.buttons["Music"].exists)
        button("Settings").tap()
        button("Playlists and Podcasts").tap()
        button("Import and export (OPML)").tap()
        XCTAssertTrue(app.staticTexts["3 podcasts, 1 already in your Library."].waitForExistence(timeout: 5), app.debugDescription)
        capture("OPML preview with duplicate removed")
        app.buttons["Import"].tap()
        let retry = app.buttons["Retry Failed Imports"]
        XCTAssertTrue(retry.waitForExistence(timeout: 8), app.debugDescription)
        XCTAssertTrue(app.staticTexts["1 added, 1 already in the Library, 1 failed."].exists)
        capture("OPML after one timeout")
        retry.tap()
        XCTAssertTrue(app.staticTexts["2 added, 1 already in the Library, 0 failed."].waitForExistence(timeout: 8), app.debugDescription)
        XCTAssertFalse(retry.exists)
        capture("OPML after retry")
        app.navigationBars["Import and export"].buttons["Playlists and Podcasts"].tap()
        app.navigationBars["Playlists and Podcasts"].buttons["Settings"].tap()
        app.navigationBars["Settings"].buttons["Done"].tap()
        XCTAssertTrue(app.buttons["Music"].waitForExistence(timeout: 5))
        for title in ["History", "Science", "Music", "Design"] {
            XCTAssertEqual(app.buttons.matching(NSPredicate(format: "label == %@", title)).count, 1, title)
        }
    }

    func testActivity() {
        launch("standalone")
        app.tabBars.buttons["Playlists"].tap()
        button("Walk, 1 Entry").tap()
        button("History and Timeline").tap()
        let timeline = app.segmentedControls.buttons["Timeline"]
        XCTAssertTrue(timeline.waitForExistence(timeout: 5))
        timeline.tap()
        XCTAssertTrue(app.navigationBars["Listening Timeline"].waitForExistence(timeout: 5))
        XCTAssertTrue(button("Rewind to Here").exists)
        capture("Playlist activity")
        button("Rewind to Here").tap()
        XCTAssertTrue(app.staticTexts["The ice telescope · 0:45"].waitForExistence(timeout: 5), app.debugDescription)
        capture("Rewind preview")
        button("Cancel").tap()
        XCTAssertFalse(app.buttons["Undo Rewind"].exists)
        button("Rewind to Here").tap()
        app.buttons["Rewind to Here"].tap()
        XCTAssertTrue(button("Undo Rewind").exists)
        button("Done").tap()
        button("Position 0:45").tap()
        XCTAssertTrue(button("Walk, Resume at 0:45").exists)
        XCTAssertTrue(button("Default, Resume at 2:00").exists)
        capture("Rewound one Playlist")
    }

    func testEmptyLibrary() {
        launch("empty")
        XCTAssertTrue(button("New this week").exists)
        capture("Starter Views")
        button("Skip").tap()
        XCTAssertFalse(app.buttons["Skip"].exists)
        app.tabBars.buttons["Playlists"].tap()
        XCTAssertTrue(button("Default").exists)
        capture("Protected Default")
    }

    func testBatchUndo() {
        launch("standalone")
        button("All Episodes").tap()
        button("Select").tap()
        button("The ice telescope, Science").tap()
        button("Episode 2, Design").tap()
        button("Episode Actions").tap()
        app.buttons["Star"].tap()
        XCTAssertTrue(button("Undo Star").exists)
        capture("Batch Star")
        button("Undo Star").tap()
        XCTAssertTrue(button("Redo Star").exists)
    }

    func testIncomingEpisodeDoesNotPlay() {
        app.launchEnvironment["PODLIST_TOUR_LINK"] = "podlist://episode/ep215"
        continueAfterFailure = false
        app.launchEnvironment["PODLIST_TOUR"] = "server"
        app.launch()
        XCTAssertTrue(app.navigationBars["Episode"].waitForExistence(timeout: 10), app.debugDescription)
        XCTAssertTrue(app.staticTexts["Episode 215"].waitForExistence(timeout: 5), app.debugDescription)
        capture("Incoming episode beyond page one")
        button("Close").tap()
        XCTAssertTrue(button("Now Playing, The ice telescope").exists)
        XCTAssertTrue(app.buttons["Play"].exists)
    }

    func testSharedLinkCanBeReviewed() {
        app.launchEnvironment["PODLIST_TOUR_SHARED"] = "podlist://episode/ep215"
        launch("server")
        XCTAssertTrue(app.navigationBars["Shared with PodList"].waitForExistence(timeout: 10), app.debugDescription)
        XCTAssertTrue(app.staticTexts["podlist://episode/ep215"].waitForExistence(timeout: 5), app.debugDescription)
        capture("Link from the Share sheet")
        button("Review in This Library").tap()
        XCTAssertTrue(app.staticTexts["Episode 215"].waitForExistence(timeout: 10), app.debugDescription)
    }

    func testEpisodeListAccessibility() throws {
        launch("standalone")
        button("All Episodes").tap()
        XCTAssertTrue(button("The ice telescope, Science").exists)
        XCTAssertTrue(app.staticTexts["215 matching Episodes"].waitForExistence(timeout: 5))
        capture("All Episodes before accessibility audit")
        // The audit measures the pixels where a text is. For one in the row that goes on behind the player, those are
        // the player's.
        let player = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Now Playing'")).firstMatch.frame
        XCTAssertGreaterThan(player.height, 0)
        let covered = app.collectionViews.firstMatch.staticTexts.allElementsBoundByIndex.map(\.frame).filter { $0.maxY > player.minY }
        XCTAssertLessThanOrEqual(covered.count, 4)
        continueAfterFailure = true
        try app.performAccessibilityAudit(for: [.contrast, .hitRegion, .sufficientElementDescription, .textClipped]) { issue in
            let frame = issue.element?.frame
            print("Accessibility issue", issue.compactDescription, issue.element?.description ?? "unlabelled", frame ?? .null)
            return issue.auditType == .contrast && frame.map(covered.contains) == true
        }
    }

    func testLargeLibraryScrolling() {
        launch("large")
        button("All Episodes").tap()
        XCTAssertTrue(button("The ice telescope, Science").exists)
        let list = app.collectionViews.firstMatch
        XCTAssertTrue(list.waitForExistence(timeout: 5))
        let options = XCTMeasureOptions()
        options.iterationCount = 3
        measure(metrics: [XCTClockMetric(), XCTCPUMetric(application: app), XCTMemoryMetric(application: app)],
                options: options) {
            list.swipeUp()
            list.swipeDown()
        }
        XCTAssertTrue(button("The ice telescope, Science").isHittable)
        capture("Ten thousand Episodes")
    }

    func testStandaloneDetails() {
        launch("standalone")
        button("All Episodes").tap()
        button("The ice telescope, Science").tap()
        XCTAssertTrue(button("Default, Resume at 2:00").exists)
        XCTAssertTrue(button("Walk, Resume at 5:00").exists)
        capture("Per-Playlist positions")
    }

    func testViewMembershipFilterAndUndo() {
        launch("standalone")
        button("All Episodes").tap()
        // Editing should be safe immediately, even while the list populates.
        app.navigationBars["All Episodes"].buttons["Edit View"].tap()
        let toggle = app.switches["Not in Any Playlist"].firstMatch
        XCTAssertTrue(toggle.waitForExistence(timeout: 5), app.debugDescription)
        let control = toggle.switches.firstMatch
        (control.exists ? control : toggle).tap()
        XCTAssertTrue(app.staticTexts["213 matching Episodes"].waitForExistence(timeout: 5), app.debugDescription)
        capture("Exclude Episodes in Playlists")
        app.navigationBars["Edit View"].buttons["Close"].tap()
        XCTAssertTrue(button("Episode 3, Science").exists)
        XCTAssertFalse(app.buttons.matching(NSPredicate(format: "label BEGINSWITH %@", "The ice telescope, Science")).firstMatch.exists)
        app.navigationBars["All Episodes"].buttons["Edit View"].tap()
        XCTAssertTrue(toggle.waitForExistence(timeout: 5))
        XCTAssertEqual(toggle.value as? String, "1")
        app.navigationBars["Edit View"].buttons["Undo Edit View"].tap()
        XCTAssertTrue(app.staticTexts["215 matching Episodes"].waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertEqual(toggle.value as? String, "0")
        capture("Undo membership filter")
    }

    func testSearchOpensAnEntirePodcastByName() {
        launch("standalone")
        app.tabBars.buttons["Search"].tap()
        let field = app.searchFields.firstMatch
        XCTAssertTrue(field.waitForExistence(timeout: 5))
        field.tap()
        field.typeText("sci")
        let show = app.buttons["Science"]
        XCTAssertTrue(show.waitForExistence(timeout: 5), app.debugDescription)
        show.tap()
        XCTAssertTrue(app.navigationBars["Science"].waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertTrue(button("The ice telescope, Science").exists)
    }

    func testOfflineSearchAndSave() {
        launch("server")
        app.tabBars.buttons["Search"].tap()
        let field = app.searchFields.firstMatch
        XCTAssertTrue(field.waitForExistence(timeout: 5))
        field.tap()
        field.typeText("Saturn")
        XCTAssertTrue(button("Episode 215").exists)
        capture("Search show notes")
        button("Save as View").tap()
        let name = app.textFields.firstMatch
        XCTAssertTrue(name.waitForExistence(timeout: 5))
        name.tap()
        name.typeText("Planet notes")
        button("Create View").tap()
        XCTAssertTrue(app.navigationBars["Planet notes"].waitForExistence(timeout: 6), app.debugDescription)
        XCTAssertTrue(button("Episode 215").exists)
        capture("Saved View")
    }

    func testSelectionAcrossPagesQueuesOnceAndUndoes() {
        launch("standalone")
        button("All Episodes").tap()
        button("Select").tap()
        button("Episode 3, Science").tap()
        let list = app.collectionViews.firstMatch
        let last = list.buttons.matching(NSPredicate(format: "label BEGINSWITH %@", "Episode 215, Science")).firstMatch
        for _ in 0..<12 {
            if last.exists && last.isHittable { break }
            list.swipeUp(velocity: XCUIGestureVelocity(rawValue: 7400))
        }
        XCTAssertTrue(last.waitForExistence(timeout: 5), app.debugDescription)
        last.tap()
        XCTAssertTrue(app.staticTexts["2 Selected"].waitForExistence(timeout: 5))
        capture("Selection past the first 200 Episodes")
        assertTapTarget(app.buttons["Add to Playlist"])
        assertTapTarget(app.buttons["Episode Actions"])
        app.buttons["Add to Playlist"].tap()
        button("Walk").tap()
        app.buttons["Play Next"].tap()
        XCTAssertTrue(button("Undo Play Next").exists)
        app.tabBars.buttons["Playlists"].tap()
        button("Walk, 3 Entries").tap()
        let third = button("Episode 3, Science")
        let final = button("Episode 215, Science")
        XCTAssertLessThan(third.frame.midY, final.frame.midY)
        XCTAssertEqual(button("Now Playing, The ice telescope").value as? String, "Default, 2:00")
        capture("Playlist after cross-page Play Next")
        button("Undo Play Next").tap()
        XCTAssertTrue(button("Redo Play Next").exists)
        XCTAssertFalse(third.exists)
        XCTAssertFalse(final.exists)
        XCTAssertTrue(button("Resume Here, Position 5:00").exists)
    }

    func testBatchQueueInInactivePlaylist() {
        launch("standalone")
        button("All Episodes").tap()
        button("Select").tap()
        button("Episode 4, Design").tap()
        button("Episode 3, Science").tap()
        let add = app.buttons["Add to Playlist"]
        XCTAssertTrue(add.waitForExistence(timeout: 5), app.debugDescription)
        add.tap()
        XCTAssertTrue(app.staticTexts["2 Episodes in list order"].waitForExistence(timeout: 5))
        button("Walk").tap()
        app.navigationBars["Add to Playlist"].buttons["Cancel"].tap()
        XCTAssertTrue(app.staticTexts["2 Selected"].waitForExistence(timeout: 5))
        add.tap()
        button("Walk").tap()
        XCTAssertFalse(app.buttons["Play Now"].exists)
        app.buttons["Play Next"].tap()
        XCTAssertTrue(button("Undo Play Next").exists)
        app.tabBars.buttons["Playlists"].tap()
        XCTAssertTrue(button("Default, 2 Entries").label.contains("Active"))
        button("Walk, 3 Entries").tap()
        let cursor = button("Resume Here, Position 5:00")
        let third = button("Episode 3, Science")
        let fourth = button("Episode 4, Design")
        XCTAssertLessThan(cursor.frame.midY, third.frame.midY)
        XCTAssertLessThan(third.frame.midY, fourth.frame.midY)
        XCTAssertTrue(app.buttons["Play"].exists)
        capture("Batch Next in inactive Playlist")
        button("Undo Play Next").tap()
        XCTAssertTrue(button("Redo Play Next").exists)
        XCTAssertFalse(third.exists)
        XCTAssertFalse(fourth.exists)
        XCTAssertTrue(cursor.exists)
    }

    func testUnsubscribeDisarmsOnScrollAndNavigation() {
        launch("standalone")
        app.tabBars.buttons["Library"].tap()
        app.buttons["Science"].tap()
        let page = app.navigationBars["Science"]
        let check = page.buttons["Subscribed"]
        let confirm = page.buttons["Unsubscribe"]
        XCTAssertTrue(check.waitForExistence(timeout: 5))
        check.tap()
        XCTAssertTrue(confirm.waitForExistence(timeout: 2))
        app.collectionViews.firstMatch.swipeUp(velocity: .slow)
        XCTAssertTrue(check.waitForExistence(timeout: 1), app.debugDescription)
        check.tap()
        XCTAssertTrue(confirm.waitForExistence(timeout: 2))
        page.buttons["Library"].tap()
        app.buttons["Science"].tap()
        XCTAssertTrue(check.waitForExistence(timeout: 3))
        XCTAssertFalse(confirm.exists)
        XCTAssertFalse(app.buttons["Undo Unsubscribe"].exists)
    }

    func testUnsubscribeKeepsPodcastAndPlaybackThroughUndo() {
        launch("standalone")
        app.tabBars.buttons["Library"].tap()
        app.buttons["Science"].tap()
        let page = app.navigationBars["Science"]
        let check = page.buttons["Subscribed"]
        XCTAssertTrue(check.waitForExistence(timeout: 5), app.debugDescription)
        check.tap()
        let confirm = page.buttons["Unsubscribe"]
        XCTAssertTrue(confirm.waitForExistence(timeout: 2))
        confirm.tap()
        XCTAssertTrue(page.buttons["Subscribe"].waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertTrue(button("The ice telescope, Science").exists)
        let player = button("Now Playing, The ice telescope")
        XCTAssertEqual(player.value as? String, "Default, 2:00")
        XCTAssertTrue(app.buttons["Play"].exists)
        capture("Unsubscribed on the original podcast page")
        button("Undo Unsubscribe").tap()
        XCTAssertTrue(check.waitForExistence(timeout: 5), app.debugDescription)
        XCTAssertTrue(button("Redo Unsubscribe").exists)
        page.buttons["Library"].tap()
        XCTAssertTrue(app.buttons["Science"].waitForExistence(timeout: 5))
        XCTAssertEqual(player.value as? String, "Default, 2:00")
    }

    func testProtectedDefaultAndTrashRestore() {
        launch("standalone")
        app.tabBars.buttons["Playlists"].tap()
        button("Default, 2 Entries").tap()
        button("Playlist Settings").tap()
        XCTAssertTrue(app.staticTexts["The Default Playlist cannot be renamed or deleted."].waitForExistence(timeout: 5))
        XCTAssertFalse(app.textFields["Playlist Name"].exists)
        XCTAssertFalse(app.buttons["Delete Playlist"].exists)
        app.navigationBars["Playlist Settings"].buttons["Cancel"].tap()
        app.navigationBars["Default"].buttons["Playlists"].tap()
        button("Walk, 1 Entry").tap()
        button("Playlist Settings").tap()
        app.buttons["Delete Playlist"].tap()
        button("Move to Trash").tap()
        XCTAssertTrue(button("Undo Delete Playlist").exists)
        XCTAssertFalse(app.navigationBars["Walk"].exists)
        app.navigationBars["Playlists"].buttons["Trash"].tap()
        XCTAssertTrue(app.staticTexts["Walk"].waitForExistence(timeout: 5))
        XCTAssertTrue(app.staticTexts.matching(NSPredicate(format: "label BEGINSWITH 'Expires '")).firstMatch.exists)
        capture("Trashed Playlist with expiry")
        app.buttons["Restore"].tap()
        XCTAssertTrue(app.staticTexts["Trash Is Empty"].waitForExistence(timeout: 5))
        app.navigationBars["Trash"].buttons["Done"].tap()
        button("Walk, 1 Entry").tap()
        XCTAssertTrue(button("Resume Here, Position 5:00").exists)
        XCTAssertTrue(button("Play This").exists)
        capture("Restored inactive Playlist")
    }

    func testNowPlayingQueueAndReturn() {
        launch("standalone")
        button("All Episodes").tap()
        XCTAssertTrue(button("Episode 2, Design").exists)
        let player = app.buttons["Now Playing, The ice telescope"]
        player.tap()
        let drawer = app.navigationBars["Now Playing"]
        XCTAssertTrue(drawer.waitForExistence(timeout: 5))
        capture("Now Playing on opening")
        button("Playback Speed").tap()
        app.buttons["1.5×"].tap()
        XCTAssertTrue(button("Playback Speed, 1.5×").exists)
        button("Sleep Off").tap()
        app.buttons["End of Episode"].tap()
        XCTAssertTrue(button("End of Episode").exists)
        XCTAssertTrue(app.staticTexts["Up Next (1)"].waitForExistence(timeout: 5))
        let actions = button("Entry Actions")
        assertTapTarget(actions)
        assertTapTarget(app.buttons["Episode Details"])
        assertTapTarget(app.buttons["Open Default"])
        assertTapTarget(app.buttons["Chapters"])
        actions.tap()
        app.buttons["Remove from Playlist"].tap()
        XCTAssertTrue(app.staticTexts["End of Playlist"].waitForExistence(timeout: 5))
        XCTAssertTrue(app.staticTexts["Up Next (0)"].exists)
        capture("Empty Up Next")
        button("Undo Remove from Playlist").tap()
        XCTAssertTrue(app.staticTexts["Up Next (1)"].waitForExistence(timeout: 5))
        XCTAssertTrue(button("Entry Actions").exists)
        drawer.buttons["Close"].tap()
        XCTAssertTrue(app.navigationBars["All Episodes"].waitForExistence(timeout: 5))
        XCTAssertEqual(player.value as? String, "Default, 2:00")
        XCTAssertTrue(app.buttons["Play"].exists)
    }

    func testDownloadedChapterNavigationAndSleep() {
        launch("playback")
        let bar = button("Now Playing, The ice telescope")
        bar.tap()
        XCTAssertTrue(app.staticTexts["The detector"].waitForExistence(timeout: 5))
        let next = button("Next Chapter")
        let previous = button("Previous Chapter")
        let controls = app.scrollViews.buttons
        for target in [previous, next, controls["Play"], controls["Back 15 Seconds"], controls["Forward 30 Seconds"],
                       button("Playback Speed"), button("Sleep Off")] {
            assertTapTarget(target)
        }
        next.tap()
        XCTAssertTrue(app.staticTexts["First light"].waitForExistence(timeout: 5))
        XCTAssertFalse(next.isEnabled)
        XCTAssertTrue(app.staticTexts["2:06"].exists)
        previous.tap()
        XCTAssertTrue(app.staticTexts["The detector"].waitForExistence(timeout: 5))
        XCTAssertTrue(app.staticTexts["2:00"].exists)
        button("Sleep Off").tap()
        app.buttons["End of Chapter"].tap()
        XCTAssertTrue(app.buttons["End of Chapter"].waitForExistence(timeout: 5))
        capture("Chapter timer armed while paused")
        controls["Play"].tap()
        XCTAssertTrue(controls["Pause"].waitForExistence(timeout: 5))
        XCTAssertTrue(app.staticTexts["First light"].waitForExistence(timeout: 12))
        XCTAssertTrue(app.buttons["Sleep Off"].waitForExistence(timeout: 5))
        XCTAssertTrue(controls["Play"].waitForExistence(timeout: 5))
        XCTAssertFalse(controls["Pause"].exists)
        capture("Automatic pause at chapter boundary")
        app.navigationBars["Now Playing"].buttons["Close"].tap()
        XCTAssertTrue(app.buttons["Play"].waitForExistence(timeout: 5))
        XCTAssertTrue(["Default, 2:06", "Default, 2:07"].contains(bar.value as? String ?? ""), bar.debugDescription)
    }

    func testOfflinePlaylistSwitchAndRelaunch() {
        launch("playback")
        let bar = app.buttons["Now Playing, The ice telescope"]
        func waitForPosition(_ pattern: String) {
            let predicate = NSPredicate(format: "value MATCHES %@", pattern)
            let ready = XCTNSPredicateExpectation(predicate: predicate, object: bar)
            XCTAssertEqual(XCTWaiter.wait(for: [ready], timeout: 12), .completed, bar.debugDescription)
        }

        waitForPosition("Default, 2:00")
        app.buttons["Play"].tap()
        waitForPosition("Default, 2:[0-5][1-9]")
        app.tabBars.buttons["Playlists"].tap()
        button("Walk, 1 Entry").tap()
        button("Play This").tap()
        waitForPosition("Walk, 5:[0-5][1-9]")
        app.buttons["Forward 30 Seconds"].tap()
        waitForPosition("Walk, 5:[3-5][0-9]")
        app.buttons["Pause"].tap()
        XCTAssertTrue(app.buttons["Play"].waitForExistence(timeout: 5))
        let paused = bar.value as? String
        XCTAssertNotNil(paused)
        capture("Walk paused after seeking offline")

        app.terminate()
        launch("resume")
        XCTAssertTrue(bar.waitForExistence(timeout: 6))
        XCTAssertTrue(app.buttons["Play"].exists)
        XCTAssertEqual(bar.value as? String, paused)
        capture("Cold launch restores paused Walk")
        app.buttons["Play"].tap()
        let advanced = XCTNSPredicateExpectation(predicate: NSPredicate(format: "value != %@", paused ?? ""), object: bar)
        XCTAssertEqual(XCTWaiter.wait(for: [advanced], timeout: 10), .completed)
        app.buttons["Pause"].tap()
        app.tabBars.buttons["Playlists"].tap()
        button("Default, 2 Entries").tap()
        button("Play This").tap()
        waitForPosition("Default, 2:[0-5][1-9]")
        app.buttons["Pause"].tap()
        capture("Default retains its own position")
    }

    func testSingleSelectionPlayLastInNewPlaylist() {
        launch("standalone")
        button("All Episodes").tap()
        button("Select").tap()
        button("The ice telescope, Science").tap()
        app.buttons["Add to Playlist"].tap()
        XCTAssertTrue(app.staticTexts["Already current in this Playlist"].waitForExistence(timeout: 5))
        XCTAssertFalse(app.buttons["Play Last"].exists)
        XCTAssertFalse(app.staticTexts["1 Episodes in list order"].exists)
        button("New Playlist").tap()
        let name = app.textFields["Playlist Name"]
        XCTAssertTrue(name.waitForExistence(timeout: 5))
        name.tap()
        name.typeText("Walk")
        XCTAssertTrue(app.staticTexts["A Playlist named “Walk” already exists."].waitForExistence(timeout: 5))
        XCTAssertFalse(app.buttons["Play Last"].isEnabled)
        name.typeText(" home")
        let last = app.buttons["Play Last"]
        XCTAssertTrue(last.wait(for: \.isEnabled, toEqual: true, timeout: 5))
        last.tap()
        XCTAssertTrue(button("Undo Play Last").exists)
        app.tabBars.buttons["Playlists"].tap()
        XCTAssertTrue(button("Default, 2 Entries").label.contains("Active"))
        XCTAssertTrue(button("Walk home, 1 Entry").exists)
        capture("Play Last creates a separate Playlist")
        button("Undo Play Last").tap()
        XCTAssertTrue(button("Redo Play Last").exists)
        XCTAssertFalse(app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Walk home,'")).firstMatch.exists)
        XCTAssertTrue(button("Walk, 1 Entry").exists)
    }

    func testPlaylistUndo() {
        launch("standalone")
        app.tabBars.buttons["Playlists"].tap()
        button("New Playlist").tap()
        let name = app.textFields.firstMatch
        XCTAssertTrue(name.waitForExistence(timeout: 5))
        name.tap()
        name.typeText("Evening")
        button("Create").tap()
        XCTAssertTrue(app.navigationBars["Evening"].waitForExistence(timeout: 5), app.debugDescription)
        capture("Empty Playlist")
        button("Undo New Playlist").tap()
        XCTAssertTrue(button("New Playlist").exists)
        XCTAssertFalse(app.navigationBars["Evening"].exists)
    }
}

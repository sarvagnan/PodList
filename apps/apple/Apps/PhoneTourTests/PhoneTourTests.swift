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
        let image = XCTAttachment(screenshot: app.screenshot())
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

    func testStandaloneDetails() {
        launch("standalone")
        button("All Episodes").tap()
        button("The ice telescope, Science").tap()
        XCTAssertTrue(button("Default, Resume at 2:00").exists)
        XCTAssertTrue(button("Walk, Resume at 5:00").exists)
        capture("Per-Playlist positions")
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

#if os(macOS)
import Foundation
import Testing
import PodListData
@testable import PodListUI

@MainActor @Test func editFeedbackNoticeExpiresAndDoesNotFollowNavigationOrNewSheets() async throws {
    let db = try await fixtureDatabase()
    let editing = PlaylistEditingModel(database: db, drafts: PlaylistDrafts(scope: UUID().uuidString))
    let window = EditingFeedbackLifetime(currentNotice: editing.feedbackNotice)
    editing.showNotice("Feed refresh cancelled.")
    let notice = try #require(editing.feedbackNotice)
    let beforeExpiry = notice.expiresAt.addingTimeInterval(-0.001)
    #expect(window.message(for: notice, at: beforeExpiry) == "Feed refresh cancelled.")
    #expect(window.message(for: notice, at: notice.expiresAt) == nil)
    #expect(window.message(for: notice, at: notice.expiresAt.addingTimeInterval(60)) == nil)

    // Navigation changes the window row's identity; a new sheet also creates its own row.
    let nextScreen = EditingFeedbackLifetime(currentNotice: editing.feedbackNotice)
    let addPlaylistSheet = EditingFeedbackLifetime(currentNotice: editing.feedbackNotice)
    #expect(nextScreen.message(for: notice, at: beforeExpiry) == nil)
    #expect(addPlaylistSheet.message(for: notice, at: beforeExpiry) == nil)

    editing.showNotice("Added to Playlist")
    let newNotice = try #require(editing.feedbackNotice)
    #expect(addPlaylistSheet.message(for: newNotice, at: newNotice.expiresAt.addingTimeInterval(-1)) == "Added to Playlist")
}

@MainActor @Test func pendingFeedbackTracksEditsAndClearsOnSuccessAndFailure() async throws {
    let db = try await fixtureDatabase()
    let editing = PlaylistEditingModel(database: db, drafts: PlaylistDrafts(scope: UUID().uuidString))
    let start = ContinuousClock.now
    try await editing.performExternal {
        let pending = try #require(editing.pendingEdit)
        #expect(pending.message == "Saving…")
        #expect(pending.showAt >= start.advanced(by: .milliseconds(500)))
        return NamedEdit(name: "Rename", changes: [], reload: false, action: { [weak editing] in
            #expect(editing?.pendingEdit?.message == "Undoing…")
        }, inverseAction: { [weak editing] in
            #expect(editing?.pendingEdit?.message == "Redoing…")
        })
    }
    #expect(!editing.busy)
    await editing.reverse()
    #expect(editing.pendingEdit == nil)
    #expect(editing.status == "Undone: Rename")
    await editing.reverse(redo: true)
    #expect(editing.pendingEdit == nil)
    #expect(editing.status == "Redone: Rename")

    struct FailedEdit: Error {}
    do {
        try await editing.performExternal { throw FailedEdit() }
        Issue.record("Failed edit unexpectedly succeeded")
    } catch is FailedEdit {}
    #expect(editing.pendingEdit == nil)
    #expect(editing.error != nil)
}
#endif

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
#endif

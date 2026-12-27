#if os(macOS)
import Foundation
import Testing
@testable import PodListUI

@MainActor @Test func inspectorArtworkLeavesTheEpisodeActionsAboveThePlayer() {
    // A minimum-height Library has a 52 pt toolbar and a 12 pt gap below the player.
    let viewport: CGFloat = 552 - 52 - PlayerBar.barHeight - 12
    let artwork = InspectorLayout.artworkLimit(viewportHeight: viewport)
    // The default one-line heading, facts and action group occupy 274 pt excluding artwork.
    #expect(artwork + 274 + 8 <= viewport)
    #expect(InspectorLayout.artworkLimit(viewportHeight: 610) == 180)
    #expect(InspectorLayout.artworkLimit(viewportHeight: 230) == 88)
}
#endif

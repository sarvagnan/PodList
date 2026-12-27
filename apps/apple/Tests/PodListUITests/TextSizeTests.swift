#if os(macOS)
import Foundation
import SwiftUI
import Testing
@testable import PodListUI

@Test @MainActor func podcastNameLinkKeepsItsMinimumTargetAndGrowsWithText() {
    for font in [Font.headline, .subheadline] {
        for title in ["Market Hours", "I"] {
            let link = PodcastNameLinkButton(title: title, font: font) {}
            let size = NSHostingView(rootView: link).fittingSize
            #expect(size.width >= 20)
            #expect(size.height >= 20)
            let enlarged = NSHostingView(rootView: link.environment(\.macTextScale, 2)).fittingSize
            #expect(enlarged.height > size.height)
        }
    }
}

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
#endif

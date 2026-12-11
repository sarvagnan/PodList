#if os(macOS)
import AppKit
import Testing
@testable import PodListUI

@Test @MainActor func appearanceObservesDefaultsForTheApplicationLifetimeAndClearsSystemOverride() async throws {
    let suite = "PodListAppearanceTests-\(UUID().uuidString)"
    let defaults = UserDefaults(suiteName: suite)!
    defer { defaults.removePersistentDomain(forName: suite) }
    defaults.set("Dark", forKey: "PodList.appearance")
    var applied: [NSAppearance.Name?] = []
    let controller = MacAppearanceController(defaults: defaults) { applied.append($0?.name) }
    #expect(applied == [.darkAqua]) // Applied before the first window is opened.
    for (choice, expected) in [("Light", NSAppearance.Name.aqua), ("Dark", .darkAqua)] {
        defaults.set(choice, forKey: "PodList.appearance")
        for _ in 0..<100 {
            if applied.last == expected { break }
            try await Task.sleep(for: .milliseconds(1))
        }
        #expect(applied.last == expected)
    }
    defaults.set("System", forKey: "PodList.appearance")
    for _ in 0..<100 {
        if applied.count == 4 { break }
        try await Task.sleep(for: .milliseconds(1))
    }
    #expect(applied.count == 4)
    #expect(applied.last == .some(nil)) // nil follows live macOS changes; no cached scheme.
    withExtendedLifetime(controller) {}
}
#endif

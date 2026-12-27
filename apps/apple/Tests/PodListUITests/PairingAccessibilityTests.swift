#if os(macOS)
import AppKit
import SwiftUI
import Testing
@testable import PodListUI

@MainActor @Test func serverSettingsNamesTheSecurePairingInput() async throws {
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false)
    // Ask SwiftUI to publish its accessibility elements in this test process.
    let reader = NSAccessibility.Attribute(rawValue: "AXEnhancedUserInterface")
    let previous = NSApplication.shared.accessibilityAttributeValue(reader) as? Bool ?? false
    NSApplication.shared.accessibilitySetValue(true, forAttribute: reader)
    defer { NSApplication.shared.accessibilitySetValue(previous, forAttribute: reader) }

    let host = NSHostingController(rootView: ServerSettingsScreen(app: app))
    let window = NSWindow(contentViewController: host)
    window.isReleasedWhenClosed = false
    window.setContentSize(NSSize(width: 640, height: 480))
    HiddenTestWindows.orderIn(window)
    defer { HiddenTestWindows.close(window) }

    // SwiftUI elements implement these methods without adopting NSAccessibility.
    // Locate the secure control itself, so its adjacent caption cannot satisfy the test.
    func pairingInput(in node: NSObject, depth: Int = 0) -> NSObject? {
        guard depth < 40 else { return nil }
        if attribute("accessibilitySubrole", of: node) as? String == NSAccessibility.Subrole.secureTextField.rawValue {
            return node
        }
        for child in attribute("accessibilityChildren", of: node) as? [NSObject] ?? [] {
            if let input = pairingInput(in: child, depth: depth + 1) { return input }
        }
        return nil
    }
    func attribute(_ name: String, of element: NSObject) -> Any? {
        let selector = Selector(name)
        return element.responds(to: selector) ? element.perform(selector)?.takeUnretainedValue() : nil
    }
    _ = try await waitForMainActor(budget: .seconds(3), poll: .milliseconds(25)) {
        pairingInput(in: host.view) != nil
    }
    let input = try #require(pairingInput(in: host.view))
    #expect(attribute("accessibilityIdentifier", of: input) as? String == "settings.pairingCode")
    #expect(attribute("accessibilityLabel", of: input) as? String == "Pairing Code or Link")
}
#endif

#if os(macOS)
import AppKit
import Foundation
import Testing

/// The owner runs host `swift test` on the Mac they are using, so tests must never put anything on screen.
///
/// Most tests lay out an `NSWindow` that is never ordered in, which the window server never draws. A test
/// that needs an ordered-in window (an attached sheet, or a window accessibility tree) orders it in only
/// through ``orderIn(_:back:)`` and closes it through ``close(_:sourceLocation:)``.
/// `testsOrderWindowsInOnlyThroughHiddenTestWindows` keeps every other test from ordering windows in.
///
/// Moving the window off every display is not an option: on macOS 26, ordering in pulls a titled window, and
/// its sheets, back until at least 40 points are on a screen. So test windows stay fully transparent instead.
@MainActor enum HiddenTestWindows {
    /// Orders `window` in fully transparent and click-through. A sheet the app presents on it is made
    /// transparent before AppKit attaches it, so nothing is drawn on screen, not even for a frame.
    static func orderIn(_ window: NSWindow, back: Bool = false) {
        ScreenGuard.install()
        window.alphaValue = 0
        window.ignoresMouseEvents = true
        if back { window.orderBack(nil) } else { window.orderFront(nil) }
        ScreenGuard.scan()
    }

    /// Closes a window from ``orderIn(_:back:)``. The test fails if any window of the process became visible
    /// with alpha above zero, or any menu started tracking, since the guard last checked.
    static func close(_ window: NSWindow, sourceLocation: SourceLocation = #_sourceLocation) {
        ScreenGuard.scan()
        window.close()
        let shown = ScreenGuard.takeViolations()
        #expect(shown.isEmpty, "Test UI appeared on screen: \(shown)", sourceLocation: sourceLocation)
    }
}

/// Test-only guard installed by the first ``HiddenTestWindows/orderIn(_:back:)``.
///
/// It makes the sheets of transparent windows transparent on entry to `beginSheet(_:completionHandler:)`,
/// while the sheet is still off screen: SwiftUI creates its sheet windows opaque, and AppKit draws them
/// while attaching, before `willBeginSheetNotification` is posted. Then it records every visible window
/// with alpha above zero whenever AppKit reports a window starting a sheet, changing occlusion or screen,
/// or becoming key or main.
@MainActor private enum ScreenGuard {
    private static var installed = false
    private static var violations: [String] = []

    static func install() {
        guard !installed else { return }
        installed = true
        hideSheetsOfHiddenWindows()
        let center = NotificationCenter.default
        // A nil queue runs each block synchronously where AppKit posts it, which is the main thread.
        for name in [NSWindow.willBeginSheetNotification, NSWindow.didChangeOcclusionStateNotification,
                     NSWindow.didChangeScreenNotification, NSWindow.didBecomeKeyNotification,
                     NSWindow.didBecomeMainNotification] {
            center.addObserver(forName: name, object: nil, queue: nil) { _ in
                MainActor.assumeIsolated { scan() }
            }
        }
        center.addObserver(forName: NSMenu.didBeginTrackingNotification, object: nil, queue: nil) { note in
            nonisolated(unsafe) let menu = note.object as? NSMenu
            MainActor.assumeIsolated { violations.append("menu \"\(menu?.title ?? "")\" started tracking") }
        }
    }

    static func scan() {
        for window in NSApp.windows where window.isVisible && window.alphaValue > 0 {
            violations.append("\(type(of: window)) \"\(window.title)\" at \(window.frame) with alpha \(window.alphaValue)")
        }
    }

    static func takeViolations() -> [String] {
        defer { violations = [] }
        return violations
    }

    private static func hideSheetsOfHiddenWindows() {
        let selector = #selector(NSWindow.beginSheet(_:completionHandler:))
        guard let method = class_getInstanceMethod(NSWindow.self, selector) else { return }
        typealias BeginSheet = @convention(c) (NSWindow, Selector, NSWindow, AnyObject?) -> Void
        let original = unsafeBitCast(method_getImplementation(method), to: BeginSheet.self)
        let replacement: @convention(block) (NSWindow, NSWindow, AnyObject?) -> Void = { parent, sheet, handler in
            MainActor.assumeIsolated {
                if parent.alphaValue == 0 {
                    sheet.alphaValue = 0
                    sheet.ignoresMouseEvents = true
                }
            }
            original(parent, selector, sheet, handler)
        }
        method_setImplementation(method, imp_implementationWithBlock(replacement))
    }
}

/// Only ``HiddenTestWindows`` may order windows in or present AppKit UI from the tests.
@Test func testsOrderWindowsInOnlyThroughHiddenTestWindows() throws {
    let tests = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent()
    let presenting = [".orderFront(", ".orderBack(", ".orderFrontRegardless(", "makeKeyAndOrderFront(",
                      ".order(.above", ".order(.below", "beginSheet(", "beginCriticalSheet(", "runModal(",
                      ".popUp(", "NSAlert(", "NSPopover(", "NSSharingServicePicker(", "NSOpenPanel(",
                      "NSSavePanel(", "NSApp.activate(", ".shared.activate("]
    let files = try #require(FileManager.default.enumerator(at: tests, includingPropertiesForKeys: nil))
        .compactMap { $0 as? URL }
        .filter { $0.pathExtension == "swift" && $0.lastPathComponent != "HiddenTestWindows.swift" }
    #expect(files.count > 20)
    for file in files {
        let lines = try String(contentsOf: file, encoding: .utf8).components(separatedBy: .newlines)
        for (number, line) in lines.enumerated() {
            for call in presenting where line.contains(call) {
                Issue.record("\(file.lastPathComponent):\(number + 1) calls \(call) directly; use HiddenTestWindows")
            }
        }
    }
}
#endif

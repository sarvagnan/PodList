#if os(macOS)
import AppKit
#endif
import Foundation
import PodListCore
import PodListDomain
@testable import PodListData
@testable import PodListUI
import SwiftUI
import Testing

/// The app opens its own Library after a trial of the shared engine, however that ended. Each test has
/// a temporary directory, and none of them uses the app's own.
@MainActor @Suite("Opening the app after a trial of the shared engine")
struct SharedLibraryLaunchTests {
    private final class Folder: Sendable {
        let url = FileManager.default.temporaryDirectory.appendingPathComponent("PodListLaunch-" + UUID().uuidString)
        deinit { try? FileManager.default.removeItem(at: url) }
        var handoff: SharedLibraryHandoff {
            .init(library: url.appendingPathComponent("standalone.sqlite").path, audio: url.appendingPathComponent("Audio/standalone"), standalone: true)
        }
        @MainActor func app(rehearsing: Bool = false) -> ApplicationModel {
            let store = MemoryConnectionStore()
            store.currentOrigin = "standalone"
            return ApplicationModel(store: store, automaticSync: false,
                                    databaseFactory: { [url] in try await ApplicationModel.openDatabase($0, in: url, rehearsing: rehearsing) })
        }
        /// The app has used this Library before, and has quit.
        func populate() async throws {
            let db = try await ApplicationModel.openDatabase("standalone", in: url, rehearsing: false)
            try await db.ensureState()
            _ = try await db.record(.createPlaylist(playlistId: "swift", name: "Swift", clearOnPlayed: false), at: 100)
        }
        func editInRust() async throws {
            let library = try await SharedLibrary.open(handoff, secrets: NoKeychain())
            try library.edit(.createPlaylist(playlistId: "rust", name: "Rust", clearOnPlayed: false), at: 200)
        }
        /// Returns what the file holds now.
        func damageCopy() throws -> Data {
            let damage = Data("Not a database. ".utf8) + Data(repeating: 7, count: 8192)
            try SharedLibraryHandoff.remove(handoff.copy)
            try damage.write(to: URL(fileURLWithPath: handoff.copy))
            return damage
        }
    }

    @Test("A launch brings back what the shared engine changed")
    func returns() async throws {
        let folder = Folder()
        try await folder.populate()
        try await folder.editInRust()
        let app = folder.app()
        await app.start()
        #expect(app.connectionError == nil)
        #expect(app.library?.state.playlists.map(\.id).filter { $0 == "swift" || $0 == "rust" } == ["swift", "rust"])
        #expect(try FileManager.default.contentsOfDirectory(atPath: folder.url.path).filter { $0.contains(".rust") } == [])
    }

    @Test("A launch without the shared engine's file explains itself, and changes nothing")
    func missing() async throws {
        let folder = Folder()
        try await folder.populate()
        try await folder.editInRust()
        try SharedLibraryHandoff.remove(folder.handoff.copy)
        let app = folder.app()
        await app.start()
        #expect(app.library == nil)
        #expect(app.connectionError?.contains("Nothing was deleted") == true)
        #expect(throws: LibraryLent.self) { try LocalDatabase(path: folder.handoff.library, standalone: true) }
        #expect(app.libraryRecovery?.lost.loss == .missing)
        // Trying again changes nothing. Only the confirmed choice does.
        await app.startStandalone()
        #expect(app.library == nil && app.libraryRecovery != nil)
        await app.openWithoutLatestChanges()
        #expect(app.connectionError == nil && app.libraryRecovery == nil && app.keptLibraryFiles == [])
        #expect(app.library?.state.playlists.map(\.id).filter { $0 == "swift" || $0 == "rust" } == ["swift"])
    }

    @Test("A damaged file is set aside unchanged once the user agrees, and the app still says where it is later")
    func damaged() async throws {
        let folder = Folder()
        try await folder.populate()
        try await folder.editInRust()
        let damage = try folder.damageCopy()
        let app = folder.app()
        await app.start()
        #expect(app.library == nil && app.connectionError?.contains("Nothing was deleted") == true)
        #expect(app.libraryRecovery?.lost.loss == .damaged)
        #expect(app.keptLibraryFiles == [])
        #expect(try Data(contentsOf: URL(fileURLWithPath: folder.handoff.copy)) == damage)

        await app.openWithoutLatestChanges()
        #expect(app.library?.state.playlists.contains { $0.id == "swift" } == true)
        #expect(app.connectionError == nil && app.libraryRecovery == nil && !app.connecting)
        let kept = try #require(app.keptLibraryFiles.first)
        #expect(app.keptLibraryFiles.count == 1 && kept.lastPathComponent.hasPrefix("standalone.sqlite.abandoned-"))
        #expect(try Data(contentsOf: kept) == damage)
        app.disconnect()
        #expect(app.keptLibraryFiles == [])

        let later = folder.app()
        await later.start()
        #expect(later.keptLibraryFiles.map(\.lastPathComponent) == [kept.lastPathComponent] && later.libraryRecovery == nil)
    }

    @Test("A file that comes back before the user agrees is used, not set aside")
    func cameBack() async throws {
        let folder = Folder()
        try await folder.populate()
        try await folder.editInRust()
        let copy = folder.handoff.copy, elsewhere = folder.url.appendingPathComponent("elsewhere").path
        for file in ["", "-wal"] where SharedLibraryHandoff.exists(copy + file) {
            try FileManager.default.moveItem(atPath: copy + file, toPath: elsewhere + file)
        }
        let app = folder.app()
        await app.start()
        #expect(app.libraryRecovery != nil)
        for file in ["", "-wal"] where SharedLibraryHandoff.exists(elsewhere + file) {
            try FileManager.default.moveItem(atPath: elsewhere + file, toPath: copy + file)
        }
        await app.openWithoutLatestChanges()
        #expect(app.library?.state.playlists.map(\.id).filter { $0 == "swift" || $0 == "rust" } == ["swift", "rust"])
        #expect(app.keptLibraryFiles == [])
    }

    @Test("A paired Library opens without the file while its server is out of reach")
    func paired() async throws {
        let folder = Folder()
        let origin = "https://podlist.example.ts.net"
        let store = MemoryConnectionStore()
        store.currentOrigin = origin
        let id = store.databaseID(for: origin)
        let handoff = SharedLibraryHandoff(library: folder.url.appendingPathComponent(id + ".sqlite").path,
                                           audio: folder.url.appendingPathComponent("Audio/" + id), standalone: false)
        do {
            let db = try await ApplicationModel.openDatabase(id, in: folder.url, rehearsing: false)
            try await db.ensureState()
        }
        _ = try await SharedLibrary.open(handoff, secrets: NoKeychain())
        try SharedLibraryHandoff.remove(handoff.copy)
        let app = ApplicationModel(store: store, automaticSync: false,
                                   databaseFactory: { [url = folder.url] in try await ApplicationModel.openDatabase($0, in: url, rehearsing: false) },
                                   transportFactory: { _ in Unreachable() })
        await app.start()
        #expect(app.library == nil && !app.starting && app.libraryRecovery?.server == origin)
        // The server is asked only once the Library is open.
        await app.openWithoutLatestChanges()
        #expect(app.library != nil && app.origin == origin && app.libraryRecovery == nil && !app.starting && !app.connecting)
        #expect(app.syncError != nil)
    }

    @Test("Nothing is offered while another process moves the Library, or when its own file is lost or damaged", arguments: ["busy", "lost", "damaged"])
    func notOffered(_ problem: String) async throws {
        let folder = Folder()
        try await folder.populate()
        try await folder.editInRust()
        let library = URL(fileURLWithPath: folder.handoff.library)
        var lock: HandoffLock?
        switch problem {
        case "busy":
            // Even though its file is damaged too.
            _ = try folder.damageCopy()
            lock = try HandoffLock(library: folder.handoff.library)
        case "lost": try SharedLibraryHandoff.remove(library.path)
        default:
            try SharedLibraryHandoff.remove(library.path)
            try Data(repeating: 7, count: 8192).write(to: library)
        }
        let copy = try Data(contentsOf: URL(fileURLWithPath: folder.handoff.copy))
        let app = folder.app()
        await app.start()
        #expect(app.library == nil && app.connectionError != nil && app.libraryRecovery == nil)
        await app.openWithoutLatestChanges()
        #expect(app.library == nil)
        #expect(try Data(contentsOf: URL(fileURLWithPath: folder.handoff.copy)) == copy)
        withExtendedLifetime(lock) {}
    }

    @Test("Another process that takes the Library before the user agrees keeps its file, and ends the offer")
    func becameBusy() async throws {
        let folder = Folder()
        try await folder.populate()
        try await folder.editInRust()
        let damage = try folder.damageCopy()
        let app = folder.app()
        await app.start()
        #expect(app.libraryRecovery != nil)
        do {
            let lock = try HandoffLock(library: folder.handoff.library)
            defer { withExtendedLifetime(lock) {} }
            await app.openWithoutLatestChanges()
        }
        #expect(app.library == nil && app.libraryRecovery == nil && !app.connecting)
        #expect(app.connectionError?.contains("Another copy of PodList") == true)
        #expect(try Data(contentsOf: URL(fileURLWithPath: folder.handoff.copy)) == damage)
    }

    #if os(macOS)
    /// SwiftUI's elements answer the accessibility methods without conforming to the protocol.
    private static func button(_ label: String, in root: Any?, depth: Int = 0) -> NSObject? {
        guard depth < 40, let root = root as? NSObject else { return nil }
        func value(_ name: String) -> Any? { root.responds(to: Selector(name)) ? root.perform(Selector(name))?.takeUnretainedValue() : nil }
        if value("accessibilityRole") as? String == NSAccessibility.Role.button.rawValue,
           [value("accessibilityLabel"), value("accessibilityTitle")].contains(where: { $0 as? String == label }) { return root }
        for child in value("accessibilityChildren") as? [Any] ?? [] {
            if let found = button(label, in: child, depth: depth + 1) { return found }
        }
        return nil
    }

    private static func press(_ button: NSObject) { _ = button.perform(#selector(NSAccessibilityProtocol.accessibilityPerformPress)) }

    private static func wait<T>(for value: () -> T?) async throws -> T {
        for _ in 0..<200 {
            if let value = value() { return value }
            try await Task.sleep(for: .milliseconds(25))
        }
        return try #require(value())
    }

    @Test("Welcome has the button only for a lost file, and the file is still there until the second button")
    func welcome() async throws {
        let folder = Folder()
        try await folder.populate()
        try await folder.editInRust()
        let damage = try folder.damageCopy()
        let app = folder.app()
        // SwiftUI makes no elements until something like VoiceOver asks for them.
        let reader = NSAccessibility.Attribute(rawValue: "AXEnhancedUserInterface")
        NSApplication.shared.accessibilitySetValue(true, forAttribute: reader)
        defer { NSApplication.shared.accessibilitySetValue(false, forAttribute: reader) }
        let window = NSWindow(contentViewController: NSHostingController(rootView: WelcomeView(app: app)))
        window.isReleasedWhenClosed = false
        window.setContentSize(NSSize(width: 760, height: 760))
        HiddenTestWindows.orderIn(window)
        defer { HiddenTestWindows.close(window) }
        _ = try await Self.wait { Self.button("Start on This Mac", in: window.contentView) }
        #expect(Self.button("Open Without Latest Changes…", in: window.contentView) == nil)

        await app.start()
        let offer = try await Self.wait { Self.button("Open Without Latest Changes…", in: window.contentView) }
        Self.press(offer)
        let sheet = try await Self.wait { window.attachedSheet }
        let confirm = try await Self.wait { Self.button("Open Without Them", in: sheet.contentView) }
        #expect(Self.button("Cancel", in: sheet.contentView) != nil)
        #expect(app.library == nil)
        #expect(try Data(contentsOf: URL(fileURLWithPath: folder.handoff.copy)) == damage)
        Self.press(confirm)
        _ = try await Self.wait { app.library }
        #expect(app.keptLibraryFiles.count == 1)
    }
    #endif

    @Test("The confirmation names what can be lost, and where a file that is left will be", arguments: [true, false])
    func warning(standalone: Bool) {
        let handoff = SharedLibraryHandoff(library: "/nowhere/library.sqlite", audio: URL(fileURLWithPath: "/nowhere"), standalone: standalone)
        func text(_ loss: SharedCopyLost.Loss) -> String {
            LibraryRecovery(lost: SharedCopyLost(loss: loss, handoff: handoff), server: standalone ? nil : "https://podlist.example.ts.net").warning
        }
        for loss in [SharedCopyLost.Loss.missing, .damaged, .mismatched] {
            for part in ["listening positions", "Played and Starred", "Playlists", "Views", "podcasts", "settings"] { #expect(text(loss).contains(part)) }
            #expect(text(loss).contains("your server") == !standalone)
            // There is no file to find if it is missing.
            #expect(text(loss).contains(LibraryRecovery.place) == (loss != .missing))
        }
    }

    @Test("A launch that rehearses opens the same Library")
    func rehearses() async throws {
        let folder = Folder()
        try await folder.populate()
        let app = folder.app(rehearsing: true)
        await app.start()
        #expect(app.connectionError == nil && app.library?.state.playlists.contains { $0.id == "swift" } == true)
        #expect(try FileManager.default.contentsOfDirectory(atPath: folder.url.path).filter { $0.contains(".rust") } == [])
        #expect(!UserDefaults.standard.bool(forKey: ApplicationModel.rehearsalKey))
    }
}

private final class NoKeychain: CoreSecretsStore {
    func read(account: String) throws -> String? { nil }
    func write(account: String, secret: String) throws {}
    func delete(account: String) throws {}
}

private struct Unreachable: SyncTransport {
    func request(method: String, path: String, body: String?) async throws -> String { throw URLError(.notConnectedToInternet) }
}

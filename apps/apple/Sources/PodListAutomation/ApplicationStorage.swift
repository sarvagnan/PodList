import Foundation

/// All app-owned files share a root. UI tests use a disposable bundle identity and
/// a temporary root in Debug and tour builds (PODLIST_UI_TOUR). A malformed test
/// launch must never fall back to real data. Shipped Release builds ignore both.
public enum ApplicationStorage {
    public static func directory() throws -> URL {
        var identifier = Bundle.main.bundleIdentifier ?? ""
        #if os(macOS)
        // The bundled stdio bridge can have no bundle identifier of its own.
        if let executable = Bundle.main.executableURL, executable.lastPathComponent == "podlist-mcp" {
            let enclosing = executable.deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
            if let owner = Bundle(url: enclosing)?.bundleIdentifier { identifier = owner }
        }
        #endif
        #if DEBUG || PODLIST_UI_TOUR
        let environment = ProcessInfo.processInfo.environment
        if environment["PODLIST_UI_DATA_DIRECTORY"] != nil || identifier.hasPrefix("app.podlist.uitour.") {
            return try isolatedDirectory(environment["PODLIST_UI_DATA_DIRECTORY"], bundleIdentifier: identifier)
        }
        #endif
        #if os(macOS)
        if identifier == "app.podlist.gpui" {
            return try FileManager.default.url(for: .applicationSupportDirectory, in: .userDomainMask, appropriateFor: nil, create: true)
                .appendingPathComponent("PodList GPUI", isDirectory: true)
        }
        #endif
        #if os(tvOS)
        // Apple TV apps keep local files only in Caches; the server holds the Library.
        let root = FileManager.SearchPathDirectory.cachesDirectory
        #else
        let root = FileManager.SearchPathDirectory.applicationSupportDirectory
        #endif
        return try FileManager.default.url(for: root, in: .userDomainMask, appropriateFor: nil, create: true)
            .appendingPathComponent("PodList", isDirectory: true)
    }

    #if DEBUG || PODLIST_UI_TOUR
    public static func isolatedDirectory(_ path: String?, bundleIdentifier: String) throws -> URL {
        guard bundleIdentifier.hasPrefix("app.podlist.uitour."),
              let path, path.hasPrefix("/"), !path.contains("..") else {
            throw AutomationFailure("UI tests require a disposable bundle identity and an absolute data directory.")
        }
        let url = URL(fileURLWithPath: path, isDirectory: true).standardizedFileURL.resolvingSymlinksInPath()
        let temporary = URL(fileURLWithPath: NSTemporaryDirectory(), isDirectory: true).resolvingSymlinksInPath()
        // resolvingSymlinksInPath turns /private/tmp/… into /tmp/…, so accept both spellings.
        guard url.path.hasPrefix(temporary.path + "/") || url.path.hasPrefix("/private/tmp/")
                || url.path.hasPrefix("/tmp/") else {
            throw AutomationFailure("The UI test data directory must be inside a temporary directory.")
        }
        return url
    }
    #endif
}

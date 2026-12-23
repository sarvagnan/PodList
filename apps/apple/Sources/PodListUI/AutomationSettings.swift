import Foundation
import Observation
import PodListAutomation

/// This Mac's opt-in listener preferences. They never enter Library State or sync.
/// MCP and the podlist command each have their own setting, socket and lock.
@MainActor @Observable
public final class AutomationSettings {
    public private(set) var isEnabled: Bool
    public private(set) var error: String? { didSet { announcements.error(error) } }
    public private(set) var isCLIEnabled: Bool
    public private(set) var cliError: String? { didSet { announcements.error(cliError) } }
    /// The result of the last Link Command, shown beside the button.
    public private(set) var linkStatus: String?
    @ObservationIgnored let announcements = FeedbackAnnouncements()
    @ObservationIgnored private let defaults: UserDefaults
    @ObservationIgnored private let socketURL: URL?
    @ObservationIgnored private let cliSocketURL: URL?
    @ObservationIgnored private let call: @Sendable (String, JSONValue) async throws -> JSONValue
    @ObservationIgnored private let cliCall: @Sendable (String, JSONValue) async throws -> JSONValue
    @ObservationIgnored private var server: LocalMCPServer?
    @ObservationIgnored private var cliServer: LocalMCPServer?
    private static let enabledKey = "PodList.mcpEnabled"
    private static let cliEnabledKey = "PodList.cliEnabled"

    /// A custom `socketURL` keeps the CLI socket beside it, so tests never touch the real Library.
    public init(defaults: UserDefaults = .standard, socketURL: URL? = nil,
                cli cliCall: (@Sendable (String, JSONValue) async throws -> JSONValue)? = nil,
                call: @escaping @Sendable (String, JSONValue) async throws -> JSONValue) {
        self.defaults = defaults; self.socketURL = socketURL; self.call = call
        self.cliCall = cliCall ?? { _, _ in throw AutomationFailure("The command-line tool is unavailable.") }
        cliSocketURL = socketURL?.deletingLastPathComponent().appendingPathComponent("cli.sock")
        isEnabled = defaults.bool(forKey: Self.enabledKey)
        isCLIEnabled = defaults.bool(forKey: Self.cliEnabledKey)
    }
    public func setEnabled(_ enabled: Bool) {
        isEnabled = enabled
        defaults.set(enabled, forKey: Self.enabledKey)
        if enabled { startMCP() } else { stopMCP() }
    }
    public func setCLIEnabled(_ enabled: Bool) {
        isCLIEnabled = enabled
        defaults.set(enabled, forKey: Self.cliEnabledKey)
        if enabled { startCLI() } else { stopCLI() }
    }
    /// Start each enabled listener, and clean up the socket of each disabled one.
    public func start() {
        if isEnabled { startMCP() } else { stopMCP() }
        if isCLIEnabled { startCLI() } else { stopCLI() }
    }
    /// Quit stops the listeners but retains the preferences for the next launch.
    public func stop() { stopMCP(); stopCLI() }
    /// Retry whichever listener failed.
    public func retry() { start() }

    private func startMCP() {
        guard server == nil else { return }
        error = nil
        do {
            let call = call
            let listener = LocalMCPServer(url: try socketURL ?? LocalSocket.defaultURL()) {
                MCPHandler(tools: AutomationActions.tools, call: call)
            }
            try listener.start()
            server = listener; error = nil
        } catch { self.error = LibraryMessages.failure(error, operation: .automationStart) }
    }
    private func stopMCP() {
        server?.stop(); server = nil; error = nil
        do { try LocalSocket.removeStaleSocket(at: socketURL ?? LocalSocket.defaultURL()) }
        catch { self.error = LibraryMessages.failure(error, operation: .automationStop) }
    }
    private func startCLI() {
        guard cliServer == nil else { return }
        cliError = nil
        do {
            let call = cliCall
            let listener = LocalMCPServer(url: try cliSocketURL ?? LocalSocket.cliURL()) {
                MCPHandler(tools: AutomationActions.cliTools, call: call)
            }
            try listener.start()
            cliServer = listener; cliError = nil
        } catch { cliError = LibraryMessages.failure(error, operation: .cliStart) }
    }
    private func stopCLI() {
        cliServer?.stop(); cliServer = nil; cliError = nil
        do { try LocalSocket.removeStaleSocket(at: cliSocketURL ?? LocalSocket.cliURL()) }
        catch { cliError = LibraryMessages.failure(error, operation: .cliStop) }
    }

    #if os(macOS)
    /// Link `~/.local/bin/podlist` to this app's command. Never replaces another file.
    public func linkCommand(in directory: URL? = nil) {
        let directory = directory ?? FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent(".local/bin", isDirectory: true)
        linkStatus = Self.link(command: cliPath, in: directory)
    }
    nonisolated static func link(command: String, in directory: URL) -> String {
        let link = directory.appendingPathComponent("podlist")
        let manager = FileManager.default
        guard manager.isExecutableFile(atPath: command) else { return "This app lacks the command-line tool." }
        if let existing = try? manager.destinationOfSymbolicLink(atPath: link.path) {
            return existing == command ? "\(link.path) already runs this app’s command."
                : "\(link.path) runs another command. Remove it in Terminal to link this app."
        }
        if manager.fileExists(atPath: link.path) { return "\(link.path) already exists. Remove it in Terminal to link this app." }
        do {
            try manager.createDirectory(at: directory, withIntermediateDirectories: true)
            try manager.createSymbolicLink(atPath: link.path, withDestinationPath: command)
        } catch { return "Could not link \(link.path): \(error.localizedDescription)" }
        let path = ProcessInfo.processInfo.environment["PATH"]?.split(separator: ":").map(String.init) ?? []
        return path.contains(directory.path) ? "Linked \(link.path)." : "Linked \(link.path). Add \(directory.path) to PATH."
    }
    #endif

    private static let executableDirectory: URL? = Bundle.main.executableURL?.deletingLastPathComponent()
    private static let installedBridgePath: String = {
        // Both the development bundle and bare SwiftPM build keep the bridge beside the app executable.
        return executableDirectory?.appendingPathComponent("podlist-mcp").path ?? "podlist-mcp"
    }()
    private static let installedClientConfiguration: String = {
        let config: JSONValue = ["mcpServers": ["podlist": ["command": .string(AutomationSettings.installedBridgePath)]]]
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys, .withoutEscapingSlashes]
        return (try? String(decoding: encoder.encode(config), as: UTF8.self)) ?? ""
    }()
    public var bridgePath: String { Self.installedBridgePath }
    public var clientConfiguration: String { Self.installedClientConfiguration }
    public var cliPath: String { Self.executableDirectory?.appendingPathComponent("podlist-cli").path ?? "podlist-cli" }
}

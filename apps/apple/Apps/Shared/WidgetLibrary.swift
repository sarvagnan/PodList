import AppIntents
import Foundation

struct WidgetLibrary: Codable, Equatable, Sendable {
    struct Item: Codable, Equatable, Identifiable, Sendable {
        let id: String
        let name: String
        let url: URL
    }
    let device: String
    let current: Item?
    let active: String
    let playlists: [Item]
    let recent: [Item]

    static var file: URL? { PhoneExchange.directory?.appendingPathComponent("widget-library.json") }
    static func read() -> Self? {
        guard let file, let data = try? Data(contentsOf: file) else { return nil }
        return try? JSONDecoder().decode(Self.self, from: data)
    }
}

struct WidgetPlaylist: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Playlist"
    static let defaultQuery = WidgetPlaylistQuery()
    let id: String
    let name: String
    var displayRepresentation: DisplayRepresentation { .init(title: "\(name)") }
}

struct WidgetPlaylistQuery: EntityStringQuery {
    func suggestedEntities() async throws -> [WidgetPlaylist] {
        guard let library = WidgetLibrary.read() else { return [] }
        return library.playlists.map { WidgetPlaylist(id: library.device + ":" + $0.id, name: $0.name) }
    }
    func entities(for identifiers: [String]) async throws -> [WidgetPlaylist] {
        let selected = Set(identifiers)
        return try await suggestedEntities().filter { selected.contains($0.id) }
    }
    func entities(matching string: String) async throws -> [WidgetPlaylist] {
        try await suggestedEntities().filter { $0.name.localizedStandardContains(string) }
    }
}

enum WidgetCommand: String, AppEnum {
    case resume, star, switchPlaylist
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "PodList Action"
    static let caseDisplayRepresentations: [Self: DisplayRepresentation] = [
        .resume: "Resume", .star: "Star Current Episode", .switchPlaylist: "Switch Playlist"
    ]
    var symbol: String {
        switch self { case .resume: "play.fill"; case .star: "star.fill"; case .switchPlaylist: "music.note.list" }
    }
    var label: String {
        switch self { case .resume: "Resume"; case .star: "Star Episode"; case .switchPlaylist: "Switch Playlist" }
    }
}

enum WidgetFailure: LocalizedError {
    case missing
    var errorDescription: String? { "Open PodList and choose an available Episode or Playlist." }
}

/// A foreground intent runs in the main app, never through an unauthenticated URL.
struct PodListControlIntent: AppIntent {
    static let title: LocalizedStringResource = "Run PodList Control"
    static let supportedModes: IntentModes = .foreground
    static let authenticationPolicy: IntentAuthenticationPolicy = .requiresAuthentication
    @Parameter(title: "Action", default: .resume) var action: WidgetCommand
    @Parameter(title: "Playlist") var playlist: WidgetPlaylist?
    @Parameter(title: "Expected Episode") var expected: String?
    init() {}
    init(_ action: WidgetCommand, playlist: WidgetPlaylist? = nil, expected: String? = nil) {
        self.action = action
        self.playlist = playlist
        self.expected = expected
    }
    #if WIDGET_EXTENSION
    private func requireContainingApp() throws { throw WidgetFailure.missing }
    #endif
    @MainActor func perform() async throws -> some IntentResult {
        #if WIDGET_EXTENSION
        try requireContainingApp()
        #else
        try await PhoneWidgets.perform(action, playlist: playlist, expected: expected)
        #endif
        return .result()
    }
}

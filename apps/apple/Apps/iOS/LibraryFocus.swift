import AppIntents
import Foundation
import PodListUI

struct LibraryDestination: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "View or Playlist"
    static let defaultQuery = DestinationQuery()
    let id: String
    let device: String
    let link: URL
    @Property(title: "Name") var name: String
    @Property(title: "Kind") var kind: String

    init(device: String, link: PodListLink, title: String) {
        self.device = device
        self.link = link.url
        id = device + ":" + link.url.absoluteString
        name = title
        kind = link.kindName
    }

    var displayRepresentation: DisplayRepresentation { .init(title: "\(name)", subtitle: "\(kind)") }
}

struct DestinationQuery: EntityStringQuery {
    @MainActor private func all() async -> [LibraryDestination] {
        let app = PodListSession.app
        await app.prepareForIntent()
        guard let library = app.library else { return [] }
        let state = library.state
        return state.views.map { LibraryDestination(device: library.deviceID, link: .view($0.id), title: $0.name) }
            + state.playlists.map { LibraryDestination(device: library.deviceID, link: .playlist($0.id), title: $0.name) }
    }

    func entities(for identifiers: [String]) async throws -> [LibraryDestination] {
        let ids = Set(identifiers)
        return await all().filter { ids.contains($0.id) }
    }
    func entities(matching string: String) async throws -> [LibraryDestination] {
        await all().filter { $0.name.localizedStandardContains(string) }
    }
    func suggestedEntities() async throws -> [LibraryDestination] { await all() }
}

struct BrowseLibraryIntent: AppIntent {
    static let title: LocalizedStringResource = "Open View or Playlist"
    static let supportedModes: IntentModes = .foreground
    @Parameter(title: "View or Playlist") var destination: LibraryDestination
    func perform() async throws -> some IntentResult & OpensIntent {
        guard let current = try await DestinationQuery().entities(for: [destination.id]).first else {
            throw SetFocusFilterIntentError.notFound
        }
        return .result(opensIntent: OpenURLIntent(current.link))
    }
}

struct LibraryFocus: SetFocusFilterIntent {
    static let title: LocalizedStringResource = "Choose a PodList View or Playlist"
    static let description = IntentDescription("Browse this list during Focus. Your playing Playlist stays the same.")
    @Parameter(title: "View or Playlist") var destination: LibraryDestination?

    var displayRepresentation: DisplayRepresentation {
        if let destination { return .init(title: "\(destination.name)", subtitle: "\(destination.kind)") }
        return .init(title: "Restore previous list")
    }

    func perform() async throws -> some IntentResult {
        try Self.store(destination)
        return .result()
    }

    static func refresh() async {
        do { try store(try await current.destination) }
        catch SetFocusFilterIntentError.notFound { try? store(nil) }
        catch { /* Preserve the last filter when the system is temporarily unavailable. */ }
    }

    private static func store(_ value: LibraryDestination?) throws {
        let preferences = UserDefaults.standard
        guard let value else { preferences.removeObject(forKey: "PodList.focus"); return }
        let focus = PhoneFocus(device: value.device, link: value.link)
        preferences.set(try JSONEncoder().encode(focus), forKey: "PodList.focus")
    }
}

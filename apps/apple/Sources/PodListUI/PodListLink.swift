import Foundation
import PodListData

/// Stable Library destinations. Resolving a link never changes playback or subscribes.
public enum PodListLink: Equatable, Sendable {
    case episode(String), playlist(String), view(String), podcast(String)

    public init?(url: URL) {
        guard let parts = URLComponents(url: url, resolvingAgainstBaseURL: false),
              parts.scheme?.lowercased() == "podlist", parts.user == nil, parts.password == nil,
              parts.port == nil, parts.query == nil, parts.fragment == nil,
              parts.percentEncodedPath.hasPrefix("/"),
              let value = String(parts.percentEncodedPath.dropFirst()).removingPercentEncoding,
              !value.isEmpty else { return nil }
        switch parts.host?.lowercased() {
        case "episode" where !value.contains("/"): self = .episode(value)
        case "playlist" where !value.contains("/"): self = .playlist(value)
        case "view" where !value.contains("/"): self = .view(value)
        case "podcast" where Self.feedSelection(value) != nil: self = .podcast(value)
        default: return nil
        }
    }
    public var url: URL {
        let kind: String, value: String
        switch self {
        case let .episode(id): kind = "episode"; value = id
        case let .playlist(id): kind = "playlist"; value = id
        case let .view(id): kind = "view"; value = id
        case let .podcast(feed): kind = "podcast"; value = feed
        }
        var parts = URLComponents()
        parts.scheme = "podlist"; parts.host = kind
        parts.percentEncodedPath = "/" + value.addingPercentEncoding(withAllowedCharacters: .alphanumerics)!
        return parts.url!
    }
    public var kindName: String {
        switch self { case .episode: "Episode"; case .playlist: "Playlist"; case .view: "View"; case .podcast: "Subscription" }
    }
    func exists(in library: LibraryModel, store: EpisodeStore) async -> Bool {
        if case let .episode(id) = self { return (try? await store.containsInLibrary(id)) == true }
        return exists(in: library, episodeAvailable: false)
    }

    func exists(in library: LibraryModel, episodeAvailable: Bool) -> Bool {
        switch self {
        case .episode: episodeAvailable
        case let .playlist(id): library.playlist(id) != nil
        case let .view(id): library.savedView(id) != nil
        case let .podcast(feed): library.subscriptionForFeed(feed).map { $0.unsubscribedAt == nil } ?? false
        }
    }
    public static func feedSelection(_ text: String) -> URL? {
        let value = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !value.contains(where: { $0.isWhitespace }), let url = ShareLinks.web(value),
              url.user == nil, url.password == nil else { return nil }
        return url
    }
}

extension SpotlightChange {
    package var link: PodListLink {
        switch kind {
        case .episode: .episode(id)
        case .podcast: .podcast(id)
        case .playlist: .playlist(id)
        }
    }
}

extension WindowModel {
    func beginLinkRequest() -> UInt64 {
        linkRequest &+= 1
        return linkRequest
    }

    func finishLinkRequest(_ request: UInt64, link: PodListLink, in library: LibraryModel, available: Bool) -> Bool? {
        guard request == linkRequest else { return nil }
        guard available, open(link, in: library, episodeAvailable: available) else { return false }
        #if os(macOS)
        nowPlaying.close()
        #endif
        if case .playlist = link { showPlaylistTab(.entries) }
        return true
    }

    /// Only browsing state changes. An unavailable link preserves the current context.
    @discardableResult func open(_ link: PodListLink, in library: LibraryModel, episodeAvailable: Bool = false) -> Bool {
        guard link.exists(in: library, episodeAvailable: episodeAvailable) else { return false }
        switch link {
        case let .episode(id):
            navigate(to: .search); selection = [id]
            // The displayed list resolves the ID when it scrolls. The ordinal is
            // used only if the Episode disappears before the table is ready.
            scrollAnchor = RowAnchor(id: id, index: 0)
        case let .playlist(id): navigate(to: .playlist(id))
        case let .view(id): navigate(to: .view(id))
        case let .podcast(feed):
            guard let subscription = library.subscriptionForFeed(feed) else { return false }
            navigate(to: .subscription(subscription.id))
        }
        return true
    }
}

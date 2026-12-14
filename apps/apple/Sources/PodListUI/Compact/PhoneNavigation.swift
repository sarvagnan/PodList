import Foundation

enum PhoneTab: String, Codable, CaseIterable {
    case views = "Views", playlists = "Playlists", library = "Library", search = "Search"

    var symbol: String {
        switch self {
        case .views: "line.3.horizontal.decrease.circle"
        case .playlists: "music.note.list"
        case .library: "books.vertical"
        case .search: "magnifyingglass"
        }
    }

    var section: BrowseSection.Kind? {
        switch self {
        case .views: .views
        case .playlists: .playlists
        case .library: .subscriptions
        case .search: nil
        }
    }
}

/// Only IDs and user input belong to the scene. The catalogue and player stay app-wide.
struct PhoneNavigation: Codable, Equatable {
    var tab: PhoneTab = .views
    private var trails: [PhoneTab: PhoneTrail] = [:]

    subscript(tab: PhoneTab) -> PhoneTrail {
        get { trails[tab] ?? PhoneTrail() }
        set { trails[tab] = newValue }
    }

    mutating func showPlaylist(_ id: String) {
        self[.playlists].open(.playlist(id))
        tab = .playlists
    }

    mutating func reconcile(_ sections: [BrowseSection]) {
        for (tab, trail) in trails where trail.destination != nil {
            if LibraryBrowse.item(trail.destination, in: sections) == nil { trails[tab] = nil }
        }
    }
}

struct PhoneTrail: Codable, Equatable {
    enum Route: Hashable {
        case list(Destination), episode(String)
    }

    var destination: Destination?
    var episodeID: String?
    var anchor: String?
    var search = ""
    var sidebarHidden = false

    var compactPath: [Route] {
        get {
            var path: [Route] = []
            if let destination { path.append(.list(destination)) }
            if let episodeID { path.append(.episode(episodeID)) }
            return path
        }
        set {
            if case let .list(value) = newValue.first { open(value) }
            else if destination != nil { self = PhoneTrail() }
            if case let .episode(id) = newValue.last { inspect(id) }
            else { episodeID = nil }
        }
    }

    mutating func open(_ value: Destination) {
        if destination != value { anchor = nil; search = "" }
        destination = value
        episodeID = nil
    }

    mutating func inspect(_ id: String) {
        episodeID = id
        sidebarHidden = true
    }

    mutating func showSidebar() {
        episodeID = nil
        sidebarHidden = false
    }
}

#if os(iOS)
import CoreTransferable
import SwiftUI
import UniformTypeIdentifiers

/// The commands of the focused iPad window. A window publishes them while it
/// shows a Library, so the menu bar and the Command-key overlay act on that window.
struct PadCommandActions {
    var show: (PhoneTab) -> Void
    var search: () -> Void
    var newPlaylist: (() -> Void)?
    var newView: (() -> Void)?
    var addPodcast: (() -> Void)?
    var settings: () -> Void
    var nowPlaying: (() -> Void)?
    var playSelected: (() -> Void)?
    var openInNewWindow: (() -> Void)?
    var refresh: (() -> Void)?
}

extension FocusedValues {
    @Entry var padActions: PadCommandActions?
    @Entry var padPlayback: PlaybackController?
}

/// The iPad menu bar. Shortcuts follow the Mac app where the commands match.
public struct PadCommands: Commands {
    @FocusedValue(\.padActions) private var actions
    @FocusedValue(\.padPlayback) private var playback

    public init() {}

    public var body: some Commands {
        CommandGroup(after: .newItem) {
            Button("New Playlist") { actions?.newPlaylist?() }
                .keyboardShortcut("n", modifiers: [.command, .shift])
                .disabled(actions?.newPlaylist == nil)
            Button("New View") { actions?.newView?() }
                .keyboardShortcut("n", modifiers: [.command, .option])
                .disabled(actions?.newView == nil)
            Button("Add Podcast…") { actions?.addPodcast?() }
                .keyboardShortcut("k", modifiers: [.command, .shift])
                .disabled(actions?.addPodcast == nil)
            Divider()
            Button("Open in New Window") { actions?.openInNewWindow?() }
                .keyboardShortcut("o", modifiers: [.command, .option])
                .disabled(actions?.openInNewWindow == nil)
        }
        CommandGroup(replacing: .appSettings) {
            Button("Settings…") { actions?.settings() }
                .keyboardShortcut(",")
                .disabled(actions == nil)
        }
        CommandMenu("Go") {
            ForEach(PhoneTab.allCases, id: \.self) { tab in
                Button(tab.rawValue) {
                    if tab == .search { actions?.search() } else { actions?.show(tab) }
                }
                .keyboardShortcut(tab.shortcut)
                .disabled(actions == nil)
            }
            Divider()
            Button("Refresh") { actions?.refresh?() }
                .keyboardShortcut("r")
                .disabled(actions?.refresh == nil)
        }
        CommandMenu("Playback") {
            Button("Play Selected Episode") { actions?.playSelected?() }
                .keyboardShortcut(.return, modifiers: .command)
                .disabled(actions?.playSelected == nil)
            Button(playback?.wantsPlayback == true ? "Pause" : "Play") { playback?.toggle() }
                // Text fields keep Space while someone is typing.
                .keyboardShortcut(.space, modifiers: [])
                .disabled(playback?.hasDisplay != true)
            Button("Back 15 Seconds") { playback?.skip(-15) }
                .keyboardShortcut(.leftArrow)
                .disabled(playback?.acceptsButtons != true)
            Button("Forward 30 Seconds") { playback?.skip(30) }
                .keyboardShortcut(.rightArrow)
                .disabled(playback?.acceptsButtons != true)
            if let playing = playback?.playing, let status = playing.status {
                Divider()
                Section(status.title) {
                    ForEach(status.actions) { action in
                        Button(action.spoken ?? action.title) { playing.choose(action.choice) }.disabled(!action.enabled)
                    }
                }
            }
            Divider()
            Button("Now Playing") { actions?.nowPlaying?() }
                .keyboardShortcut("l")
                .disabled(actions?.nowPlaying == nil)
        }
    }
}

extension PhoneTab {
    /// Command-1 to Command-3 follow the sidebar order. Search keeps Command-F.
    var shortcut: KeyEquivalent {
        switch self {
        case .views: "1"
        case .playlists: "2"
        case .library: "3"
        case .search: "f"
        }
    }

    init?(_ destination: Destination) {
        switch destination {
        case .view: self = .views
        case .playlist: self = .playlists
        case .subscription: self = .library
        case .search: self = .search
        case .views, .subscriptions, .trash: return nil
        }
    }
}

/// The link a window was opened with, from Open in New Window. Each window
/// applies its link once, then keeps its own place across relaunches.
public extension EnvironmentValues {
    @Entry var padWindowLink: URL? = nil
}

extension UTType {
    /// The Mac app exports the same type and JSON shape, so Episodes can move between them.
    static let padEpisodes = UTType(exportedAs: "app.podlist.episode", conformingTo: .data)
}

/// Ordered Episodes dragged from a list. Drops copy: an Episode already in the
/// target Playlist keeps its place, and the drop is one Undo step.
struct PadEpisodeDrag: Codable, Equatable, Sendable, Transferable {
    struct Item: Codable, Equatable, Sendable {
        var episodeID: String?
    }

    let episodes: [Item]
    let sourcePlaylistID: String?
    let title: String
    let shareURL: URL?

    init(ids: [String], sourcePlaylistID: String?, title: String) {
        episodes = ids.map { Item(episodeID: $0) }
        self.sourcePlaylistID = sourcePlaylistID
        self.title = title
        shareURL = ids.count == 1 ? ids.first.map { PodListLink.episode($0).url } : nil
    }

    var ids: [String] {
        var seen = Set<String>()
        return episodes.compactMap { item in
            guard let id = item.episodeID, !id.isEmpty, seen.insert(id).inserted else { return nil }
            return id
        }
    }

    static func decoded(_ data: Data) throws -> Self {
        let value = try JSONDecoder().decode(Self.self, from: data)
        guard !value.ids.isEmpty else { throw CocoaError(.coderInvalidValue) }
        return value
    }

    static var transferRepresentation: some TransferRepresentation {
        DataRepresentation(contentType: .padEpisodes, exporting: { try JSONEncoder().encode($0) }, importing: { try decoded($0) })
        ProxyRepresentation(exporting: \.title)
    }
}
#endif

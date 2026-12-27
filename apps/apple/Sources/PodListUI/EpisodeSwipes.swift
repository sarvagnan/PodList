#if os(iOS) || os(macOS)
import Observation
import enum PodListDomain.PlaylistPlay
import SwiftUI

enum EpisodeSwipeAction: String, CaseIterable, Sendable {
    case play, star, markPlayed, addToPlaylist, download, none

    var title: String {
        switch self {
        case .play: "Play"
        case .star: "Star"
        case .markPlayed: "Mark Played"
        case .addToPlaylist: "Add to Playlist"
        case .download: "Download"
        case .none: "None"
        }
    }
}

struct EpisodeSwipeSettings: Equatable, Sendable {
    var right: EpisodeSwipeAction = .play
    var left: EpisodeSwipeAction = .star

    func action(on edge: HorizontalEdge, layout: LayoutDirection) -> EpisodeSwipeAction {
        (edge == .leading) == (layout == .leftToRight) ? right : left
    }
}

/// Independent of the connected Library and shared by the windows on this Device.
@MainActor @Observable
final class EpisodeSwipePreferences {
    private static let rightKey = "PodList.swipeRight"
    private static let leftKey = "PodList.swipeLeft"
    private let defaults: UserDefaults

    var right: EpisodeSwipeAction {
        didSet { defaults.set(right.rawValue, forKey: Self.rightKey) }
    }
    var left: EpisodeSwipeAction {
        didSet { defaults.set(left.rawValue, forKey: Self.leftKey) }
    }
    var settings: EpisodeSwipeSettings { .init(right: right, left: left) }

    init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
        right = Self.load(Self.rightKey, from: defaults, fallback: .play)
        left = Self.load(Self.leftKey, from: defaults, fallback: .star)
    }

    private static func load(_ key: String, from defaults: UserDefaults, fallback: EpisodeSwipeAction) -> EpisodeSwipeAction {
        defaults.string(forKey: key).flatMap(EpisodeSwipeAction.init(rawValue:)) ?? fallback
    }
}

struct EpisodeSwipePickers: View {
    @Bindable var preferences: EpisodeSwipePreferences

    var body: some View {
        Picker("Swipe right", selection: $preferences.right) {
            ForEach(EpisodeSwipeAction.allCases, id: \.self) { Text($0.title).tag($0) }
        }
        .accessibilityLabel("Swipe right")
        Picker("Swipe left", selection: $preferences.left) {
            ForEach(EpisodeSwipeAction.allCases, id: \.self) { Text($0.title).tag($0) }
        }
        .accessibilityLabel("Swipe left")
    }
}

struct EpisodeSwipeLabel: Equatable, Sendable {
    let title: String
    let symbol: String

    static let playNow = Self(title: "Play Now", symbol: "play.fill")
    static let playFromHere = Self(title: "Play from Here", symbol: "play.fill")
    #if os(macOS)
    static let add = Self(title: "Add to a Playlist…", symbol: "text.badge.plus")
    #else
    static let add = Self(title: "Add to a Playlist…", symbol: "text.line.last.and.arrowtriangle.forward")
    #endif

    static func star(_ starred: Bool) -> Self {
        starred ? .init(title: "Unstar", symbol: "star.slash") : .init(title: "Star", symbol: "star")
    }

    static func played(_ played: Bool) -> Self {
        played ? .init(title: "Mark Unplayed", symbol: "circle") : .init(title: "Mark Played", symbol: "checkmark.circle")
    }
}

extension PlaylistPlay {
    /// What Play is called in a Playlist's own rows. Play from Here never moves anything.
    var rowLabel: EpisodeSwipeLabel { self == .keep ? .playFromHere : .playNow }
}

/// The compact row's commands, resolved once for swipes, the context menu and VoiceOver.
struct BrowseEpisodeActions: Equatable {
    struct Item: Identifiable, Equatable {
        let id: EpisodeSwipeAction
        let label: EpisodeSwipeLabel
    }

    let items: [Item]
    let leading: Item?
    let trailing: Item?

    init(episode: BrowseEpisode, settings: EpisodeSwipeSettings, layout: LayoutDirection,
         canEdit: Bool, canPlay: Bool, download: EpisodeDownloadAction?, playlistPlay: PlaylistPlay = .keep) {
        var items: [Item] = []
        if canPlay {
            items.append(.init(id: .play, label: episode.playlistID == nil ? .playNow : playlistPlay.rowLabel))
        }
        if canEdit {
            items.append(.init(id: .star, label: .star(episode.starred)))
            items.append(.init(id: .markPlayed, label: .played(episode.played)))
            items.append(.init(id: .addToPlaylist, label: .add))
        }
        if let download {
            items.append(.init(id: .download, label: download.swipeLabel))
        }
        self.items = items
        let leadingChoice = settings.action(on: .leading, layout: layout)
        let trailingChoice = settings.action(on: .trailing, layout: layout)
        leading = items.first { $0.id == leadingChoice }
        trailing = items.first { $0.id == trailingChoice }
    }
}

struct EpisodeSwipeButton: View {
    let label: EpisodeSwipeLabel
    let perform: @MainActor () -> Void

    var body: some View {
        Button(action: perform) { Label(label.title, systemImage: label.symbol) }
            .tint(.accentColor)
    }
}
#endif

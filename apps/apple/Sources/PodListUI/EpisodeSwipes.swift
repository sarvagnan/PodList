#if os(iOS) || os(macOS)
import Observation
import SwiftUI

enum EpisodeSwipeAction: String, CaseIterable, Sendable {
    case play, star, markPlayed, addToPlaylist, download, none

    static let choices: [Self] = {
        #if os(iOS)
        [.play, .none]
        #else
        allCases
        #endif
    }()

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
        let action = defaults.string(forKey: key).flatMap(EpisodeSwipeAction.init(rawValue:)) ?? fallback
        return EpisodeSwipeAction.choices.contains(action) ? action : .none
    }
}

struct EpisodeSwipePickers: View {
    @Bindable var preferences: EpisodeSwipePreferences

    var body: some View {
        Picker("Swipe right", selection: $preferences.right) {
            ForEach(EpisodeSwipeAction.choices, id: \.self) { Text($0.title).tag($0) }
        }
        .accessibilityLabel("Swipe right")
        Picker("Swipe left", selection: $preferences.left) {
            ForEach(EpisodeSwipeAction.choices, id: \.self) { Text($0.title).tag($0) }
        }
        .accessibilityLabel("Swipe left")
    }
}

struct EpisodeSwipeLabel: Equatable, Sendable {
    let title: String
    let symbol: String

    static let play = Self(title: "Play", symbol: "play.fill")
    static let playNow = Self(title: "Play Now", symbol: "play.fill")
    static let playFromHere = Self(title: "Play from Here", symbol: "play.fill")
    static let add = Self(title: "Add to a Playlist…", symbol: "text.line.last.and.arrowtriangle.forward")

    static func star(_ starred: Bool) -> Self {
        starred ? .init(title: "Unstar", symbol: "star.slash") : .init(title: "Star", symbol: "star")
    }

    static func played(_ played: Bool) -> Self {
        played ? .init(title: "Mark Unplayed", symbol: "circle") : .init(title: "Mark Played", symbol: "checkmark.circle")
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

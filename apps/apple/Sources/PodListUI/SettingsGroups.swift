import SwiftUI

/// The groups every PodList client puts its settings in, in order. See
/// docs/design/product-behaviour.md.
enum SettingsGroup: String, CaseIterable, Identifiable, Hashable, Sendable {
    case playback, playlists, appearance, server, automation, help

    var id: Self { self }

    var title: String {
        switch self {
        case .playback: "Playback"
        case .playlists: "Playlists and Podcasts"
        case .appearance: "Appearance"
        case .server: "Server"
        case .automation: "Automation"
        case .help: "Help"
        }
    }

    var symbol: String {
        switch self {
        case .playback: "play.circle"
        case .playlists: "music.note.list"
        case .appearance: "paintbrush"
        case .server: "server.rack"
        case .automation: "terminal"
        case .help: "questionmark.circle"
        }
    }
}

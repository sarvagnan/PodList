import Foundation

public struct State: Codable, Equatable, Sendable {
    public var playlists: [Playlist]
    public var activePlaylistId: String
    public var episodeStates: [String: EpisodeState]
    public var views: [View]
    public var downloadRules: [DownloadRule]
    public var playbackSettings: PlaybackSettings
    public var audioSettings: AudioSettings?
    /// How Play behaves on every Device; a missing choice was never made (protocol v13).
    public var playChoices: PlayChoices?
    public var trash: [TrashedPlaylist]?
    public var trashDays: Int64?
    public var listeningLog: ListeningLog?
    /// How often every feed may be checked, in minutes; absent means 30 (protocol v8).
    public var feedRefreshMinutes: Int64?

    public init(playlists: [Playlist], activePlaylistId: String, episodeStates: [String: EpisodeState], views: [View], downloadRules: [DownloadRule], playbackSettings: PlaybackSettings, trash: [TrashedPlaylist]? = nil, trashDays: Int64? = nil, listeningLog: ListeningLog? = nil, feedRefreshMinutes: Int64? = nil, audioSettings: AudioSettings? = nil, playChoices: PlayChoices? = nil) {
        self.playlists = playlists
        self.activePlaylistId = activePlaylistId
        self.episodeStates = episodeStates
        self.views = views
        self.downloadRules = downloadRules
        self.playbackSettings = playbackSettings
        self.audioSettings = audioSettings
        self.playChoices = playChoices
        self.trash = trash
        self.trashDays = trashDays
        self.listeningLog = listeningLog
        self.feedRefreshMinutes = feedRefreshMinutes
    }
}

public let defaultPlaylistId = "default"
public typealias ListeningLog = [String: [String: Double]]

extension State {
    public static func initial(settings: PlaybackSettings = .init(speed: 1, skipIntro: 0, skipOutro: 0, volumeBoost: false)) -> State {
        State(playlists: [Playlist(id: defaultPlaylistId, name: "Default", isDefault: true, clearOnPlayed: true,
            entries: [], cursor: nil, history: [], timeline: [])], activePlaylistId: defaultPlaylistId,
            episodeStates: [:], views: [], downloadRules: [], playbackSettings: settings)
    }
}

/// The Library's synced feed check interval (protocol v8).
public enum FeedRefreshInterval {
    public static let choices: [Int64] = [30, 60, 120, 360, 720, 1440]
    public static let defaultMinutes: Int64 = 30
    /// Feeds are never checked more often than this, whatever the setting says.
    public static let minimumMinutes: Int64 = 30
    public static func minutes(_ state: State) -> Int64 { state.feedRefreshMinutes ?? defaultMinutes }
}

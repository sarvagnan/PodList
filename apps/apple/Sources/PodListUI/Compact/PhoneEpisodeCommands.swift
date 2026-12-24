#if os(iOS) || os(macOS)
/// Resolves and runs the phone's Episode edits for the row and details controls.
@MainActor
struct PhoneEpisodeCommands {
    let editing: PlaylistEditingModel?
    let playback: PlaybackController?

    enum Outcome: Equatable {
        case handled
        case choosePlaylist
        case download
        case unavailable(String)
    }

    static let busyMessage = "An edit is already in progress. Try again."

    var canEdit: Bool { editing?.busy == false }
    var canPlay: Bool { canEdit && playback != nil }

    /// `label` is what the control was called. Play from Here keeps the order, whatever Settings says now.
    func perform(_ action: EpisodeSwipeAction, for episode: BrowseEpisode, label: EpisodeSwipeLabel? = nil) async -> Outcome {
        guard let editing else { return .unavailable("The Library is unavailable.") }
        // A swipe or context menu may already be open when another edit starts.
        guard !editing.busy else { return .unavailable(Self.busyMessage) }
        let succeeded: Bool
        switch action {
        case .play:
            guard playback != nil else { return .unavailable("Playback is unavailable.") }
            if let playlistID = episode.playlistID {
                succeeded = label == .playFromHere
                    ? await editing.playFromHere(playlistID: playlistID, episodeID: episode.id)
                    : await editing.playRow([episode.id], playlistID: playlistID)
            } else {
                succeeded = await editing.add([episode.id], placement: .now) != nil
            }
        case .star:
            succeeded = await editing.setStar([episode.id], starred: !episode.starred)
        case .markPlayed:
            succeeded = await editing.markPlayed([episode.id], played: !episode.played)
        case .addToPlaylist:
            return .choosePlaylist
        case .download:
            return .download
        case .none:
            return .handled
        }
        // The Library status already presents edit errors and their Retry action.
        if succeeded || editing.error != nil { return .handled }
        return .unavailable("The Episode action could not be completed. Choose the Episode again.")
    }
}
#endif

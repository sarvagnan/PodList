import Foundation
import Observation
import PodListDomain

/// How long Trash keeps a deleted Playlist. `edit` names the saved draft and the Undo step.
enum TrashSetting {
    static let title = "Keep deleted Playlists"
    static let edit = "Keep Playlists in Trash"
}

/// Settings owns its drafts and feedback even when the Library window is closed.
@MainActor @Observable
final class GeneralSettingsEdits {
    var effects: AudioChoices
    private var savedEffects: AudioChoices
    var playback: PlaybackSettings
    var trashDays: Int64
    var feedRefreshMinutes: Int64
    private(set) var failures: [String: String] = [:]
    @ObservationIgnored private var pending: Task<Void, Never>?
    @ObservationIgnored private let drafts: PlaylistDrafts
    private var savedPlayback: PlaybackSettings
    private var savedTrashDays: Int64
    private var savedFeedRefreshMinutes: Int64
    private var pendingCount = 0

    init(playback: PlaybackSettings, effects: AudioChoices = AudioChoices(), trashDays: Int64, feedRefreshMinutes: Int64 = FeedRefreshInterval.defaultMinutes, drafts: PlaylistDrafts) {
        self.effects = effects; savedEffects = effects
        self.playback = playback; self.trashDays = trashDays; self.feedRefreshMinutes = feedRefreshMinutes
        savedPlayback = playback; savedTrashDays = trashDays; savedFeedRefreshMinutes = feedRefreshMinutes; self.drafts = drafts
        for field in [GeneralSettingsDraft.effectsField, GeneralSettingsDraft.playbackField, GeneralSettingsDraft.trashField, GeneralSettingsDraft.feedRefreshField] {
            guard let draft = drafts.generalSettings(field) else { continue }
            switch draft.change {
            case let .setAudioSettings(_, value): self.effects = value
            case let .setPlaybackSettings(value): self.playback = value
            case let .setTrashDays(value): self.trashDays = value
            case let .setFeedRefreshInterval(value): self.feedRefreshMinutes = value
            default: continue
            }
            for setting in draft.settings { failures[setting] = draft.recoveryMessage(for: setting) }
        }
    }

    func save(_ change: Change, setting: String, using editor: PlaylistEditingModel) {
        let original: Change = switch change {
        case .setAudioSettings: .setAudioSettings(subscriptionId: nil, settings: savedEffects)
        case .setPlaybackSettings: .setPlaybackSettings(settings: savedPlayback)
        case .setFeedRefreshInterval: .setFeedRefreshInterval(minutes: savedFeedRefreshMinutes)
        default: .setTrashDays(days: savedTrashDays)
        }
        var attempt = GeneralSettingsDraft(original: original, change: change, setting: setting)
        if let previous = drafts.generalSettings(attempt.field) {
            attempt = GeneralSettingsDraft(original: previous.original, change: change, setting: setting)
            attempt.settings = Array(Set(previous.settings + [setting])).sorted()
            attempt.failures = previous.failures
        }
        // Journal synchronously, including writes still waiting in our local queue.
        drafts.stage(attempt)
        let previous = pending
        pendingCount += 1
        pending = Task {
            await previous?.value
            defer { pendingCount -= 1 }
            let succeeded = await editor.edit([change], name: setting, reload: true)
            if succeeded {
                switch change {
                case let .setAudioSettings(_, value): savedEffects = value
                case let .setPlaybackSettings(value): savedPlayback = value
                case let .setTrashDays(value): savedTrashDays = value
                case let .setFeedRefreshInterval(value): savedFeedRefreshMinutes = value
                default: break
                }
            }
            guard drafts.generalSettings(attempt.field)?.id == attempt.id else { return }
            if succeeded {
                drafts.remove(attempt.field)
                failures[setting] = nil
                // Each playback change writes the complete draft, including any
                // previously failed playback fields.
                if case .setPlaybackSettings = change {
                    for field in ["Speed", "Skip Intro", "Skip Outro", "Volume Boost"] { failures[field] = nil }
                }
            } else {
                for setting in attempt.settings {
                    let message = "Could not save \(setting). \(editor.error ?? "Another Library edit is in progress.") Your draft is kept. Retry to save it."
                    attempt.failures[setting] = message
                    failures[setting] = message
                }
                drafts.stage(attempt)
            }
        }
    }

    func reconcile(effects: AudioChoices) {
        guard drafts.generalSettings(GeneralSettingsDraft.effectsField) == nil else { return }
        self.effects = effects; savedEffects = effects
    }

    func reconcile(playback: PlaybackSettings, trashDays: Int64) {
        guard pendingCount == 0 else { return }
        savedPlayback = playback; savedTrashDays = trashDays
        if drafts.generalSettings(GeneralSettingsDraft.playbackField) == nil { self.playback = playback }
        if drafts.generalSettings(GeneralSettingsDraft.trashField) == nil { self.trashDays = trashDays }
    }

    func reconcile(feedRefreshMinutes: Int64) {
        guard pendingCount == 0 else { return }
        savedFeedRefreshMinutes = feedRefreshMinutes
        if drafts.generalSettings(GeneralSettingsDraft.feedRefreshField) == nil { self.feedRefreshMinutes = feedRefreshMinutes }
    }

    func waitForPendingEdits() async { await pending?.value }
}

extension GeneralSettingsEdits {
    /// Settings' "Check feeds" field, starting from the Library's synced value.
    static func feedCheck(_ library: LibraryModel, drafts: PlaylistDrafts) -> GeneralSettingsEdits {
        GeneralSettingsEdits(playback: library.state.playbackSettings, trashDays: library.state.trashDays ?? 30,
                             feedRefreshMinutes: library.feedRefreshMinutes, drafts: drafts)
    }
    func saveFeedCheck(_ minutes: Int64, using editor: PlaylistEditingModel) {
        feedRefreshMinutes = minutes
        save(.setFeedRefreshInterval(minutes: minutes), setting: FeedCheckChoices.setting, using: editor)
    }
}

extension LibraryModel {
    /// The Library's synced feed check interval in minutes.
    var feedRefreshMinutes: Int64 { FeedRefreshInterval.minutes(state) }
}

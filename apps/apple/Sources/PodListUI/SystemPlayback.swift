import Foundation
import MediaPlayer
import PodListCore
#if os(iOS)
import AVFAudio
#endif
#if os(macOS)
import AppKit
#endif

public enum NowPlayingMapping {
    public static func info(_ value: PlaybackDisplay,
                            suggestionsEnabled: Bool = ActionDonations.isEnabled(
                                bundleIdentifier: Bundle.main.bundleIdentifier,
                                environment: ProcessInfo.processInfo.environment)) -> [String: Any] {
        var result: [String: Any] = [
            MPMediaItemPropertyTitle: value.title,
            MPMediaItemPropertyArtist: value.podcast,
            MPMediaItemPropertyAlbumTitle: value.podcast,
            MPNowPlayingInfoPropertyElapsedPlaybackTime: value.position,
            MPNowPlayingInfoPropertyPlaybackRate: value.playing && !value.buffering ? value.speed : 0.0,
            MPNowPlayingInfoPropertyDefaultPlaybackRate: value.speed,
            MPNowPlayingInfoPropertyMediaType: MPNowPlayingInfoMediaType.audio.rawValue,
            MPNowPlayingInfoPropertyExternalContentIdentifier: value.episodeID,
            // Now Playing is also an input to Siri learning, independently of AppIntent.donate().
            MPNowPlayingInfoPropertyExcludeFromSuggestions: !suggestionsEnabled
        ]
        if let duration = value.duration { result[MPMediaItemPropertyPlaybackDuration] = duration }
        if let index = value.chapterIndex {
            result[MPNowPlayingInfoPropertyChapterNumber] = index
            result[MPNowPlayingInfoPropertyChapterCount] = value.chapters.count
            result[MPMediaItemPropertyComments] = value.chapters[index].title
        }
        return result
    }
}

@MainActor final class SystemPlayback {
    private weak var controller: PlaybackController?
    private let center = MPNowPlayingInfoCenter.default()
    private let remote = MPRemoteCommandCenter.shared()
    private var targets: [(MPRemoteCommand, Any)] = []
    private var artworkURL: URL?
    private var artwork: MPMediaItemArtwork?
    private var artworkTask: Task<Void, Never>?
    private var latest: PlaybackDisplay?
    private var device: String?
    #if os(iOS)
    private var audioObservers: [NSObjectProtocol] = []

    private func observeOutput() {
        let notifications = NotificationCenter.default
        let session = AVAudioSession.sharedInstance()
        audioObservers.append(notifications.addObserver(forName: AVAudioSession.routeChangeNotification,
            object: session, queue: .main) { [weak self] note in
            guard let reason = note.userInfo?[AVAudioSessionRouteChangeReasonKey] as? UInt,
                  reason == AVAudioSession.RouteChangeReason.oldDeviceUnavailable.rawValue else { return }
            let before = (note.userInfo?[AVAudioSessionRouteChangePreviousRouteKey] as? AVAudioSessionRouteDescription)?.outputs.map(\.uid) ?? []
            let now = AVAudioSession.sharedInstance().currentRoute.outputs.map(\.uid)
            MainActor.assumeIsolated {
                // Headphones that carry the call now, and the sound again afterwards, aren't gone.
                if self?.controller?.interrupted != nil, Self.sameOutput(before, now) { return }
                self?.controller?.pauseForOutputChange()
            }
        })
        audioObservers.append(notifications.addObserver(forName: AVAudioSession.interruptionNotification,
            object: session, queue: .main) { [weak self] note in
            let type = (note.userInfo?[AVAudioSessionInterruptionTypeKey] as? UInt).flatMap(AVAudioSession.InterruptionType.init)
            let options = AVAudioSession.InterruptionOptions(rawValue: note.userInfo?[AVAudioSessionInterruptionOptionKey] as? UInt ?? 0)
            MainActor.assumeIsolated { self?.interruption(type, resumes: options.contains(.shouldResume)) }
        })
    }

    private func interruption(_ type: AVAudioSession.InterruptionType?, resumes: Bool) {
        switch type {
        case .began: pauses(.interruption)
        case .ended: if resumes { goesOn() } else { controller?.interrupted = nil }
        default: break
        }
    }
    #endif
    /// A call comes, or the computer goes to sleep.
    func pauses(_ reason: CoreResumeReason) { controller?.interrupt(reason) }
    func goesOn() {
        guard let controller, let reason = controller.interrupted else { return }
        controller.interrupted = nil
        controller.goOn(after: reason)
    }

    /// Bluetooth headphones have one name for music and another for calls: "00:11-tacl" and "00:11-tsco".
    nonisolated static func sameOutput(_ before: [String], _ now: [String]) -> Bool {
        func device(_ uid: String) -> String {
            for end in ["-tacl", "-tsco"] where uid.hasSuffix(end) { return String(uid.dropLast(end.count)) }
            return uid
        }
        return !Set(before.map(device)).isDisjoint(with: now.map(device))
    }

    #if os(macOS)
    private var sleepObservers: [NSObjectProtocol] = []
    /// AVPlayer would go on by itself after a wake, even when playback has moved away meanwhile.
    private func observeSleep() {
        let notifications = NSWorkspace.shared.notificationCenter
        sleepObservers = [
            notifications.addObserver(forName: NSWorkspace.willSleepNotification, object: nil, queue: .main) { [weak self] _ in
                MainActor.assumeIsolated { if self?.controller?.playing != nil { self?.pauses(.wake) } }
            },
            notifications.addObserver(forName: NSWorkspace.didWakeNotification, object: nil, queue: .main) { [weak self] _ in
                MainActor.assumeIsolated { self?.goesOn() }
            }
        ]
    }
    #endif
    init(controller: PlaybackController) {
        self.controller = controller
        #if os(iOS)
        observeOutput()
        #endif
        #if os(macOS)
        observeSleep()
        #endif
        remote.skipForwardCommand.preferredIntervals = [30]
        remote.skipBackwardCommand.preferredIntervals = [15]
        bind(remote.playCommand) { $0.play() }
        bind(remote.pauseCommand) { $0.pause() }
        bind(remote.togglePlayPauseCommand) { $0.toggle() }
        bind(remote.stopCommand) { $0.stop() }
        bind(remote.skipForwardCommand) { $0.skip(30) }
        bind(remote.skipBackwardCommand) { $0.skip(-15) }
        let position = remote.changePlaybackPositionCommand.addTarget { [weak self] event in
            guard let event = event as? MPChangePlaybackPositionCommandEvent else { return .commandFailed }
            let seconds = event.positionTime
            Task { @MainActor in PlayPress.$canAsk.withValue(false) { self?.controller?.seek(seconds) } }
            return .success
        }
        targets.append((remote.changePlaybackPositionCommand, position))
        // Keyboard ⏩/⏪ and headset next/previous arrive as track commands. As on Android, they skip
        // within the Episode rather than changing Entries.
        bind(remote.nextTrackCommand) { $0.skip(30) }
        bind(remote.previousTrackCommand) { $0.skip(-15) }
        update(nil)
    }
    private func bind(_ command: MPRemoteCommand, action: @escaping @MainActor (PlaybackController) -> Void) {
        let target = command.addTarget { [weak self] _ in
            Task { @MainActor in
                guard let controller = self?.controller else { return }
                // No question fits on a headphone button.
                PlayPress.$canAsk.withValue(false) { action(controller) }
            }
            return .success
        }
        targets.append((command, target))
    }
    /// While this Device controls another, this shows that one's Episode and names it, though no sound
    /// comes from here: the system sends the media keys to the app that says it plays, and Pause is only
    /// sent to one that does.
    func update(_ value: PlaybackDisplay?, on device: String? = nil) {
        latest = value; self.device = device
        for (command, _) in targets { command.isEnabled = value != nil }
        guard let value else {
            center.nowPlayingInfo = nil; center.playbackState = .stopped
            artworkTask?.cancel(); artworkURL = nil; artwork = nil; return
        }
        if artworkURL != value.artwork {
            artworkURL = value.artwork; artwork = nil; artworkTask?.cancel()
            if let url = value.artwork, ["http", "https"].contains(url.scheme ?? "") {
                artworkTask = Task { [weak self] in
                    guard let image = await ArtworkImages.shared.image(url, size: .large),
                          !Task.isCancelled, let self, self.artworkURL == url else { return }
                    self.artwork = Self.artwork(image)
                    self.publish()
                }
            }
        }
        publish()
    }
    /// MediaPlayer calls the request handler on its own queue, so it must not be main-actor isolated.
    /// The image is immutable here; the handler only returns this retained image.
    nonisolated private static func artwork(_ image: PlatformImage) -> MPMediaItemArtwork {
        return MPMediaItemArtwork(boundsSize: image.size) { @Sendable _ in image }
    }
    private func publish() {
        guard let latest else { return }
        var info = NowPlayingMapping.info(latest)
        if let device { info[MPMediaItemPropertyArtist] = "\(latest.podcast) · on \(device)" }
        if let artwork { info[MPMediaItemPropertyArtwork] = artwork }
        center.nowPlayingInfo = info
        center.playbackState = latest.playing ? .playing : .paused
    }
    func close() {
        #if os(macOS)
        for observer in sleepObservers { NSWorkspace.shared.notificationCenter.removeObserver(observer) }
        sleepObservers.removeAll()
        #endif
        #if os(iOS)
        for observer in audioObservers { NotificationCenter.default.removeObserver(observer) }
        audioObservers.removeAll()
        #endif
        targets.forEach { $0.0.removeTarget($0.1) }; targets = []
        artworkTask?.cancel(); center.nowPlayingInfo = nil; center.playbackState = .stopped
    }
}

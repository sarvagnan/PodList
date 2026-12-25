import Foundation
import AVFoundation
import AudioToolbox
import PodListDomain

@MainActor
public protocol PlayerAudio: AnyObject {
    var position: Double { get }
    var duration: Double? { get }
    var isPlaying: Bool { get }
    /// Called when something happens. The receiver reads the Position at once, and takes the
    /// event to follow every command given so far except a seek that hasn't returned.
    var event: (@MainActor (PlayerAudioEvent) -> Void)? { get set }
    func load(_ url: URL, position: Double, speed: Double, boost: Bool, play: Bool)
    func play(speed: Double)
    func pause()
    func seek(_ position: Double) async
    func cancelPendingSeek()
    func stop()
    func configure(_ effects: ResolvedAudio)
    var speechBoundaries: [Double] { get }
    var trimmedSeconds: Double { get }
    func refreshContextPreference()
    /// After `load` without playing: whether sound could start at once, by then.
    func getReady(within limit: Duration) async -> Bool
}
extension PlayerAudio {
    public func cancelPendingSeek() {}
    public func configure(_ effects: ResolvedAudio) {}
    public var speechBoundaries: [Double] { [] }
    public var trimmedSeconds: Double { 0 }
    public func refreshContextPreference() {}
    public func getReady(within limit: Duration) async -> Bool { true }
}
public enum PlayerAudioEvent: Sendable { case tick, playing, waiting, paused, discontinuity, ended, failure }
public struct PlayerClock: Sendable {
    public var now: @Sendable () -> Int64
    public var uptime: @Sendable () -> Double
    public var offset: @Sendable (Int64) -> Int
    public init(now: @escaping @Sendable () -> Int64 = { Int64(Date().timeIntervalSince1970 * 1000) },
                uptime: @escaping @Sendable () -> Double = { ProcessInfo.processInfo.systemUptime },
                offset: @escaping @Sendable (Int64) -> Int = { -TimeZone.current.secondsFromGMT(for: Date(timeIntervalSince1970: Double($0) / 1000)) / 60 }) {
        self.now = now; self.uptime = uptime; self.offset = offset
    }
}

/// The adapter emits discontinuities for buffering, external seeks and rate changes. All state
/// decisions and durable writes belong to PlaybackController, never an AVFoundation callback.
@MainActor
public final class AVPlayerAudio: PlayerAudio {
    private let player: AVPlayer
    private var timeToken: Any?
    private var statusObservation: NSKeyValueObservation?
    private var controlObservation: NSKeyValueObservation?
    private var rateObservation: NSKeyValueObservation?
    private var notifications: [NSObjectProtocol] = []
    private var effects: ResolvedAudio?
    #if os(macOS)
    /// Plays the current file instead of `player` while the prototype is switched on.
    private(set) var rendered: SampleBufferAudio?
    var sampleBuffers: @MainActor () -> Bool = { SampleBufferAudio.enabled }
    private var timeline: PauseTimeline?
    private var trimmedByRate = 0.0
    public var trimmedSeconds: Double { rendered?.trimmedSeconds ?? trimmedByRate }
    private var trimStart: Double?
    private func measureTrim() {
        defer { trimStart = nil }
        guard let start = trimStart, Double(player.rate) > requestedSpeed else { return }
        let delta = position - start
        if delta > 0 { trimmedByRate += delta * (1 - requestedSpeed / Double(player.rate)) }
    }
    private var trimToken: Any?
    private var detecting = ContextReplay.enabled
    public var speechBoundaries: [Double] { rendered?.speechBoundaries ?? timeline?.boundaries ?? [] }
    public func refreshContextPreference() {
        guard detecting != ContextReplay.enabled, let current = effects else { return }
        effects = nil
        configure(current)
    }
    private func resetTiming() {
        measureTrim()
        if let trimToken { player.removeTimeObserver(trimToken) }
        trimToken = nil
        timeline = nil
        if requestedPlayback, player.rate > 0, player.rate != Float(requestedSpeed) {
            player.rate = Float(requestedSpeed)
        }
    }
    private func updateTrimRate() {
        guard requestedPlayback, player.rate > 0, let timeline else { return }
        measureTrim()
        let target = Float(timeline.rate(at: position, preferred: requestedSpeed))
        if player.rate != target { player.rate = target }
        if Double(target) > requestedSpeed { trimStart = position }
    }
    #endif
    private var updatingEffects: Task<Void, Never>?
    private var preparing: Task<Void, Never>?
    private var generation = UUID()
    private var requestedPosition = 0.0
    private var requestedSpeed = 1.0
    private var requestedPlayback = false
    private var activeSeeks = 0
    public var event: (@MainActor (PlayerAudioEvent) -> Void)?
    public var position: Double {
        #if os(macOS)
        if let rendered { return rendered.position }
        #endif
        // Without an item the player's own time is zero, not where this load will start.
        if activeSeeks > 0 || player.currentItem == nil { return max(0, requestedPosition) }
        let value = player.currentTime().seconds
        return value.isFinite ? max(0, value) : 0
    }
    public var duration: Double? {
        #if os(macOS)
        if let rendered { return rendered.duration }
        #endif
        guard let seconds = player.currentItem?.duration.seconds, seconds.isFinite, seconds > 0 else { return nil }
        return seconds
    }
    public var isPlaying: Bool {
        #if os(macOS)
        if let rendered { return rendered.isPlaying }
        #endif
        return player.timeControlStatus == .playing
    }

    public convenience init() { self.init(player: AVPlayer()) }

    init(player: AVPlayer) {
        self.player = player
        player.automaticallyWaitsToMinimizeStalling = true
        timeToken = player.addPeriodicTimeObserver(forInterval: CMTime(seconds: 0.5, preferredTimescale: 600), queue: .main) { [weak self] _ in
            Task { @MainActor in
                guard let self, self.activeSeeks == 0, self.player.currentItem != nil else { return }
                self.event?(.tick)
            }
        }
        controlObservation = player.observe(\.timeControlStatus, options: [.new]) { [weak self] _, _ in
            Task { @MainActor in
                // Unloading also pauses the player. That says nothing about the next item.
                guard let self, self.player.currentItem != nil else { return }
                switch self.player.timeControlStatus {
                case .playing: self.event?(.playing)
                case .waitingToPlayAtSpecifiedRate: self.event?(.waiting)
                case .paused: self.event?(.paused)
                @unknown default: break
                }
            }
        }
        rateObservation = player.observe(\.rate, options: [.new]) { [weak self] _, _ in
            Task { @MainActor in
                guard let self, self.player.currentItem != nil else { return }
                self.event?(.discontinuity)
            }
        }
    }
    isolated deinit {
        if let timeToken { player.removeTimeObserver(timeToken) }
        #if os(macOS)
        if let trimToken { player.removeTimeObserver(trimToken) }
        #endif
        notifications.forEach(NotificationCenter.default.removeObserver)
        preparing?.cancel()
    }
    // Downloads have hashed .audio names. AVFoundation needs a container
    // hint for those URLs, even when Core Audio can read the file header.
    @concurrent nonisolated static func storedMIMEType(_ url: URL) async -> String? {
        guard url.isFileURL, url.pathExtension == "audio" else { return nil }
        var handle: AudioFileID?
        guard AudioFileOpenURL(url as CFURL, .readPermission, 0, &handle) == noErr, let handle else { return nil }
        defer { AudioFileClose(handle) }
        var format: AudioFileTypeID = 0
        var size = UInt32(MemoryLayout.size(ofValue: format))
        guard AudioFileGetProperty(handle, kAudioFilePropertyFileFormat, &size, &format) == noErr else { return nil }
        switch format {
        case kAudioFileMP3Type, kAudioFileMP2Type, kAudioFileMP1Type: return "audio/mpeg"
        case kAudioFileM4AType, kAudioFileMPEG4Type: return "audio/mp4"
        case kAudioFileAAC_ADTSType: return "audio/aac"
        case kAudioFileWAVEType: return "audio/wav"
        case kAudioFileAIFFType, kAudioFileAIFCType: return "audio/aiff"
        case kAudioFileFLACType: return "audio/flac"
        case kAudioFileCAFType: return "audio/x-caf"
        default: return nil
        }
    }

    static func item(for url: URL) async -> AVPlayerItem {
        guard url.isFileURL, let mime = await storedMIMEType(url) else { return AVPlayerItem(url: url) }
        return AVPlayerItem(asset: AVURLAsset(url: url, options: [AVURLAssetOverrideMIMETypeKey: mime]))
    }

    #if os(macOS)
    private func render(_ url: URL, position: Double, speed: Double, boost: Bool, play: Bool) {
        let audio = SampleBufferAudio(volume: player.isMuted ? 0 : player.volume)
        requestedSpeed = speed
        rendered = audio
        audio.event = { [weak self, weak audio] event in
            guard let self, let audio, self.rendered === audio else { return }
            guard case .failure = event else { self.event?(event); return }
            // AVPlayer takes over where the prototype stopped.
            let position = audio.position, play = audio.requestedPlayback
            self.prepare(url, position: position, speed: self.requestedSpeed, boost: boost, play: play)
        }
        audio.load(url, position: position, speed: speed, effects: effects, boost: boost, play: play)
    }
    #endif

    public func load(_ url: URL, position: Double, speed: Double, boost: Bool, play: Bool) {
        #if os(macOS)
        // Streams stay with AVPlayer. The prototype decodes with AVAssetReader, which only reads files.
        if url.isFileURL, sampleBuffers() {
            stop()
            render(url, position: position, speed: speed, boost: boost, play: play)
            return
        }
        #endif
        prepare(url, position: position, speed: speed, boost: boost, play: play)
    }

    private func prepare(_ url: URL, position: Double, speed: Double, boost: Bool, play: Bool) {
        stop()
        let token = generation
        requestedPosition = position; requestedSpeed = speed; requestedPlayback = play
        // Restoring a paused bar performs no network IO. Prepare only when Play is requested.
        preparing = Task { [weak self] in
            guard let self else { return }
            let item = await Self.item(for: url)
            guard !Task.isCancelled, self.generation == token else { return }
            item.audioTimePitchAlgorithm = .timeDomain
            // A preference can arrive while AVFoundation is loading audio tracks.
            // Do not install an item with choices from a superseded preparation.
            var applied: ResolvedAudio?
            repeat {
                applied = self.effects
                await self.attachEffects(item, legacyBoost: boost)
            } while !Task.isCancelled && self.effects != applied
            guard !Task.isCancelled, self.generation == token else { return }
            self.statusObservation = item.observe(\.status, options: [.new]) { [weak self, weak item] _, _ in
                Task { @MainActor in
                    guard let self, self.generation == token, item?.status == .failed else { return }
                    self.event?(.failure)
                }
            }
            // Delivered on the main queue. Another hop could let a seek or pause overtake the end.
            self.notifications = [
                NotificationCenter.default.addObserver(forName: .AVPlayerItemDidPlayToEndTime, object: item, queue: .main) { [weak self] _ in
                    MainActor.assumeIsolated { guard self?.generation == token else { return }; self?.event?(.ended) }
                },
                NotificationCenter.default.addObserver(forName: .AVPlayerItemFailedToPlayToEndTime, object: item, queue: .main) { [weak self] _ in
                    MainActor.assumeIsolated { guard self?.generation == token else { return }; self?.event?(.failure) }
                },
                NotificationCenter.default.addObserver(forName: .AVPlayerItemTimeJumped, object: item, queue: .main) { [weak self] _ in
                    MainActor.assumeIsolated { guard self?.generation == token else { return }; self?.event?(.discontinuity) }
                }
            ]
            self.player.replaceCurrentItem(with: item)
            self.activeSeeks += 1
            self.player.seek(to: CMTime(seconds: self.requestedPosition, preferredTimescale: 600), toleranceBefore: .zero, toleranceAfter: .zero) { [weak self] finished in
                Task { @MainActor in
                    guard let self, self.generation == token else { return }
                    self.activeSeeks = max(0, self.activeSeeks - 1)
                    guard finished, self.activeSeeks == 0 else { return }
                    if self.requestedPlayback { self.play(speed: self.requestedSpeed) }
                }
            }
        }
    }
    private func attachEffects(_ item: AVPlayerItem, legacyBoost: Bool) async {
        #if os(macOS)
        if let effects {
            resetTiming()
            let timing = effects.trimSilence != .off || detecting ? PauseTimeline(effects.trimSilence.level) : nil
            if effects.normalizeVolume || effects.monoAudio || effects.enhanceSpeech != .off || timing != nil {
                await AudioProcessing.attach(to: item, effects: effects, timeline: timing)
                guard !Task.isCancelled else { return }
                timeline = timing
                if effects.trimSilence != .off {
                    trimToken = player.addPeriodicTimeObserver(forInterval: CMTime(value: 1, timescale: 60), queue: .main) { [weak self] _ in
                        MainActor.assumeIsolated { self?.updateTrimRate() }
                    }
                }
            } else if effects.volumeBoost {
                await VolumeBoost.attach(to: item)
            } else {
                item.audioMix = nil
            }
            return
        }
        #endif
        if legacyBoost { await VolumeBoost.attach(to: item) }
    }

    public func getReady(within limit: Duration) async -> Bool {
        let deadline = ContinuousClock.now + limit, token = generation
        while !Task.isCancelled, generation == token, ContinuousClock.now < deadline {
            #if os(macOS)
            // A stored file, which needs no buffer.
            if let rendered, rendered.duration != nil { return true }
            #endif
            if let item = player.currentItem {
                if item.status == .failed { return false }
                if item.status == .readyToPlay, activeSeeks == 0, item.isPlaybackLikelyToKeepUp || item.isPlaybackBufferFull { return true }
            }
            do { try await Task.sleep(for: .milliseconds(50)) } catch { return false }
        }
        return false
    }

    public func configure(_ next: ResolvedAudio) {
        #if os(macOS)
        guard effects != next || detecting != ContextReplay.enabled else { return }
        detecting = ContextReplay.enabled
        effects = next
        updatingEffects?.cancel()
        rendered?.configure(next)
        guard let item = player.currentItem else { return }
        updatingEffects = Task { [weak self] in
            await self?.attachEffects(item, legacyBoost: next.volumeBoost)
        }
        #endif
    }
    public func play(speed: Double) {
        #if os(macOS)
        measureTrim()
        #endif
        requestedSpeed = speed; requestedPlayback = true
        #if os(macOS)
        if let rendered { rendered.play(speed: speed); return }
        #endif
        if player.currentItem != nil { player.playImmediately(atRate: Float(speed)) }
    }
    public func pause() {
        #if os(macOS)
        measureTrim()
        #endif
        requestedPlayback = false; player.pause()
        #if os(macOS)
        rendered?.pause()
        #endif
    }
    public func cancelPendingSeek() {
        player.currentItem?.cancelPendingSeeks()
    }
    public func seek(_ position: Double) async {
        #if os(macOS)
        measureTrim()
        #endif
        requestedPosition = position
        #if os(macOS)
        if let rendered { await rendered.seek(position); return }
        #endif
        guard player.currentItem != nil else { return }
        let token = generation
        activeSeeks += 1
        let finished = await withCheckedContinuation { continuation in
            player.seek(to: CMTime(seconds: position, preferredTimescale: 600), toleranceBefore: .zero, toleranceAfter: .zero) { finished in
                continuation.resume(returning: finished)
            }
        }
        if generation == token {
            activeSeeks = max(0, activeSeeks - 1)
            if finished, activeSeeks == 0, requestedPlayback {
                player.playImmediately(atRate: Float(requestedSpeed))
            }
        }
    }
    public func stop() {
        #if os(macOS)
        resetTiming()
        trimmedByRate = 0
        rendered?.stop(); rendered = nil
        #endif
        updatingEffects?.cancel(); updatingEffects = nil
        generation = UUID(); activeSeeks = 0; requestedPlayback = false; preparing?.cancel(); preparing = nil
        statusObservation = nil
        notifications.forEach(NotificationCenter.default.removeObserver); notifications = []
        player.currentItem?.cancelPendingSeeks()
        player.pause(); player.replaceCurrentItem(with: nil)
    }
}

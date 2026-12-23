#if os(macOS)
import AVFoundation
import PodListAudio
import PodListDomain
import Synchronization
import os

/// Which source second each output frame plays. Output time only moves forward, also across seeks,
/// so a clock reading from before a jump is never read as a place after it.
struct RenderedTimeline: Sendable {
    struct Piece: Equatable, Sendable {
        var at: Int64
        var frames: Int64
        var start, end: Double
        /// Source seconds of pauses removed before this piece.
        let skipped: Double
        var pace: Double { (end - start) / Double(frames) }
    }
    private(set) var pieces: [Piece] = []
    private var origin = 0.0
    private var skipped = 0.0
    /// Where the next piece begins, unless a pause was removed.
    private var expected = 0.0

    mutating func restart(at source: Double, skipped: Double) {
        pieces = []; origin = source; expected = source; self.skipped = skipped
    }

    mutating func append(at output: Int64, frames: Int64, start: Double, end: Double) {
        guard frames > 0 else { return }
        if start - expected > 1e-4 { skipped += start - expected }
        expected = end
        let next = Piece(at: output, frames: frames, start: start, end: end, skipped: skipped)
        if let last = pieces.last, last.at + last.frames == output, abs(last.end - start) < 1e-6,
           abs(last.pace - next.pace) < 1e-9 {
            pieces[pieces.count - 1].frames += frames
            pieces[pieces.count - 1].end = end
        } else { pieces.append(next) }
    }

    /// Drops everything from `output` on and returns the source second that was due there.
    mutating func cut(at output: Int64) -> Double {
        let source = source(at: output)
        skipped = skipped(at: output)
        pieces.removeAll { $0.at >= output }
        if let last = pieces.last, last.at + last.frames > output {
            pieces[pieces.count - 1].frames = output - last.at
            pieces[pieces.count - 1].end = source
        }
        expected = source
        return source
    }

    mutating func forget(before output: Int64) {
        guard let heard = pieces.lastIndex(where: { $0.at <= output }), heard > 0 else { return }
        pieces.removeFirst(heard)
    }

    func source(at output: Int64) -> Double {
        guard let piece = pieces.last(where: { $0.at <= output }) else { return pieces.first?.start ?? origin }
        return piece.start + piece.pace * Double(min(max(0, output - piece.at), piece.frames))
    }

    func skipped(at output: Int64) -> Double {
        pieces.last { $0.at <= output }?.skipped ?? pieces.first?.skipped ?? skipped
    }
}

/// What the shared renderer applies. Nothing else in this path changes speed, pauses or effects.
struct RenderedSettings: Equatable, Sendable {
    var speed = 1.0
    var trim: Int32 = 0
    var normalize = false
    var speech: Int32 = 0
    var mono = false
    var boost = false

    mutating func apply(_ effects: ResolvedAudio) {
        trim = effects.trimSilence.level
        normalize = effects.normalizeVolume
        speech = effects.enhanceSpeech == .strong ? 2 : effects.enhanceSpeech == .light ? 1 : 0
        mono = effects.monoAudio
        boost = effects.volumeBoost
    }
}

enum SampleBufferFailure: Error { case noAudio, format, decode(any Error), render(any Error) }

/// Decodes a file, runs the shared renderer and keeps the system's audio queue full.
///
/// Everything mutable belongs to `queue`, except the timeline, which the main actor reads for the
/// Position. The synchronizer stays at rate 1: the renderer has already applied the speed.
private final class SampleFeeder: @unchecked Sendable {
    static let packet = 2048
    /// On the built-in output the system refuses to replace audio due within about 0.3 seconds.
    static let notice = 0.4
    let renderer = AVSampleBufferAudioRenderer()
    let synchronizer = AVSampleBufferRenderSynchronizer()
    let rate: Int32
    let timeline = Mutex(RenderedTimeline())
    let health = Mutex(SampleBufferAudio.Health())
    let timing: PauseTimeline?
    /// The output time after the last frame, once the whole file is queued.
    let finish = Mutex<Int64?>(nil)
    /// Both run on `queue`.
    var failed: (@Sendable (SampleBufferFailure) -> Void)?
    /// The queued audio could not be replaced in place. Start again from the audible Position.
    var lost: (@Sendable () -> Void)?
    /// Runs on the main queue.
    var ended: (@MainActor @Sendable () -> Void)?
    var capture: (@Sendable (Int64, [Float]) -> Void)?

    private let queue = DispatchQueue(label: "app.podlist.sample-buffer-audio", qos: .userInitiated)
    private let asset: AVAsset
    private let track: AVAssetTrack
    private let channels: Int
    private let format: CMAudioFormatDescription
    private let stream: OpaquePointer
    private let analyzer: OpaquePointer?
    private var settings: RenderedSettings
    private var reader: AVAssetReader?
    private var decoder: AVAssetReaderTrackOutput?
    private var input: [Float] = []
    private var taken = 0
    /// Source second before which rendered audio only warms up the effects.
    private var audible = 0.0
    private var next: Int64 = 0
    private var began: Int64 = 0
    private var drained = false
    private var epoch = 0
    private var splicing = false
    private var queued: [(at: Int64, pcm: [Float])] = []
    private var tail: [Float] = []
    private var endToken: Any?

    @MainActor init(asset: AVAsset, settings: RenderedSettings, timing: PauseTimeline?) async throws {
        guard let track = try await asset.loadTracks(withMediaType: .audio).first,
              let source = try await track.load(.formatDescriptions).first?.audioStreamBasicDescription
        else { throw SampleBufferFailure.noAudio }
        self.asset = asset; self.track = track; self.settings = settings; self.timing = timing
        rate = Int32(source.mSampleRate); channels = source.mChannelsPerFrame == 1 ? 1 : 2
        var pcm = AudioStreamBasicDescription(
            mSampleRate: Double(rate), mFormatID: kAudioFormatLinearPCM,
            mFormatFlags: kAudioFormatFlagIsFloat | kAudioFormatFlagIsPacked,
            mBytesPerPacket: UInt32(4 * channels), mFramesPerPacket: 1, mBytesPerFrame: UInt32(4 * channels),
            mChannelsPerFrame: UInt32(channels), mBitsPerChannel: 32, mReserved: 0)
        var made: CMAudioFormatDescription?
        CMAudioFormatDescriptionCreate(allocator: nil, asbd: &pcm, layoutSize: 0, layout: nil, magicCookieSize: 0,
                                       magicCookie: nil, extensions: nil, formatDescriptionOut: &made)
        guard let made, let stream = pl_stream_create(rate, Int32(channels)) else { throw SampleBufferFailure.format }
        format = made; self.stream = stream
        analyzer = timing == nil ? nil : pl_create(rate, Int32(channels))
        synchronizer.addRenderer(renderer)
    }

    deinit { pl_stream_destroy(stream); pl_destroy(analyzer) }

    func time(_ frame: Int64) -> CMTime { CMTime(value: frame, timescale: rate) }
    var now: Int64 { synchronizer.currentTime().convertScale(rate, method: .roundHalfAwayFromZero).value }

    /// Starts over at `position`. Resumes with the output time the clock must be set to.
    func restart(at position: Double, _ settings: RenderedSettings) async -> Int64 {
        await withCheckedContinuation { done in
            queue.async { [self] in
                epoch += 1; splicing = false; self.settings = settings
                renderer.stopRequestingMediaData(); renderer.flush()
                clearEnd(); queued = []; tail = []
                let skipped = timeline.withLock { $0.skipped(at: now) }
                next = max(next, now) + Int64(rate)
                timeline.withLock { $0.restart(at: position, skipped: skipped) }
                let base = next
                began = base
                let opened = open(at: position)
                // The clock would run on past an empty queue.
                if opened { fill { !self.renderer.hasSufficientMediaDataForReliablePlaybackStart } }
                done.resume(returning: base)
                if opened { feed() }
            }
        }
    }

    /// Applies settings to what is queued but not yet audible, without stopping the clock.
    func change(_ settings: RenderedSettings) {
        queue.async { [self] in
            self.settings = settings
            guard !splicing else { return } // The pending splice reads the latest settings.
            replace(notice: Self.notice, asked: now)
        }
    }

    func close() {
        queue.async { [self] in
            epoch += 1; drained = true
            renderer.stopRequestingMediaData(); renderer.flush()
            reader?.cancelReading(); reader = nil; decoder = nil
            clearEnd()
        }
    }

    // MARK: On the queue

    private func replace(notice: Double, asked: Int64) {
        let due = now + Int64(notice * Double(rate))
        guard let cut = queued.first(where: { $0.at >= due })?.at else {
            // Too little is queued to replace. What follows it gets the new settings.
            splicing = false
            configure()
            if !drained { feed() }
            return
        }
        splicing = true
        let epoch = epoch
        renderer.stopRequestingMediaData()
        renderer.flush(fromSourceTime: time(cut)) { [weak self] flushed in
            guard let self else { return }
            queue.async {
                guard self.epoch == epoch else { return }
                if flushed { self.splice(at: cut, asked: asked); return }
                self.health.withLock { $0.refused += 1 }
                if notice < 2 * Self.notice { self.replace(notice: 2 * Self.notice, asked: asked) }
                else { self.splicing = false; self.lost?() }
            }
        }
    }

    private func splice(at cut: Int64, asked: Int64) {
        splicing = false
        clearEnd()
        let source = timeline.withLock { $0.cut(at: cut) }
        tail = queued.filter { $0.at >= cut }.flatMap(\.pcm)
        queued.removeAll { $0.at >= cut }
        next = cut
        // The normalizer needs a moment to find its level again. Without that the change would jump.
        if open(at: source, lead: settings.normalize || settings.speech > 0 ? 2 : 0) { feed() }
        health.withLock { $0.splices.append(Double(cut - asked) / Double(rate)) }
    }

    private func configure() {
        pl_stream_speed(stream, settings.speed)
        pl_stream_trim(stream, settings.trim)
        pl_stream_effects(stream, settings.normalize ? 1 : 0, settings.speech, settings.mono ? 1 : 0,
                          settings.boost ? 1 : 0)
    }

    private func open(at position: Double, lead: Double = 0) -> Bool {
        reader?.cancelReading()
        input = []; taken = 0; drained = false; audible = position
        let from = max(0, position - lead)
        do {
            let reader = try AVAssetReader(asset: asset)
            let decoder = AVAssetReaderTrackOutput(track: track, outputSettings: [
                AVFormatIDKey: kAudioFormatLinearPCM, AVSampleRateKey: rate, AVNumberOfChannelsKey: channels,
                AVLinearPCMBitDepthKey: 32, AVLinearPCMIsFloatKey: true,
                AVLinearPCMIsBigEndianKey: false, AVLinearPCMIsNonInterleaved: false
            ])
            decoder.alwaysCopiesSampleData = false
            reader.add(decoder)
            reader.timeRange = CMTimeRange(start: CMTime(seconds: from, preferredTimescale: rate), duration: .positiveInfinity)
            guard reader.startReading() else { throw reader.error ?? SampleBufferFailure.format }
            self.reader = reader; self.decoder = decoder
        } catch { failed?(.decode(error)); drained = true; return false }
        configure()
        if let analyzer { pl_reset(analyzer) }
        // The first block can begin on either side of the requested time.
        let first = decode() ?? from
        taken = min(input.count / channels, max(0, Int(((from - first) * Double(rate)).rounded())))
        pl_stream_reset(stream, first + Double(taken) / Double(rate))
        return true
    }

    /// Reads the next decoded block and returns its source time, or nil at the end.
    private func decode() -> Double? {
        input.removeAll(keepingCapacity: true); taken = 0
        while let sample = decoder?.copyNextSampleBuffer() {
            guard let data = sample.dataBuffer, sample.numSamples > 0 else { continue }
            let at = sample.presentationTimeStamp.seconds, frames = sample.numSamples
            input = [Float](unsafeUninitializedCapacity: frames * channels) { buffer, count in
                let bytes = frames * channels * 4
                count = CMBlockBufferCopyDataBytes(data, atOffset: 0, dataLength: bytes,
                                                   destination: buffer.baseAddress!) == noErr ? frames * channels : 0
            }
            guard !input.isEmpty else { continue }
            if let analyzer, let timing {
                _ = pl_analyze(analyzer, input, nil, Int32(frames), at, timing.strength)
                timing.record(since: pl_since(analyzer), through: at + Double(frames) / Double(rate), onset: pl_onset(analyzer))
            }
            return at
        }
        return nil
    }

    private func feed() {
        fill { true }
        guard !drained else { return }
        renderer.requestMediaDataWhenReady(on: queue) { [weak self] in self?.fill { true } }
    }

    private func fill(while wanted: () -> Bool) {
        guard !splicing else { return }
        while !drained, renderer.isReadyForMoreMediaData, wanted() {
            if renderer.status == .failed {
                drained = true; renderer.stopRequestingMediaData()
                failed?(.render(renderer.error ?? SampleBufferFailure.format)); return
            }
            guard let sample = render() else { return }
            renderer.enqueue(sample)
        }
    }

    /// One packet of output, or nil at the end of the file.
    private func render() -> CMSampleBuffer? {
        let now = now, running = synchronizer.rate > 0
        if running, next < now {
            // Decoding fell behind. Move the rest later, so that it plays after a gap instead of being dropped.
            health.withLock { $0.late += 1 }
            next = now + Int64(rate) / 20
        }
        var pieces: [(Int64, Double, Double)] = []
        var frames = 0
        let pcm = [Float](unsafeUninitializedCapacity: Self.packet * channels) { buffer, count in
            while frames < Self.packet {
                var source = (0.0, 0.0)
                let out = buffer.baseAddress! + frames * channels
                var made = withUnsafeMutablePointer(to: &source) {
                    $0.withMemoryRebound(to: Double.self, capacity: 2) {
                        Int(pl_stream_read(stream, out, nil, Int32(Self.packet - frames), $0))
                    }
                }
                guard made > 0 else {
                    if pl_stream_ended(stream) != 0 { break }
                    guard write() else { break }
                    continue
                }
                if source.0 < audible {
                    let early = min(made, Int(((audible - source.0) / max(source.1 - source.0, 1e-9) * Double(made)).rounded()))
                    source.0 += (source.1 - source.0) * Double(early) / Double(made)
                    made -= early
                    if early > 0, made > 0 { memmove(out, out + early * channels, made * channels * 4) }
                    guard made > 0 else { continue }
                }
                pieces.append((Int64(made), source.0, source.1))
                frames += made
            }
            count = frames * channels
        }
        guard frames > 0 else { drain(); return nil }
        let at = next
        let mixed = crossfade(pcm)
        guard let sample = sample(mixed, frames, at) else { drain(); failed?(.format); return nil }
        next += Int64(frames)
        timeline.withLock {
            var output = at
            for (count, start, end) in pieces { $0.append(at: output, frames: count, start: start, end: end); output += count }
            $0.forget(before: now)
        }
        while let first = queued.first, first.at + Int64(first.pcm.count / channels) < now { queued.removeFirst() }
        queued.append((at, mixed))
        capture?(at, mixed)
        // The queue is still filling for the first moments.
        if running, now > began + Int64(rate) { health.withLock { $0.lead = min($0.lead, Double(at - now) / Double(rate)) } }
        health.withLock { $0.ahead = max($0.ahead, Double(next - max(now, queued[0].at)) / Double(rate)) }
        return sample
    }

    /// Offers decoded audio to the renderer. False only after a failure.
    private func write() -> Bool {
        if taken * channels >= input.count, decode() == nil {
            if let reader, reader.status == .failed {
                failed?(.decode(reader.error ?? SampleBufferFailure.format))
                return false
            }
            pl_stream_finish(stream)
            return true
        }
        let left = input.count / channels - taken
        taken += input.withUnsafeBufferPointer {
            Int(pl_stream_write(stream, $0.baseAddress! + taken * channels, nil, Int32(left)))
        }
        return true
    }

    /// Joins new audio to the old audio that was due at the same moment, over 5 ms.
    private func crossfade(_ pcm: [Float]) -> [Float] {
        guard !tail.isEmpty else { return pcm }
        defer { tail = [] }
        var pcm = pcm
        let length = min(Int(rate) / 200, pcm.count / channels, tail.count / channels)
        for frame in 0..<length {
            let part = Float(frame + 1) / Float(length + 1)
            for i in frame * channels..<(frame + 1) * channels { pcm[i] = tail[i] * (1 - part) + pcm[i] * part }
        }
        return pcm
    }

    private func sample(_ pcm: [Float], _ frames: Int, _ at: Int64) -> CMSampleBuffer? {
        let bytes = pcm.count * 4
        var block: CMBlockBuffer?
        guard CMBlockBufferCreateWithMemoryBlock(
            allocator: nil, memoryBlock: nil, blockLength: bytes, blockAllocator: nil, customBlockSource: nil,
            offsetToData: 0, dataLength: bytes, flags: kCMBlockBufferAssureMemoryNowFlag, blockBufferOut: &block) == noErr,
            let block, CMBlockBufferReplaceDataBytes(with: pcm, blockBuffer: block, offsetIntoDestination: 0,
                                                     dataLength: bytes) == noErr else { return nil }
        var sample: CMSampleBuffer?
        CMAudioSampleBufferCreateReadyWithPacketDescriptions(
            allocator: nil, dataBuffer: block, formatDescription: format, sampleCount: frames,
            presentationTimeStamp: time(at), packetDescriptions: nil, sampleBufferOut: &sample)
        return sample
    }

    private func drain() {
        drained = true
        renderer.stopRequestingMediaData()
        clearEnd()
        let end = next
        finish.withLock { $0 = end }
        endToken = synchronizer.addBoundaryTimeObserver(forTimes: [NSValue(time: time(end))], queue: .main) { [weak self] in
            MainActor.assumeIsolated { self?.ended?() }
        }
    }

    private func clearEnd() {
        finish.withLock { $0 = nil }
        if let endToken { synchronizer.removeTimeObserver(endToken) }
        endToken = nil
    }
}

/// Plays a local file through the shared Rust renderer and `AVSampleBufferAudioRenderer`.
///
/// A prototype behind `preference`. `AVPlayerAudio` owns it, decides when to use it and takes over
/// when it fails. See docs/performance/apple-sample-buffer.md.
@MainActor
final class SampleBufferAudio {
    static let preference = "sampleBufferAudio"
    static var enabled: Bool { UserDefaults.standard.bool(forKey: preference) }

    /// Measurements for the prototype, in seconds of output.
    struct Health: Equatable, Sendable {
        /// The most audio queued beyond the playhead.
        var ahead = 0.0
        /// The least notice a packet was queued with while playing.
        var lead = Double.infinity
        /// Packets that were already due when they were rendered.
        var late = 0
        /// How long after each change the new audio was due.
        var splices: [Double] = []
        /// Replacements the system turned down. After the second in a row, playback stops and starts again.
        var refused = 0
        /// Times the system dropped the queue, as for a new output device.
        var flushes = 0
    }

    private static let logger = Logger(subsystem: "app.podlist", category: "SampleBufferAudio")
    var event: (@MainActor (PlayerAudioEvent) -> Void)?
    /// Every packet as queued. A later packet at the same output frame replaced it.
    var capture: (@Sendable (Int64, [Float]) -> Void)?
    private let volume: Float
    private var feeder: SampleFeeder?
    private var preparing: Task<Void, Never>?
    private var tokens: [NSObjectProtocol] = []
    private var tick: Any?
    private var settings = RenderedSettings()
    private(set) var requestedPosition = 0.0
    private(set) var requestedPlayback = false
    private var jumps = 0
    private var latestJump = 0
    private var finished = false
    private var reported: PlayerAudioEvent = .paused
    private(set) var duration: Double?

    init(volume: Float) { self.volume = volume }
    isolated deinit { stop() }

    var health: Health { feeder?.health.withLock { $0 } ?? Health() }
    var rate: Double { Double(feeder?.rate ?? 0) }
    /// The output clock in seconds, which moves at the output device's pace.
    var outputTime: Double { feeder?.synchronizer.currentTime().seconds ?? 0 }

    var position: Double {
        guard let feeder, jumps == 0 else { return max(0, requestedPosition) }
        let now = feeder.now
        return max(0, feeder.timeline.withLock { $0.source(at: now) })
    }
    var isPlaying: Bool {
        guard let feeder, jumps == 0, !finished else { return false }
        return feeder.synchronizer.timebase.rate > 0
    }
    var speechBoundaries: [Double] { feeder?.timing?.boundaries ?? [] }
    var trimmedSeconds: Double {
        guard let feeder else { return 0 }
        let now = feeder.now
        return feeder.timeline.withLock { $0.skipped(at: now) }
    }

    func load(_ url: URL, position: Double, speed: Double, effects: ResolvedAudio?, boost: Bool, play: Bool) {
        stop()
        requestedPosition = position; requestedPlayback = play
        settings = RenderedSettings(speed: speed, boost: boost)
        if let effects { settings.apply(effects) }
        preparing = Task { [weak self] in
            do {
                let asset = await AVPlayerAudio.item(for: url).asset
                let length = try await asset.load(.duration).seconds
                guard let self, !Task.isCancelled else { return }
                let trim = self.settings.trim
                let feeder = try await SampleFeeder(asset: asset, settings: self.settings,
                                                    timing: ContextReplay.enabled ? PauseTimeline(trim) : nil)
                guard !Task.isCancelled else { feeder.close(); return }
                self.duration = length.isFinite && length > 0 ? length : nil
                self.install(feeder)
                await self.jump(to: self.requestedPosition)
            } catch {
                guard !Task.isCancelled else { return }
                self?.fail(error)
            }
        }
    }

    func configure(_ effects: ResolvedAudio) {
        var next = settings
        next.apply(effects)
        change(next)
    }

    func play(speed: Double) {
        requestedPlayback = true
        var next = settings
        next.speed = speed
        change(next)
        guard let feeder, jumps == 0 else { report(); return }
        if finished { finish(); return }
        feeder.synchronizer.rate = 1
        report()
    }

    func pause() {
        requestedPlayback = false
        feeder?.synchronizer.rate = 0
        report()
    }

    func seek(_ position: Double) async {
        requestedPosition = position
        guard feeder != nil else { return }
        await jump(to: position)
    }

    func stop() {
        preparing?.cancel(); preparing = nil
        requestedPlayback = false; jumps = 0; latestJump += 1; finished = false; duration = nil; reported = .paused
        tokens.forEach(NotificationCenter.default.removeObserver); tokens = []
        guard let feeder else { return }
        if let tick { feeder.synchronizer.removeTimeObserver(tick) }
        tick = nil
        feeder.synchronizer.rate = 0
        feeder.close()
        self.feeder = nil
    }

    // MARK: Playback

    private func change(_ next: RenderedSettings) {
        guard next != settings else { return }
        settings = next
        guard let feeder, jumps == 0, !finished else { return }
        if feeder.synchronizer.rate > 0 { feeder.change(next) } else { restart() }
    }

    /// Starts again from the audible Position, in a task because the queue has to empty first.
    private func restart() {
        let position = position
        requestedPosition = position
        Task { await jump(to: position) }
    }

    /// A new output device drops the queue or wants another format. Both need the audio again.
    func recover() {
        guard let feeder, jumps == 0, !finished else { return }
        feeder.health.withLock { $0.flushes += 1 }
        restart()
    }

    private func jump(to position: Double) async {
        guard let feeder else { return }
        latestJump += 1; jumps += 1
        let jump = latestJump
        finished = false
        feeder.synchronizer.rate = 0
        report()
        let base = await feeder.restart(at: position, settings)
        guard self.feeder === feeder else { return }
        jumps -= 1
        guard jump == latestJump else { return }
        feeder.synchronizer.setRate(requestedPlayback ? 1 : 0, time: feeder.time(base))
        event?(.discontinuity)
        report()
        // Nothing is left to play after a seek to the end.
        if let end = feeder.finish.withLock({ $0 }), end <= base { finish() }
    }

    private func install(_ feeder: SampleFeeder) {
        self.feeder = feeder
        feeder.renderer.volume = volume
        feeder.capture = capture
        feeder.failed = { [weak self, weak feeder] error in
            Task { @MainActor in
                guard let self, self.feeder === feeder else { return }
                self.fail(error)
            }
        }
        feeder.lost = { [weak self, weak feeder] in
            Task { @MainActor in
                guard let self, self.feeder === feeder, self.jumps == 0 else { return }
                self.restart()
            }
        }
        feeder.ended = { [weak self, weak feeder] in
            guard let self, self.feeder === feeder, self.jumps == 0 else { return }
            self.finish()
        }
        tick = feeder.synchronizer.addPeriodicTimeObserver(forInterval: CMTime(value: 1, timescale: 2), queue: .main) { [weak self] _ in
            MainActor.assumeIsolated {
                guard let self, self.jumps == 0, !self.finished else { return }
                self.event?(.tick)
            }
        }
        let center = NotificationCenter.default
        let changed: @Sendable (Notification) -> Void = { [weak self] _ in MainActor.assumeIsolated { self?.report() } }
        let flushed: @Sendable (Notification) -> Void = { [weak self] _ in MainActor.assumeIsolated { self?.recover() } }
        tokens = [
            center.addObserver(forName: Notification.Name(kCMTimebaseNotification_EffectiveRateChanged as String),
                               object: feeder.synchronizer.timebase, queue: .main, using: changed),
            center.addObserver(forName: AVSampleBufferRenderSynchronizer.rateDidChangeNotification,
                               object: feeder.synchronizer, queue: .main, using: changed),
            center.addObserver(forName: .AVSampleBufferAudioRendererWasFlushedAutomatically,
                               object: feeder.renderer, queue: .main, using: flushed),
            center.addObserver(forName: .AVSampleBufferAudioRendererOutputConfigurationDidChange,
                               object: feeder.renderer, queue: .main, using: flushed)
        ]
    }

    private func report() {
        guard feeder != nil else { return }
        let next: PlayerAudioEvent = if isPlaying { .playing }
            else if finished || !requestedPlayback || (jumps == 0 && feeder?.synchronizer.rate == 0) { .paused }
            else { .waiting }
        guard next != reported else { return }
        reported = next
        event?(next)
    }

    private func finish() {
        guard requestedPlayback, let feeder else { return }
        if !finished {
            requestedPosition = position
            finished = true
            feeder.synchronizer.rate = 0
        }
        event?(.ended)
    }

    private func fail(_ error: any Error) {
        Self.logger.error("Sample-buffer playback failed: \(String(describing: error), privacy: .public)")
        event?(.failure)
    }
}
#endif

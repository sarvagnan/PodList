#if os(macOS)
import AVFoundation
import Foundation
import MediaToolbox
import PodListData
import PodListDomain
import Synchronization
import Testing
@testable import PodListUI

@Suite("Rendered source time") struct RenderedTimelineTests {
    @Test("Output frames map to source time through speed changes and removed pauses")
    func maps() {
        var line = RenderedTimeline()
        line.restart(at: 10, skipped: 0)
        #expect(line.source(at: 0) == 10)
        line.append(at: 1000, frames: 100, start: 10, end: 12)
        line.append(at: 1100, frames: 100, start: 12, end: 14)
        #expect(line.pieces.count == 1)
        line.append(at: 1200, frames: 100, start: 15, end: 16)
        #expect(line.pieces.count == 2)
        #expect(line.source(at: 1150) == 13 && line.source(at: 1250) == 15.5)
        #expect(line.skipped(at: 1150) == 0 && line.skipped(at: 1250) == 1)
        // Before the first frame and after the last one it holds still.
        #expect(line.source(at: 900) == 10 && line.source(at: 9000) == 16)
        line.forget(before: 1250)
        #expect(line.pieces.count == 1 && line.source(at: 1250) == 15.5)
    }

    @Test("Replacing queued audio keeps what was heard and forgets pauses that weren't")
    func cuts() {
        var line = RenderedTimeline()
        line.restart(at: 0, skipped: 0)
        line.append(at: 0, frames: 100, start: 0, end: 1)
        line.append(at: 100, frames: 100, start: 3, end: 4)
        #expect(line.cut(at: 50) == 0.5)
        line.append(at: 50, frames: 100, start: 0.5, end: 2.5)
        #expect(line.source(at: 25) == 0.25 && line.source(at: 100) == 1.5)
        #expect(line.skipped(at: 100) == 0)
    }

    @Test("A clock reading from before a seek shows the target")
    func seeks() {
        var line = RenderedTimeline()
        line.restart(at: 0, skipped: 0)
        line.append(at: 0, frames: 100, start: 0, end: 1)
        line.restart(at: 30, skipped: 2)
        #expect(line.source(at: 50) == 30)
        line.append(at: 500, frames: 100, start: 30, end: 31)
        #expect(line.source(at: 50) == 30 && line.source(at: 550) == 30.5 && line.skipped(at: 550) == 2)
    }
}

/// Keeps what the renderer was given, as it would be heard: later packets replace earlier ones.
final class Tape: Sendable {
    private let packets = Mutex<[Int64: [Float]]>([:])
    func put(_ at: Int64, _ pcm: [Float]) {
        packets.withLock { all in all = all.filter { $0.key < at }; all[at] = pcm }
    }
    var frames: Int { packets.withLock { $0.values.reduce(0) { $0 + $1.count } } }
    var pcm: [Float] { packets.withLock { all in all.keys.sorted().flatMap { all[$0]! } } }
}

@MainActor private func wait(_ what: Comment, _ seconds: Double = 10, until done: () -> Bool) async throws {
    let start = ContinuousClock.now
    while !done(), ContinuousClock.now - start < .seconds(seconds) { try await Task.sleep(for: .milliseconds(5)) }
    try #require(done(), what)
}

@MainActor private func resolved(_ choices: AudioChoices) throws -> ResolvedAudio {
    let change = Change.setAudioSettings(subscriptionId: nil, settings: choices)
    return try #require(StateRules.apply(.initial(), change: change, at: 0).audioSettings?.resolve("show", legacyBoost: false))
}

/// A rising tone, so that the pitch at any moment tells the source time.
private func writeSweep(_ seconds: Double, to file: URL, settings: [String: Any]? = nil, quiet: Range<Double> = 0..<0) throws -> [Float] {
    let format = try #require(AVAudioFormat(standardFormatWithSampleRate: 48000, channels: 2))
    let writer = try AVAudioFile(forWriting: file, settings: settings ?? format.settings)
    let buffer = try #require(AVAudioPCMBuffer(pcmFormat: writer.processingFormat, frameCapacity: AVAudioFrameCount(seconds * 48000)))
    buffer.frameLength = buffer.frameCapacity
    let planes = try #require(buffer.floatChannelData)
    var made: [Float] = []
    for i in 0..<Int(buffer.frameLength) {
        let t = Double(i) / 48000
        planes[0][i] = quiet.contains(t) ? 0 : Float(0.3 * sin(2 * .pi * (400 * t + 150 * t * t)))
        planes[1][i] = planes[0][i] / 2
        made += [planes[0][i], planes[1][i]]
    }
    try writer.write(from: buffer)
    return made
}

private func temporary(_ ext: String) -> URL {
    FileManager.default.temporaryDirectory.appending(path: "\(UUID().uuidString).\(ext)")
}

/// These fill the system's queue but never start its clock, so they need no output device.
@MainActor @Suite("Sample-buffer prototype", .timeLimit(.minutes(2)))
struct SampleBufferAudioTests {
    @Test("AVPlayer stays the default, and plays streams when the prototype is on")
    func defaults() async throws {
        #expect(!SampleBufferAudio.enabled)
        let file = temporary("caf")
        defer { try? FileManager.default.removeItem(at: file) }
        _ = try writeSweep(0.5, to: file)
        let output = AVPlayer(); output.volume = 0
        let audio = AVPlayerAudio(player: output)
        defer { audio.stop() }
        audio.load(file, position: 0, speed: 1, boost: false, play: false)
        #expect(audio.rendered == nil)
        audio.sampleBuffers = { true }
        audio.load(try #require(URL(string: "http://127.0.0.1:9/episode.mp3")), position: 0, speed: 1, boost: false, play: false)
        #expect(audio.rendered == nil)
        audio.load(file, position: 0.25, speed: 1, boost: false, play: false)
        #expect(audio.rendered != nil && audio.position == 0.25)
        try await wait("reads the duration") { audio.duration != nil }
        #expect(abs(try #require(audio.duration) - 0.5) < 0.001 && !audio.isPlaying && output.currentItem == nil)
        audio.stop()
        #expect(audio.rendered == nil && audio.duration == nil)
    }

    @Test("AVPlayer takes over a file the prototype can't read")
    func fallsBack() async throws {
        let file = temporary("mp3")
        defer { try? FileManager.default.removeItem(at: file) }
        try Data("not audio".utf8).write(to: file)
        let output = AVPlayer(); output.volume = 0
        let audio = AVPlayerAudio(player: output)
        audio.sampleBuffers = { true }
        defer { audio.stop() }
        var failures = 0
        audio.event = { if case .failure = $0 { failures += 1 } }
        audio.load(file, position: 3, speed: 1.5, boost: false, play: false)
        #expect(audio.rendered != nil)
        try await wait("hands over") { audio.rendered == nil && output.currentItem != nil }
        // AVPlayer then reports that it can't read it either, as it does without the prototype.
        try await wait("reports the failure once") { failures == 1 }
    }

    @Test("At 1× the queued audio is the file, from any seek target", arguments: [0, 2.5, 3.999])
    func exact(from: Double) async throws {
        let file = temporary("caf"), tape = Tape()
        defer { try? FileManager.default.removeItem(at: file) }
        let source = try writeSweep(5, to: file)
        let audio = SampleBufferAudio(volume: 0)
        defer { audio.stop() }
        audio.capture = { tape.put($0, $1) }
        audio.load(file, position: from, speed: 1, effects: nil, boost: false, play: false)
        try await wait("fills the queue") { tape.frames > 48000 }
        let pcm = tape.pcm, first = Int((from * 48000).rounded()) * 2
        let count = min(pcm.count, source.count - first)
        #expect(zip(pcm.prefix(count), source[first...]).allSatisfy { abs($0 - $1) < 1e-6 })
        #expect(audio.position == from)
    }

    @Test("A seek in AAC lands where decoding from the start does")
    func compressed() async throws {
        let file = temporary("m4a"), whole = Tape(), tape = Tape()
        defer { try? FileManager.default.removeItem(at: file) }
        _ = try writeSweep(3, to: file, settings: [AVFormatIDKey: kAudioFormatMPEG4AAC, AVSampleRateKey: 48000, AVNumberOfChannelsKey: 2])
        let reference = SampleBufferAudio(volume: 0), audio = SampleBufferAudio(volume: 0)
        defer { reference.stop(); audio.stop() }
        reference.capture = { whole.put($0, $1) }; audio.capture = { tape.put($0, $1) }
        reference.load(file, position: 0, speed: 1, effects: nil, boost: false, play: false)
        audio.load(file, position: 0.7, speed: 1, effects: nil, boost: false, play: false)
        try await wait("fills both queues") { whole.frames > 90000 && tape.frames > 20000 }
        let expected = whole.pcm.dropFirst(Int((0.7 * 48000).rounded()) * 2), pcm = tape.pcm
        // The decoder settles over the first block.
        let error = zip(pcm.prefix(20000), expected).dropFirst(4096).reduce(Float(0)) { max($0, abs($1.0 - $1.1)) }
        #expect(error < 0.01, "Largest difference \(error)")
    }

    @Test("Speed and Trim Silence apply once")
    func appliesOnce() async throws {
        let file = temporary("caf"), fast = Tape(), trimmed = Tape()
        defer { try? FileManager.default.removeItem(at: file) }
        // Short enough to fit in the queue, so all of it is rendered without playing.
        _ = try writeSweep(1.2, to: file, quiet: 0.3..<1)
        let a = SampleBufferAudio(volume: 0), b = SampleBufferAudio(volume: 0)
        defer { a.stop(); b.stop() }
        a.capture = { fast.put($0, $1) }; b.capture = { trimmed.put($0, $1) }
        a.load(file, position: 0, speed: 2, effects: nil, boost: false, play: false)
        b.load(file, position: 0, speed: 2, effects: try resolved(.init(trimSilence: .aggressive)), boost: false, play: false)
        try await wait("renders the file at 2×") { fast.frames >= 57600 }
        #expect(abs(fast.frames / 2 - 28800) <= 2)
        try await wait("removes the pause") { trimmed.frames > 40000 }
        try await Task.sleep(for: .milliseconds(100))
        #expect(trimmed.frames < fast.frames - 10000 && trimmed.frames > fast.frames / 2)
    }
}

/// Opt-in, as the clock needs an output device. Everything plays at zero volume.
@MainActor @Suite("Sample-buffer playback", .serialized, .timeLimit(.minutes(3)),
                  .enabled(if: ProcessInfo.processInfo.environment["PODLIST_TEST_TRANSPORT"] == "1"))
struct SampleBufferTransportTests {
    @Test("Speed changes, pauses, seeks and the end keep source time")
    func transport() async throws {
        let file = temporary("caf"), tape = Tape()
        defer { try? FileManager.default.removeItem(at: file) }
        _ = try writeSweep(12, to: file)
        let audio = SampleBufferAudio(volume: 0)
        defer { audio.stop() }
        var ends = 0
        audio.event = { if case .ended = $0 { ends += 1 } }
        audio.capture = { tape.put($0, $1) }
        audio.load(file, position: 1, speed: 1, effects: nil, boost: false, play: true)
        try await wait("starts") { audio.isPlaying && audio.position > 1.2 }

        // The Position follows the output clock, first at the old speed and then at the new one.
        audio.play(speed: 2)
        try await wait("takes the new speed") { audio.health.splices.count == 1 }
        try await Task.sleep(for: .seconds(0.7))
        let before = (audio.position, audio.outputTime)
        try await Task.sleep(for: .seconds(1))
        let after = (audio.position, audio.outputTime)
        #expect(abs((after.0 - before.0) / (after.1 - before.1) - 2) < 0.03)
        #expect(audio.health.late == 0 && audio.health.refused <= 1)
        // A join that jumped would exceed the steepest step of the tone itself.
        let pcm = tape.pcm, steepest = 0.3 * 2 * Double.pi * (400 + 300 * 12) / 48000
        let step = stride(from: 2, to: pcm.count, by: 2).reduce(Float(0)) { max($0, abs(pcm[$1] - pcm[$1 - 2])) }
        #expect(Double(step) < steepest)

        audio.pause()
        try await wait("pauses") { !audio.isPlaying }
        let paused = audio.position
        try await Task.sleep(for: .milliseconds(200))
        #expect(audio.position == paused)
        await audio.seek(8)
        #expect(audio.position == 8 && !audio.isPlaying)
        audio.play(speed: 1.5)
        try await wait("goes on from the seek") { audio.isPlaying && audio.position > 8.1 }
        #expect(audio.position < 9)
        await audio.seek(11)
        try await wait("ends once") { ends > 0 }
        #expect(abs(audio.position - 12) < 0.001 && !audio.isPlaying)
        try await Task.sleep(for: .milliseconds(200))
        #expect(ends == 1)
    }

    @Test("After the system drops the queue, playback goes on from the same place")
    func recovers() async throws {
        let file = temporary("caf")
        defer { try? FileManager.default.removeItem(at: file) }
        _ = try writeSweep(12, to: file)
        let audio = SampleBufferAudio(volume: 0)
        defer { audio.stop() }
        audio.load(file, position: 2, speed: 1.5, effects: nil, boost: false, play: true)
        try await wait("starts") { audio.isPlaying && audio.position > 2.5 }
        let before = audio.position
        audio.recover(); audio.recover()
        try await wait("begins again") { !audio.isPlaying }
        #expect(abs(audio.position - before) < 0.1)
        try await wait("plays on") { audio.isPlaying && audio.position > before + 0.3 }
        #expect(audio.position < before + 1.5)
        audio.pause()
        let paused = audio.position
        audio.recover()
        try await Task.sleep(for: .milliseconds(300))
        #expect(!audio.isPlaying && abs(audio.position - paused) < 0.001)
    }

    @Test("The controller plays, seeks, pauses, ends and goes on with the prototype")
    func controller() async throws {
        let folder = FileManager.default.temporaryDirectory.appending(path: "podlist-samples-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        let db = try LocalDatabase(path: ":memory:")
        var state = State.initial()
        state.playlists[0].entries = ["a", "b"].map { .init(episodeId: $0, position: 0, positionAt: 0) }
        state.playlists[0].cursor = "a"
        var podcast = subscription(); podcast.playedThreshold = 0; podcast.playbackSettings = .init()
        try await db.saveState(state)
        var episodes: [Episode] = []
        for (id, seconds) in [("a", 6.0), ("b", 20.0)] {
            let file = folder.appending(path: id + ".caf")
            _ = try writeSweep(seconds, to: file)
            var item = episode(id, duration: seconds); item.audioUrl = file.absoluteString; item.chapters = []
            episodes.append(item)
        }
        try await db.upsertLibrary(subscriptions: [podcast], episodes: episodes)
        let output = AVPlayer(); output.volume = 0
        let audio = AVPlayerAudio(player: output)
        audio.sampleBuffers = { true }
        let player = PlaybackController(database: db, origin: nil, audio: audio, systemIntegration: false, chapters: { _, _ in [] })
        player.play()
        try await wait("plays") { (player.display?.position ?? 0) > 0.3 && player.display?.buffering == false }
        #expect(audio.rendered != nil && output.currentItem == nil)
        player.pause(); await player.settle()
        let paused = try #require(player.display?.position)
        #expect(!audio.isPlaying)
        #expect(try await db.loadState().playlists[0].entries[0].position == paused)
        player.seek(1); player.seek(3); await player.settle()
        #expect(player.display?.position == 3 && audio.position == 3 && !audio.isPlaying)
        player.play()
        try await wait("goes on") { (player.display?.position ?? 0) > 3.3 }
        player.seek(5)
        try await wait("advances") { player.display?.episodeID == "b" && (player.display?.position ?? 0) > 0.3 }
        #expect(player.wantsPlayback && audio.isPlaying && player.error == nil)
        #expect(try await db.loadState().playlists[0].history.map(\.episodeId) == ["a"])
        await player.shutdown()
        #expect(audio.rendered == nil)
    }
}
#endif

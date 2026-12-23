// Host driver for ../apple.py. Plays a local file through the app's own AVPlayerAudio, with AVPlayer
// or with the sample-buffer prototype, at zero volume on the default output.
//
// Zero volume, not isMuted: a muted AVPlayer stops decoding after about four seconds.
import AVFoundation
import MediaToolbox
import PodListDomain
import Synchronization

// The app's effects taps are not under test.
enum VolumeBoost { static func attach(to item: AVPlayerItem) async {} }
enum AudioProcessing {
    static func attach(to item: AVPlayerItem, effects: ResolvedAudio, timeline: PauseTimeline?) async {}
}

final class Tape: Sendable {
    let packets = Mutex<[Int64: [Float]]>([:])
    func put(_ at: Int64, _ pcm: [Float], replacing: Bool) {
        packets.withLock { all in
            if replacing, let last = all.keys.max(), last >= at { all = all.filter { $0.key < at } }
            all[at] = pcm
        }
    }
    var pcm: [Float] { packets.withLock { all in all.keys.sorted().flatMap { all[$0]! } } }
    /// With the silence that would be heard wherever the queue ran dry.
    var spaced: [Float] {
        packets.withLock { all in
            var out: [Float] = []
            let first = all.keys.min() ?? 0
            for at in all.keys.sorted() {
                out += [Float](repeating: 0, count: max(0, 2 * Int(at - first) - out.count)) + all[at]!
            }
            return out
        }
    }
}
let tape = Tape()

/// What AVPlayer has rendered after its own speed change, before the volume.
/// Not on the main actor, because the callbacks run on the audio thread.
nonisolated func makeTap() -> MTAudioProcessingTap? {
    var callbacks = MTAudioProcessingTapCallbacks(
        version: kMTAudioProcessingTapCallbacksVersion_0, clientInfo: nil,
        init: { _, _, _ in }, finalize: { _ in }, prepare: { _, _, _ in }, unprepare: { _ in },
        process: { tap, frames, _, buffers, made, flags in
            guard MTAudioProcessingTapGetSourceAudio(tap, frames, buffers, flags, nil, made) == noErr else { return }
            let list = UnsafeMutableAudioBufferListPointer(buffers), count = Int(made.pointee)
            var pcm = [Float](repeating: 0, count: 2 * count)
            for channel in 0..<2 {
                let buffer = list[min(channel, list.count - 1)], width = Int(buffer.mNumberChannels)
                guard let data = buffer.mData?.assumingMemoryBound(to: Float.self) else { return }
                for i in 0..<count { pcm[2 * i + channel] = data[i * width + (list.count == 1 ? min(channel, width - 1) : 0)] }
            }
            tape.packets.withLock { $0[Int64($0.count)] = pcm }
        })
    var made: MTAudioProcessingTap?
    guard MTAudioProcessingTapCreate(nil, &callbacks, kMTAudioProcessingTapCreationFlag_PostEffects, &made) == noErr else { return nil }
    return made
}

@MainActor func tap(_ item: AVPlayerItem) async throws {
    let input = AVMutableAudioMixInputParameters(track: try await item.asset.loadTracks(withMediaType: .audio)[0])
    input.audioTapProcessor = makeTap()
    let mix = AVMutableAudioMix()
    mix.inputParameters = [input]
    item.audioMix = mix
}

func host() -> Double { ProcessInfo.processInfo.systemUptime }
func cpu() -> Double {
    var usage = rusage()
    getrusage(RUSAGE_SELF, &usage)
    return [usage.ru_utime, usage.ru_stime].reduce(0) { $0 + Double($1.tv_sec) + Double($1.tv_usec) / 1e6 }
}
func fit(_ points: [(Double, Double)]) -> (slope: Double, at: Double) {
    let n = Double(points.count), x = points.reduce(0) { $0 + $1.0 } / n, y = points.reduce(0) { $0 + $1.1 } / n
    let slope = points.reduce(0) { $0 + ($1.0 - x) * ($1.1 - y) } / points.reduce(0) { $0 + ($1.0 - x) * ($1.0 - x) }
    return (slope, y - slope * x)
}

@MainActor func run() async throws {
    let args = CommandLine.arguments, task = args[1], rendered = args[2] == "samples"
    let url = URL(fileURLWithPath: args[3])
    let player = AVPlayer()
    player.volume = 0
    let audio = AVPlayerAudio(player: player)
    audio.sampleBuffers = { rendered }
    var ended = false, failed = false
    audio.event = { if case .ended = $0 { ended = true } else if case .failure = $0 { failed = true } }
    func until(_ seconds: Double = 40, _ done: () -> Bool) async throws -> Double {
        let start = host()
        while !done(), !failed, host() - start < seconds { try await Task.sleep(for: .milliseconds(1)) }
        guard done() else { throw CocoaError(.userCancelled) }
        return (host() - start) * 1000
    }
    func track(_ seconds: Double) async throws -> [(Double, Double)] {
        let start = host()
        var points: [(Double, Double)] = []
        while host() - start < seconds {
            points.append((host(), audio.position))
            try await Task.sleep(for: .milliseconds(3))
        }
        return points
    }
    var out: [String: Any] = [:]
    let speed = task == "capture" ? Double(args[5])! : 1, from = args.count > 6 ? Double(args[6])! : 0
    audio.load(url, position: from, speed: speed, boost: false, play: task != "capture")
    audio.rendered?.capture = { tape.put($0, $1, replacing: true) }

    switch task {
    case "capture":
        if !rendered {
            _ = try await until { player.currentItem?.status == .readyToPlay }
            try await tap(player.currentItem!)
        } else { _ = try await until { audio.duration != nil } }
        let used = cpu(), began = host()
        audio.play(speed: speed)
        _ = try await until { ended }
        out["elapsed"] = host() - began
        out["cpu_ms_per_s"] = (cpu() - used) * 1000 / (host() - began)
        try (rendered ? tape.spaced : tape.pcm).withUnsafeBytes { try Data($0).write(to: URL(fileURLWithPath: args[4])) }
    case "control":
        out["start_ms"] = try await until { audio.isPlaying && audio.position > 0.005 }
        try await Task.sleep(for: .seconds(1.2))
        var changes: [[String: Double]] = [], seeks: [[String: Double]] = []
        var current = 1.0
        for next in [2, 1.5, 2.5, 1] {
            let before = fit(try await track(0.4)), at = host()
            audio.play(speed: next)
            _ = try await track(0.9)
            let after = fit(try await track(0.4))
            // Where the two constant-speed lines cross.
            changes.append(["from": current, "to": next, "slope": after.slope,
                            "delay_ms": ((before.at - after.at) / (after.slope - before.slope) - at) * 1000])
            current = next
        }
        // Seeks jump by design, so keep only what was queued up to here.
        try (rendered ? tape.spaced : tape.pcm).withUnsafeBytes { try Data($0).write(to: URL(fileURLWithPath: args[4])) }
        for target in [2.0, 11, 5.5] {
            let at = host()
            await audio.seek(target)
            let returned = host()
            _ = try await until { audio.isPlaying && audio.position > target + 0.002 }
            seeks.append(["target": target, "call_ms": (returned - at) * 1000, "moving_ms": (host() - at) * 1000])
            try await Task.sleep(for: .milliseconds(400))
        }
        audio.pause()
        let paused = audio.position
        try await Task.sleep(for: .milliseconds(300))
        out["pause_creep_ms"] = (audio.position - paused) * 1000
        out["changes"] = changes; out["seeks"] = seeks
    case "drift":
        _ = try await until { audio.isPlaying && audio.position > 1 }
        let line = try await track(Double(args[4])!)
        let whole = fit(line)
        out["ppm"] = (whole.slope - 1) * 1e6
        // One reading in thousands can stall between the two clocks on a busy Mac.
        let off = line.map { abs($0.1 - whole.at - whole.slope * $0.0) }.sorted()
        out["off_p99_ms"] = off[off.count * 99 / 100] * 1000
        out["steps_back"] = zip(line, line.dropFirst()).count { $1.1 < $0.1 - 1e-6 }
    default: throw CocoaError(.featureUnsupported)
    }
    if let health = audio.rendered?.health {
        out["health"] = ["ahead": health.ahead, "lead": health.lead.isFinite ? health.lead : -1, "late": health.late,
                         "splices": health.splices, "refused": health.refused, "flushes": health.flushes]
    } else if rendered { throw CocoaError(.featureUnsupported) } // It fell back to AVPlayer.
    audio.stop()
    print(String(decoding: try JSONSerialization.data(withJSONObject: out), as: UTF8.self))
}
try await run()

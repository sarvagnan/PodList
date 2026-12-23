// Host driver for ../speed.py. Renders AVFoundation's .timeDomain algorithm to a
// file with AVAssetReader. It never creates a player or opens an audio device.
import AVFoundation

func fail(_ message: String) -> Never {
    FileHandle.standardError.write(Data((message + "\n").utf8))
    exit(1)
}

let args = CommandLine.arguments
guard args.count == 5, let speed = Double(args[3]), speed > 0, let passes = Int(args[4]), passes > 0 else {
    fail("expected input.wav output.f32 speed passes")
}
let asset = AVURLAsset(url: URL(fileURLWithPath: args[1]),
                       options: [AVURLAssetPreferPreciseDurationAndTimingKey: true])
var best = Double.infinity
var pcm = Data()
for _ in 0..<passes {
    guard let source = try await asset.loadTracks(withMediaType: .audio).first else { fail("no audio") }
    let whole = CMTimeRange(start: .zero, duration: try await asset.load(.duration))
    let composition = AVMutableComposition()
    guard let track = composition.addMutableTrack(withMediaType: .audio,
                                                  preferredTrackID: kCMPersistentTrackID_Invalid)
    else { fail("no composition track") }
    try track.insertTimeRange(whole, of: source, at: .zero)
    if speed != 1 {
        composition.scaleTimeRange(whole, toDuration: CMTime(
            value: CMTimeValue((whole.duration.seconds / speed * 48_000).rounded()), timescale: 48_000))
    }
    let output = AVAssetReaderAudioMixOutput(audioTracks: [track], audioSettings: [
        AVFormatIDKey: kAudioFormatLinearPCM, AVSampleRateKey: 48_000, AVNumberOfChannelsKey: 2,
        AVLinearPCMBitDepthKey: 32, AVLinearPCMIsFloatKey: true,
        AVLinearPCMIsBigEndianKey: false, AVLinearPCMIsNonInterleaved: false
    ])
    output.audioTimePitchAlgorithm = .timeDomain
    let reader = try AVAssetReader(asset: composition)
    reader.add(output)
    let start = ContinuousClock.now
    guard reader.startReading() else { fail("\(String(describing: reader.error))") }
    var rendered = Data()
    while let sample = output.copyNextSampleBuffer() {
        guard let block = CMSampleBufferGetDataBuffer(sample) else { continue }
        var bytes = Data(count: CMBlockBufferGetDataLength(block))
        let status = bytes.withUnsafeMutableBytes {
            CMBlockBufferCopyDataBytes(block, atOffset: 0, dataLength: $0.count, destination: $0.baseAddress!)
        }
        guard status == noErr else { fail("copy failed: \(status)") }
        rendered.append(bytes)
    }
    guard reader.status == .completed else { fail("\(String(describing: reader.error))") }
    let elapsed = start.duration(to: .now).components
    best = min(best, Double(elapsed.seconds) * 1000 + Double(elapsed.attoseconds) / 1e15)
    pcm = rendered
}
try pcm.write(to: URL(fileURLWithPath: args[2]))
print("{\"ms\":\(best)}")

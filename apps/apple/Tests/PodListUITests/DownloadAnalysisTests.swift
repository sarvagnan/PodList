#if os(macOS)
import AVFoundation
import CryptoKit
import PodListData
import Testing
@testable import PodListUI

@Test func downloadGainFollowsCommittedBytes() throws {
    let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: root) }
    let files = try AudioFiles(directory: root)
    let file = files.target("episode")
    let cache = file.appendingPathExtension("gain")
    func save(_ level: Float) throws {
        let src = root.appendingPathComponent("test.wav")
        do {
            let format = try #require(AVAudioFormat(standardFormatWithSampleRate: 44100, channels: 1))
            let out = try AVAudioFile(forWriting: src, settings: format.settings)
            let pcm = try #require(AVAudioPCMBuffer(pcmFormat: format, frameCapacity: 44100))
            pcm.frameLength = 44100
            let samples = try #require(pcm.floatChannelData?[0])
            for i in 0..<44100 { samples[i] = level * sin(Float(i) * 0.2) }
            try out.write(from: pcm)
        }
        _ = try files.commit(src, id: "episode", expected: 0)
    }
    try save(0.04)
    _ = try DownloadAnalysis.decode(file)
    let first = try #require(DownloadAnalysis.prepare(file))
    #expect(first.values.count == 10)
    #expect(first.at(1) == nil)
    let bytes = try Data(contentsOf: cache)
    #expect(DownloadAnalysis.prepare(file)?.values == first.values)
    // Reject a valid old map even when the source file is unchanged.
    #expect(bytes.starts(with: Data("v2/".utf8)))
    var old = Data("v1/".utf8) + bytes.dropFirst(3).dropLast(32)
    old.append(contentsOf: SHA256.hash(data: old))
    try old.write(to: cache)
    #expect(DownloadAnalysis.prepare(file)?.values == first.values)
    #expect(try Data(contentsOf: cache) == bytes)
    try Data(bytes.dropLast(3)).write(to: cache)
    #expect(DownloadAnalysis.prepare(file)?.values == first.values)
    #expect(try Data(contentsOf: cache) == bytes)
    try save(0.8)
    try bytes.write(to: cache)
    let next = try #require(DownloadAnalysis.prepare(file))
    #expect(next.values[4] < first.values[4])
    try files.remove("episode")
    #expect(!FileManager.default.fileExists(atPath: cache.path))
    #expect(DownloadAnalysis.prepare(file) == nil)
}
@Test(.enabled(if: ProcessInfo.processInfo.environment["PODLIST_GAIN_MP3"] != nil))
func downloadGainMP3() throws {
    let src = try #require(ProcessInfo.processInfo.environment["PODLIST_GAIN_MP3"])
    let file = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString + ".audio")
    defer {
        try? FileManager.default.removeItem(at: file)
        try? FileManager.default.removeItem(at: file.appendingPathExtension("gain"))
    }
    try FileManager.default.copyItem(at: URL(fileURLWithPath: src), to: file)
    let map = try #require(try DownloadAnalysis.decode(file))
    #expect((239...242).contains(map.values.count))
}
#endif

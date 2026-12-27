import AVFoundation
import Foundation
import PodListData
import Testing
@testable import PodListUI

private func writeSilentAAC(to file: URL) throws {
    let output = try AVAudioFile(forWriting: file, settings: [
        AVFormatIDKey: kAudioFormatMPEG4AAC, AVSampleRateKey: 44100, AVNumberOfChannelsKey: 1
    ])
    let buffer = try #require(AVAudioPCMBuffer(pcmFormat: output.processingFormat, frameCapacity: 44100))
    buffer.frameLength = buffer.frameCapacity
    let channels = try #require(buffer.floatChannelData)
    channels[0].update(repeating: 0, count: Int(buffer.frameLength))
    try output.write(from: buffer)
}

@MainActor @Test(arguments: ["mp3", "m4a"])
func storedAudioPlaysFromHashedDownloadFilename(format: String) async throws {
    let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    let files = try AudioFiles(directory: folder)
    defer { try? FileManager.default.removeItem(at: folder) }
    let source = folder.appendingPathComponent("episode." + format)
    if format == "mp3" {
        // Forty silent MPEG-1 Layer III frames at 128 kb/s, 44.1 kHz.
        let frame = Data([0xff, 0xfb, 0x90, 0x00]) + Data(repeating: 0, count: 413)
        try Data(Array(repeating: frame, count: 40).joined()).write(to: source)
    } else {
        try writeSilentAAC(to: source)
    }
    let bytes = try files.commit(source, id: "episode", expected: 0)
    let stored = try #require(files.stored("episode", bytes: bytes))
    let item = await AVPlayerAudio.item(for: stored)
    #expect(try await item.asset.load(.isPlayable))
    #expect(try await item.asset.load(.duration).seconds > 0.5)
}

@Test func mediaHintSkipsRemoteAndUnrecognizedDownloads() async throws {
    let remote = try #require(URL(string: "https://example.invalid/stream.audio"))
    #expect(await AVPlayerAudio.storedMIMEType(remote) == nil)
    let file = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString + ".audio")
    try Data("not audio".utf8).write(to: file)
    defer { try? FileManager.default.removeItem(at: file) }
    #expect(await AVPlayerAudio.storedMIMEType(file) == nil)
}

@MainActor @Test func loadedPlayerItemUsesTimeDomainPitchAlgorithm() async throws {
    let file = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString + ".m4a")
    defer { try? FileManager.default.removeItem(at: file) }
    try writeSilentAAC(to: file)
    let player = AVPlayer()
    let audio = AVPlayerAudio(player: player)
    defer { audio.stop() }
    audio.load(file, position: 0, speed: 1.5, boost: false, play: false)
    // AVPlayer installs the item on the same actor as the other window tests.
    _ = try await waitForMainActor(budget: .seconds(5), poll: .milliseconds(10)) {
        player.currentItem != nil
    }
    let item = try #require(player.currentItem)
    #expect(item.audioTimePitchAlgorithm == .timeDomain)
}

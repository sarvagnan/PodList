#if os(macOS)
import AVFoundation
import Foundation
import PodListDomain
import Testing
@testable import PodListUI

@MainActor @Test func monoTapRendersTheQuietChannelWithoutChangingDuration() async throws {
    let file = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString + ".caf")
    defer { try? FileManager.default.removeItem(at: file) }
    let format = try #require(AVAudioFormat(commonFormat: .pcmFormatFloat32, sampleRate: 48000, channels: 2, interleaved: true))
    do {
        let writer = try AVAudioFile(forWriting: file, settings: format.settings)
        let buffer = try #require(AVAudioPCMBuffer(pcmFormat: writer.processingFormat, frameCapacity: 48000))
        buffer.frameLength = 48000
        let planes = try #require(buffer.floatChannelData)
        for i in 0..<48000 {
            planes[0][i] = 0
            planes[1][i] = 0.2 * sin(Float(i) * 0.1)
        }
        try writer.write(from: buffer)
    }
    let asset = AVURLAsset(url: file)
    let item = AVPlayerItem(asset: asset)
    let change = Change.setAudioSettings(subscriptionId: nil, settings: .init(monoAudio: true))
    let applied = StateRules.apply(.initial(), change: change, at: 0)
    let options = try #require(applied.audioSettings?.resolve("show", legacyBoost: false))
    await AudioProcessing.attach(to: item, effects: options)
    let reader = try AVAssetReader(asset: asset)
    let tracks = try await asset.loadTracks(withMediaType: .audio)
    let output = AVAssetReaderAudioMixOutput(audioTracks: tracks, audioSettings: [
        AVFormatIDKey: kAudioFormatLinearPCM, AVLinearPCMIsFloatKey: true, AVLinearPCMBitDepthKey: 32,
        AVLinearPCMIsNonInterleaved: false, AVNumberOfChannelsKey: 2, AVSampleRateKey: 48000
    ])
    output.audioMix = item.audioMix
    reader.add(output)
    try reader.start()
    var frames = 0
    var error: Float = 0, peak: Float = 0
    while let sample = output.copyNextSampleBuffer() {
        let data = try #require(sample.dataBuffer)
        let count = sample.numSamples
        var pcm = [Float](repeating: 0, count: count*2)
        let result = pcm.withUnsafeMutableBytes {
            CMBlockBufferCopyDataBytes(data, atOffset: 0, dataLength: $0.count, destination: $0.baseAddress!)
        }
        #expect(result == noErr)
        for i in 0..<count where frames + i > 24000 {
            error = max(error, abs(pcm[2*i] - pcm[2*i+1]))
            peak = max(peak, abs(pcm[2*i]))
        }
        frames += count
    }
    #expect(frames == 48000)
    #expect(error < 0.001)
    #expect(abs(peak - 0.1) < 0.002)
}
#endif

#if os(macOS)
@Test func contextReplayConsumesOnePauseAndRespectsChapters() {
    var replay = ContextReplay()
    replay.remember(time: 1, position: 35)
    #expect(replay.consume(time: 61, position: 35, floor: 28, boundaries: [30.22]) == 30.22)
    replay.remember(time: 70, position: 32)
    #expect(replay.consume(time: 800, position: 32, floor: 28, boundaries: []) == nil)
    replay.remember(time: 900, position: 40)
    #expect(replay.consume(time: 1500, position: 40, floor: 37, boundaries: [36.9]) == 37)
}

@Test func speedOnlyChangesInVerifiedQuietAudio() {
    let timeline = PauseTimeline(2)
    timeline.record(since: 5.5, through: 8, onset: 7.92)
    #expect(timeline.rate(at: 4, preferred: 1.25) == 1.25)
    #expect(timeline.rate(at: 6, preferred: 1.25) == 2.5)
    #expect(timeline.rate(at: 7.96, preferred: 1.25) == 1.25)
    #expect(timeline.rate(at: 8, preferred: 1.25) == 1.25)
    #expect(timeline.boundaries == [7.92])
}
#endif

#if os(macOS)
// Opt-in because the native transport needs an output device even when muted.
@MainActor @Test(.enabled(if: ProcessInfo.processInfo.environment["PODLIST_TEST_TRANSPORT"] == "1"))
func localPlaybackShortensSilenceAndRestoresSpeechRate() async throws {
    let file = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString + ".caf")
    defer { try? FileManager.default.removeItem(at: file) }
    let format = try #require(AVAudioFormat(commonFormat: .pcmFormatFloat32, sampleRate: 48000, channels: 2, interleaved: true))
    do {
        let writer = try AVAudioFile(forWriting: file, settings: format.settings)
        let buffer = try #require(AVAudioPCMBuffer(pcmFormat: writer.processingFormat, frameCapacity: 192000))
        buffer.frameLength = 192000
        let planes = try #require(buffer.floatChannelData)
        for i in 0..<192000 {
            planes[0][i] = 0
            planes[1][i] = (48000..<144000).contains(i) ? 0 : 0.1 * sin(Float(i) * 0.1)
        }
        try writer.write(from: buffer)
    }
    let player = AVPlayer()
    player.isMuted = true
    let audio = AVPlayerAudio(player: player)
    defer { audio.stop() }
    let change = Change.setAudioSettings(subscriptionId: nil, settings: .init(trimSilence: .balanced))
    let applied = StateRules.apply(.initial(), change: change, at: 0)
    audio.configure(try #require(applied.audioSettings?.resolve("show", legacyBoost: false)))
    audio.load(file, position: 0, speed: 1, boost: false, play: true)
    var accelerated = 0, speech = 0
    let start = ContinuousClock.now
    while audio.position < 3.9, ContinuousClock.now - start < .seconds(8) {
        try await Task.sleep(for: .milliseconds(20))
        if player.rate > 1 {
            accelerated += 1
            #expect((1.30...3.04).contains(audio.position))
        }
        if audio.position > 3.1, player.rate == 1 { speech += 1 }
    }
    print("Transport samples at trim rate", accelerated, "at restored speed", speech, "position", audio.position,
          "elapsed", ContinuousClock.now - start, "onsets", audio.speechBoundaries)
    #expect(accelerated > 5)
    #expect((0.2...1.1).contains(audio.trimmedSeconds))
    #expect(speech > 5)
    #expect(audio.position >= 3.9)
}
#endif

#if os(macOS)
@Test func rejectsShortAliasedOrMisalignedAudioBuffers() {
    let list = AudioBufferList.allocate(maximumBuffers: 2)
    defer { list.unsafeMutablePointer.deallocate() }
    var pcm = [Float](repeating: 0, count: 8)
    pcm.withUnsafeMutableBytes { bytes in
        let data = bytes.baseAddress
        list[0] = AudioBuffer(mNumberChannels: 1, mDataByteSize: 16, mData: data)
        list[1] = AudioBuffer(mNumberChannels: 1, mDataByteSize: 16, mData: data?.advanced(by: 16))
        #expect(AudioProcessing.validatedPCM(list, frames: 4, channels: 2) != nil)
        #expect(AudioProcessing.validatedPCM(list, frames: 5, channels: 2) == nil)
        list[1].mData = data?.advanced(by: 12)
        #expect(AudioProcessing.validatedPCM(list, frames: 4, channels: 2) == nil)
        list[1].mData = data?.advanced(by: 17)
        #expect(AudioProcessing.validatedPCM(list, frames: 2, channels: 2) == nil)
    }
}
#endif

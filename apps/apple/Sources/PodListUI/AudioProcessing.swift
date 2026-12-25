#if os(macOS)
import AVFoundation
import MediaToolbox
import PodListAudio
import PodListDomain

// The tap owns the format-specific processor. The main actor replaces the mix
// when preferences change, without restarting playback or seeking the player.
private struct RenderState {
    var processor: OpaquePointer?
    var channels: UInt32 = 0
    let normalize: Int32
    let speech: Int32
    let mono: Int32
    let boost: Int32
    let timeline: PauseTimeline?
    let analysis: DownloadAnalysis?
}

@MainActor enum AudioProcessing {
    // Validate the layout supplied by the decoder before constructing any
    // Rust slices. Planar stereo must have two non-overlapping buffers.
    nonisolated static func validatedPCM(_ list: UnsafeMutableAudioBufferListPointer, frames: Int32,
                                         channels: UInt32) -> UnsafeMutablePointer<Float>? {
        guard (1...2).contains(channels), frames > 0, list.count == 1 || (list.count == 2 && channels == 2) else { return nil }
        let width: UInt32 = list.count == 2 ? 1 : channels
        let bytes = Int(frames) * Int(width) * MemoryLayout<Float>.stride
        for buffer in list {
            guard buffer.mNumberChannels == width, Int(buffer.mDataByteSize) >= bytes,
                  let data = buffer.mData, Int(bitPattern: data).isMultiple(of: MemoryLayout<Float>.alignment) else { return nil }
        }
        guard let first = list[0].mData else { return nil }
        if list.count == 2, let second = list[1].mData {
            let a = UInt(bitPattern: first), b = UInt(bitPattern: second)
            guard max(a,b) - min(a,b) >= UInt(bytes) else { return nil }
        }
        return first.assumingMemoryBound(to: Float.self)
    }

    /// Returns the loudness of a Download, which loads meanwhile: until it is ready, the level is found as it plays.
    @discardableResult
    static func attach(to item: AVPlayerItem, effects: ResolvedAudio, timeline: PauseTimeline? = nil) async -> DownloadAnalysis? {
        guard let tracks = try? await item.asset.loadTracks(withMediaType: .audio), !Task.isCancelled else { return nil }
        let mix = AVMutableAudioMix()
        let url = (item.asset as? AVURLAsset)?.url
        let analysis = url.flatMap { effects.normalizeVolume && $0.isFileURL && $0.pathExtension == "audio"
            ? DownloadAnalysis.request($0) : nil }
        mix.inputParameters = tracks.compactMap { track in
            var initial = RenderState(normalize: effects.normalizeVolume ? 1 : 0,
                speech: effects.enhanceSpeech == .strong ? 2 : effects.enhanceSpeech == .light ? 1 : 0,
                mono: effects.monoAudio ? 1 : 0, boost: effects.volumeBoost ? 1 : 0, timeline: timeline, analysis: analysis)
            return withUnsafeMutablePointer(to: &initial) { options in
                var callbacks = MTAudioProcessingTapCallbacks(version: kMTAudioProcessingTapCallbacksVersion_0,
                    clientInfo: options, init: { _, info, storage in
                        let state = UnsafeMutablePointer<RenderState>.allocate(capacity: 1)
                        state.initialize(to: info!.assumingMemoryBound(to: RenderState.self).pointee)
                        storage.pointee = UnsafeMutableRawPointer(state)
                    }, finalize: { tap in
                        let state = MTAudioProcessingTapGetStorage(tap).assumingMemoryBound(to: RenderState.self)
                        pl_destroy(state.pointee.processor)
                        state.deinitialize(count: 1); state.deallocate()
                    }, prepare: { tap, _, format in
                        let state = MTAudioProcessingTapGetStorage(tap).assumingMemoryBound(to: RenderState.self)
                        let f = format.pointee
                        pl_destroy(state.pointee.processor)
                        state.pointee.processor = nil
                        guard f.mFormatID == kAudioFormatLinearPCM, f.mFormatFlags & kAudioFormatFlagIsFloat != 0,
                              f.mBitsPerChannel == 32, (1...2).contains(f.mChannelsPerFrame),
                              (8000...192000).contains(f.mSampleRate) else { return }
                        state.pointee.channels = f.mChannelsPerFrame
                        state.pointee.processor = pl_create(Int32(f.mSampleRate), Int32(f.mChannelsPerFrame))
                    }, unprepare: { tap in
                        let state = MTAudioProcessingTapGetStorage(tap).assumingMemoryBound(to: RenderState.self)
                        pl_destroy(state.pointee.processor); state.pointee.processor = nil
                    }, process: { tap, frames, _, buffers, framesOut, flags in
                        var range = CMTimeRange.invalid
                        guard MTAudioProcessingTapGetSourceAudio(tap, frames, buffers, flags, &range, framesOut) == noErr,
                              framesOut.pointee > 0 else { return }
                        let state = MTAudioProcessingTapGetStorage(tap).assumingMemoryBound(to: RenderState.self).pointee
                        let list = UnsafeMutableAudioBufferListPointer(buffers)
                        guard let processor = state.processor, let frames = Int32(exactly: framesOut.pointee),
                              let left = AudioProcessing.validatedPCM(list, frames: frames, channels: state.channels) else { return }
                        let right = list.count == 2 ? list[1].mData?.assumingMemoryBound(to: Float.self) : nil
                        if flags.pointee & kMTAudioProcessingTapFlag_StartOfStream != 0 { pl_reset(processor) }
                        if let timeline = state.timeline, range.isValid {
                            _ = pl_analyze(processor, left, right, frames, range.start.seconds, timeline.strength)
                            timeline.record(since: pl_since(processor), through: range.end.seconds, onset: pl_onset(processor))
                        }
                        guard state.normalize != 0 || state.speech != 0 || state.mono != 0 || state.boost != 0 else { return }
                        if let gain = state.analysis?.ready.load(), range.isValid,
                           let from = gain.at(range.start.seconds) {
                            pl_gain(processor, from, gain.at(range.end.seconds) ?? from, frames)
                        }
                        pl_render(processor, left, right, frames,
                                  state.normalize, state.speech, state.mono, state.boost)
                    })
                var tap: MTAudioProcessingTap?
                guard MTAudioProcessingTapCreate(kCFAllocatorDefault, &callbacks,
                    kMTAudioProcessingTapCreationFlag_PostEffects, &tap) == noErr, let tap else { return nil }
                let params = AVMutableAudioMixInputParameters(track: track)
                params.audioTapProcessor = tap
                return params
            }
        }
        if !Task.isCancelled { item.audioMix = mix }
        return analysis
    }
}
#endif

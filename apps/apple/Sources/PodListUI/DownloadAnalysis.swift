#if os(macOS)
import AVFoundation
import CryptoKit
import PodListAudio
import Synchronization

/// One immutable table per active item. The tap only reads after publication.
final class DownloadGain: Sendable {
    let values: [Float]
    init(_ values: [Float]) { self.values = values }

    func at(_ seconds: Double) -> Float? {
        let x = seconds * 10
        guard x >= 0, x < Double(values.count) else { return nil }
        let index = Int(x)
        let a = values[index], b = values[min(index + 1, values.count - 1)]
        return a + (b - a) * Float(x - Double(index))
    }
}

final class DownloadAnalysis: Sendable {
    private static let queue = DispatchQueue(label: "app.podlist.download-analysis", qos: .utility)
    let ready = AtomicLazyReference<DownloadGain>()

    // Cached playback must not wait behind an unrelated long decode.
    static func request(_ url: URL) -> DownloadAnalysis {
        let slot = DownloadAnalysis()
        DispatchQueue.global(qos: .utility).async {
            guard let id = stamp(url) else { return }
            if let gain = cached(url, id) {
                _ = slot.ready.storeIfNil(gain)
            } else {
                queue.async {
                    guard stamp(url) == id, let gain = prepare(url) else { return }
                    _ = slot.ready.storeIfNil(gain)
                }
            }
        }
        return slot
    }

    static func schedule(_ url: URL) {
        queue.async { _ = prepare(url) }
    }

    // AudioFiles replaces completed files by rename. Capture inode and
    // nanosecond modification time as well as size, even for same-size ads.
    private static func stamp(_ url: URL) -> Data? {
        var info = stat()
        guard url.isFileURL, stat(url.path, &info) == 0, info.st_size > 0 else { return nil }
        let time = info.st_mtimespec
        return Data("v2/\(info.st_ino)/\(info.st_size)/\(time.tv_sec)/\(time.tv_nsec)\n".utf8)
    }

    private static func cached(_ url: URL, _ id: Data) -> DownloadGain? {
        let cache = url.appendingPathExtension("gain")
        guard let size = try? cache.resourceValues(forKeys: [.fileSizeKey]).fileSize, size <= 3_456_256,
              let data = try? Data(contentsOf: cache), data.starts(with: id),
              data.count > id.count + 32, (data.count - id.count - 32).isMultiple(of: 4),
              data.suffix(32).elementsEqual(SHA256.hash(data: data.dropLast(32))) else { return nil }
        var gains = [Float](repeating: 0, count: (data.count - id.count - 32) / 4)
        _ = gains.withUnsafeMutableBytes { data.copyBytes(to: $0, from: id.count..<(data.count - 32)) }
        guard gains.allSatisfy({ (0...4).contains($0) }), stamp(url) == id else { return nil }
        return DownloadGain(gains)
    }

    static func prepare(_ url: URL) -> DownloadGain? {
        guard let id = stamp(url) else { return nil }
        if let hit = cached(url, id) { return hit }
        guard let gain = try? decode(url), stamp(url) == id else { return nil }
        var bytes = id
        gain.values.withUnsafeBytes { bytes.append(contentsOf: $0) }
        bytes.append(contentsOf: SHA256.hash(data: bytes))
        let cache = url.appendingPathExtension("gain")
        try? bytes.write(to: cache, options: .atomic)
        guard stamp(url) == id else { try? FileManager.default.removeItem(at: cache); return nil }
        return gain
    }

    static func decode(_ url: URL) throws -> DownloadGain? {
        let file = try AVAudioFile(forReading: url, commonFormat: .pcmFormatFloat32, interleaved: true)
        let format = file.processingFormat
        guard (1...2).contains(format.channelCount), let rate = Int32(exactly: format.sampleRate),
              let buffer = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: 2048),
              let scan = pl_scan_create(rate, Int32(format.channelCount)) else { return nil }
        defer { pl_scan_destroy(scan) }
        var packets = 0
        let length = file.length
        while file.framePosition < length {
            if packets % 128 == 0 && !FileManager.default.fileExists(atPath: url.path) { return nil }
            try file.read(into: buffer, frameCount: AVAudioFrameCount(min(2048, length - file.framePosition)))
            if buffer.frameLength == 0 { break }
            let count = Int(buffer.frameLength * format.channelCount)
            guard let source = buffer.floatChannelData?[0] else { return nil }
            pl_scan_input(scan).update(from: source, count: count)
            guard pl_scan_push(scan, UInt(count)) == 1 else { return nil }
            packets += 1
        }
        let count = Int(pl_scan_finish(scan))
        guard count > 0 else { return nil }
        return DownloadGain(Array(UnsafeBufferPointer(start: pl_scan_gains(scan), count: count)))
    }
}
#endif

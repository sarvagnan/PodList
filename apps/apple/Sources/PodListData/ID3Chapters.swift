import Foundation
import PodListCore
import PodListDomain

/// The ID3v2.3/v2.4 tag at the start of audio, read by Rust `packages/core`.
public enum ID3Chapters {
    public static let initialProbeBytes = 16 * 1024

    public struct Tag: Decodable, Equatable, Sendable {
        public var chapters: [Chapter]
        /// The cover inside the audio.
        public var artwork: Artwork?
    }

    /// Fails for a tag that is too long to read.
    public static func tagSize(_ data: Data) throws -> Int? {
        try coreId3TagSize(bytes: data).map(Int.init)
    }

    /// Fails if `data` ends before the tag does: its chapters wouldn't be all of them.
    public static func parse(_ data: Data, audioURL: String) throws -> Tag {
        try ProtocolJSON.decode(Tag.self, from: coreReadId3TagJson(bytes: data, audioUrl: audioURL))
    }

    static func stored(_ file: URL, audioURL: String) throws -> Tag {
        let handle = try FileHandle(forReadingFrom: file)
        defer { try? handle.close() }
        var data = try handle.read(upToCount: initialProbeBytes) ?? Data()
        if let size = try tagSize(data), size > data.count {
            data.append(try handle.read(upToCount: size - data.count) ?? Data())
        }
        return try parse(data, audioURL: audioURL)
    }

    static func published(_ url: URL, publisher: any PublisherReader) async throws -> Tag {
        var data = try await publisher.readPrefix(url, bytes: initialProbeBytes)
        if let size = try tagSize(data), size > data.count {
            data.append(try await publisher.readRange(url, offset: data.count, length: size - data.count))
        }
        return try parse(data, audioURL: url.absoluteString)
    }
}

/// A picture inside an audio file. Its artwork address is the audio's, with the bytes it is at.
public struct PictureInAudio: Sendable {
    public let audioURL: String
    let offset: Int, length: Int

    public init?(_ artwork: URL) {
        guard let found = corePictureInAudio(url: artwork.absoluteString) else { return nil }
        audioURL = found.audioUrl; offset = Int(found.offset); length = Int(found.length)
    }

    public func read(_ file: URL) throws -> Data {
        let handle = try FileHandle(forReadingFrom: file)
        defer { try? handle.close() }
        try handle.seek(toOffset: UInt64(offset))
        return try handle.read(upToCount: length) ?? Data()
    }
    public func read(from publisher: any PublisherReader) async throws -> Data {
        guard let url = URL(string: audioURL) else { throw URLError(.badURL) }
        return try await publisher.readRange(url, offset: offset, length: length)
    }

    /// The SQL condition that `column` is the address of one.
    static func isOne(_ column: String) -> String { "coalesce(instr(\(column), '#podlist-picture='), 0) > 0" }
}

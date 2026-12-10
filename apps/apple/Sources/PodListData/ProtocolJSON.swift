import Foundation
import PodListDomain

public enum ProtocolJSON {
    private final class ThreadCoders {
        let encoder: JSONEncoder
        let compactEncoder: JSONEncoder
        let decoder: JSONDecoder

        init() {
            let encoder = JSONEncoder()
            encoder.outputFormatting = [.sortedKeys, .withoutEscapingSlashes]
            self.encoder = encoder

            let compactEncoder = JSONEncoder()
            compactEncoder.outputFormatting = [.withoutEscapingSlashes]
            self.compactEncoder = compactEncoder

            self.decoder = JSONDecoder()
        }
    }

    private static let threadKey = "app.podlist.ProtocolJSON.coders"

    private static var coders: ThreadCoders {
        let dict = Thread.current.threadDictionary
        if let existing = dict[threadKey] as? ThreadCoders {
            return existing
        }
        let created = ThreadCoders()
        dict[threadKey] = created
        return created
    }

    public static func encode<T: Encodable>(_ value: T) throws -> String {
        String(decoding: try coders.encoder.encode(value), as: UTF8.self)
    }

    /// Encodes JSON without sorting dictionary keys; use for internal persistence where
    /// deterministic key order is not compared byte-for-byte.
    package static func encodeCompact<T: Encodable>(_ value: T) throws -> String {
        String(decoding: try coders.compactEncoder.encode(value), as: UTF8.self)
    }

    public static func decode<T: Decodable>(_ type: T.Type = T.self, from text: String) throws -> T {
        try coders.decoder.decode(type, from: Data(text.utf8))
    }

    package static func decode<T: Decodable>(_ type: T.Type = T.self, from data: Data) throws -> T {
        try coders.decoder.decode(type, from: data)
    }

    // MARK: - Fast Played encode / decode

    private static let playedPrefix: [UInt8] = Array(#"{"at":"#.utf8)
    private static let userSuffix: [UInt8] = Array(#","source":{"_tag":"User"}}"#.utf8)
    private static let playbackDefaultSuffix: [UInt8] = Array(#","source":{"_tag":"Playback","playlistId":"default"}}"#.utf8)
    private static let playbackMiddle: [UInt8] = Array(#","source":{"_tag":"Playback","playlistId":""#.utf8)
    private static let playbackSuffix: [UInt8] = Array(#""}}"#.utf8)

    /// Produces byte-for-byte identical output to `ProtocolJSON.encode(played)` without
    /// instantiating a JSONEncoder for simple shapes.
    package static func encodePlayed(_ played: Played) throws -> String {
        switch played.source {
        case .user:
            return #"{"at":\#(played.at),"source":{"_tag":"User"}}"#
        case let .playback(playlistId):
            if playlistId.utf8.allSatisfy({ $0 >= 0x20 && $0 != 0x22 && $0 != 0x5C }) {
                return #"{"at":\#(played.at),"source":{"_tag":"Playback","playlistId":"\#(playlistId)"}}"#
            }
            return try encode(played)
        }
    }

    /// Fast scanner for the canonical `Played` JSON stored in `episode_state.played_source`,
    /// falling back to `JSONDecoder` for any unexpected shape.
    package static func decodePlayed(from text: String, playedAt: Int64? = nil) throws -> Played {
        var text = text
        if let parsed = text.withUTF8({ fastDecodePlayed($0, playedAt: playedAt) }) {
            return parsed
        }
        return try decode(Played.self, from: text)
    }

    package static func decodePlayed(from bytes: UnsafeBufferPointer<UInt8>, playedAt: Int64? = nil) throws -> Played {
        if let parsed = fastDecodePlayed(bytes, playedAt: playedAt) {
            return parsed
        }
        return try decode(Played.self, from: Data(bytes))
    }

    private static func fastDecodePlayed(_ bytes: UnsafeBufferPointer<UInt8>, playedAt: Int64?) -> Played? {
        let count = bytes.count
        // Minimum length: {"at":0,"source":{"_tag":"User"}} = 33 bytes
        guard count >= 33, let base = bytes.baseAddress else { return nil }
        guard memcmp(base, playedPrefix, 6) == 0 else { return nil }

        // Locate the comma terminating the `at` integer value using C memchr.
        guard let commaPtr = memchr(base.advanced(by: 6), Int32(0x2C), count - 6) else { return nil }
        let commaIndex = base.distance(to: commaPtr.assumingMemoryBound(to: UInt8.self))
        let numLen = commaIndex - 6
        guard numLen > 0, numLen <= 20 else { return nil }

        let at: Int64
        if let knownAt = playedAt, matchesDecimalInt64(base.advanced(by: 6), length: numLen, expected: knownAt) {
            at = knownAt
        } else if let parsedAt = parseDecimalInt64(base.advanced(by: 6), length: numLen) {
            at = parsedAt
        } else {
            return nil
        }

        let suffixLen = count - commaIndex
        let suffixPtr = base.advanced(by: commaIndex)

        // Case 1: ,"source":{"_tag":"User"}} (26 bytes)
        if suffixLen == 26 && memcmp(suffixPtr, userSuffix, 26) == 0 {
            return Played(at: at, source: .user)
        }

        // Case 2: ,"source":{"_tag":"Playback","playlistId":"default"}} (53 bytes)
        if suffixLen == 53 && memcmp(suffixPtr, playbackDefaultSuffix, 53) == 0 {
            return Played(at: at, source: .playback(playlistId: defaultPlaylistId))
        }

        // Case 3: ,"source":{"_tag":"Playback","playlistId":"<other>"}}
        if suffixLen >= 46 &&
           memcmp(suffixPtr, playbackMiddle, 43) == 0 &&
           memcmp(base.advanced(by: count - 3), playbackSuffix, 3) == 0 {
            let idPtr = suffixPtr.advanced(by: 43)
            let idLen = suffixLen - 46
            // Reject quotes, backslashes, or control characters; let JSONDecoder handle escapes.
            if memchr(idPtr, Int32(0x22), idLen) != nil || memchr(idPtr, Int32(0x5C), idLen) != nil {
                return nil
            }
            for k in 0..<idLen where idPtr[k] < 0x20 { return nil }
            let playlistId = String(decoding: UnsafeBufferPointer(start: idPtr, count: idLen), as: UTF8.self)
            return Played(at: at, source: .playback(playlistId: playlistId))
        }

        return nil
    }

    @inline(__always)
    private static func matchesDecimalInt64(_ ptr: UnsafePointer<UInt8>, length: Int, expected: Int64) -> Bool {
        // Fast verification without heap allocation by comparing digits from right to left.
        if expected == 0 {
            return length == 1 && ptr[0] == 0x30
        }
        var idx = length - 1
        var value = expected
        let negative = value < 0
        if negative {
            if value == Int64.min { return false }
            value = -value
        }
        let minIdx = negative ? 1 : 0
        if negative && ptr[0] != 0x2D { return false }
        while value > 0 {
            if idx < minIdx { return false }
            let digit = UInt8(value % 10) + 0x30
            if ptr[idx] != digit { return false }
            value /= 10
            idx -= 1
        }
        return idx == minIdx - 1
    }

    @inline(__always)
    private static func parseDecimalInt64(_ ptr: UnsafePointer<UInt8>, length: Int) -> Int64? {
        var i = 0
        var negative = false
        if ptr[0] == 0x2D {
            negative = true
            i = 1
            guard length > 1 else { return nil }
        }
        let first = ptr[i]
        guard first >= 0x30 && first <= 0x39 else { return nil }
        if first == 0x30 {
            return i + 1 == length && !negative ? 0 : nil
        }
        var magnitude: UInt64 = UInt64(first - 0x30)
        i += 1
        while i < length {
            let b = ptr[i]
            guard b >= 0x30 && b <= 0x39 else { return nil }
            let (mul, o1) = magnitude.multipliedReportingOverflow(by: 10)
            if o1 { return nil }
            let (sum, o2) = mul.addingReportingOverflow(UInt64(b - 0x30))
            if o2 { return nil }
            magnitude = sum
            i += 1
        }
        if negative {
            if magnitude == UInt64(Int64.max) + 1 { return Int64.min }
            guard magnitude <= UInt64(Int64.max) else { return nil }
            return -Int64(magnitude)
        } else {
            guard magnitude <= UInt64(Int64.max) else { return nil }
            return Int64(magnitude)
        }
    }
}

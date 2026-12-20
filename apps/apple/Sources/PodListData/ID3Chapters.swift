import Foundation
import PodListCore
import PodListDomain

/// Bounded ID3v2.3/v2.4 CHAP fallback backed by Rust `packages/core`.
public enum ID3Chapters {
    public static let initialProbeBytes = 16 * 1024
    public static let probeBytes = 512 * 1024

    public static func tagSize(_ data: Data) -> Int? {
        coreId3TagSize(bytes: data).map(Int.init)
    }

    public static func parse(_ data: Data) -> [Chapter] {
        guard let raw = try? coreParseId3ChaptersJson(bytes: Data(data.prefix(probeBytes))),
              let decoded = try? JSONDecoder().decode([Chapter].self, from: Data(raw.utf8)) else {
            return []
        }
        return decoded
    }
}

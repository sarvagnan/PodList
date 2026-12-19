import Foundation
import PodListData
import PodListUI

// Resolve only selected ranges, in display order, including virtual rows that
// never entered the GPUI cache. A stale snapshot must never edit different rows.
struct Batch: Decodable {
    let generation: UInt64
    let ranges: [[Int]]
    let target: String
    let boundary: Int?
}

extension EpisodeOrder {
    func resolve(_ selection: Batch) async throws -> [String]? {
        guard selection.generation == generation else { return nil }
        var ids: [String] = [], offset = -1, end = 0
        var page = [EpisodeSummary]()
        for pair in selection.ranges {
            guard pair.count == 2, pair[0] >= end, pair[0] < pair[1], pair[1] <= count else { return nil }
            end = pair[1]
            for i in pair[0]..<end {
                let start = i / Self.block * Self.block
                if offset != start {
                    guard let rows = try await rows(at: start) else { return nil }
                    page = rows; offset = start
                }
                guard page.indices.contains(i - start) else { return nil }
                ids.append(page[i - start].id)
            }
        }
        return ids
    }
}

import PodListData

/// Keep the same compact ordering as the native table. Only visible summaries
/// and a small lookahead cross the JSON bridge. An order and its summaries
/// must refer to the same list revision, especially for reusable Entry rowids.
struct EpisodeOrder: Sendable {
    static let block = 64
    let generation: UInt64
    let store: EpisodeStore
    let list: EpisodeListQuery?
    let revision: Int64?
    let rowIDs: [Int64]
    let ids: [String]
    var count: Int { list == nil ? ids.count : rowIDs.count }

    init(store: EpisodeStore, list: EpisodeListQuery?, downloads: [String], generation: UInt64) async throws {
        self.store = store
        self.list = list
        self.generation = generation
        if let list {
            if list.usesEntryIdentity {
                let entries = try await store.entryOrder(list, generation: generation)
                rowIDs = entries.value.map(\.rowID)
                ids = entries.value.map(\.id)
                revision = entries.episodeListRevision
            } else {
                let order = try await store.order(list, generation: generation)
                rowIDs = order.value
                revision = order.episodeListRevision
                ids = []
            }
        } else {
            revision = nil
            rowIDs = []
            ids = downloads
        }
    }

    func index(of selected: String, near index: Int) async throws -> Int {
        let fallback = min(index, max(0, count - 1))
        guard !selected.isEmpty else { return fallback }
        if list == nil || list?.usesEntryIdentity == true {
            if ids.indices.contains(index), ids[index] == selected { return index }
            return ids.firstIndex(of: selected) ?? fallback
        }
        let match = try await store.identities(ids: [selected], generation: generation)
        guard let rowID = match.value.first?.rowID else { return fallback }
        if rowIDs.indices.contains(index), rowIDs[index] == rowID { return index }
        return rowIDs.firstIndex(of: rowID) ?? fallback
    }

    func rows(at start: Int) async throws -> [EpisodeSummary]? {
        let range = start..<min(count, start + Self.block)
        if let list {
            let result = try await store.summaries(list, rowIDs: Array(rowIDs[range]), generation: generation)
            guard result.episodeListRevision == revision, result.value.count == range.count else { return nil }
            return result.value
        }
        return try await store.summaries(ids: Array(ids[range]), generation: generation).value
    }
}

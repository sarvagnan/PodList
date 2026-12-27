#if os(macOS)
import AppKit
import Foundation
import PodListData
import UniformTypeIdentifiers

extension EpisodeStore {
    /// Item providers request off-screen metadata only when a destination asks for data.
    /// AppKit's synchronous table methods can use the pinned cache for on-screen items.
    @MainActor func pasteboardProviders(ids: [String]) -> [NSItemProvider] {
        ids.map { id in pasteboardProvider { id } }
    }

    @MainActor func pasteboardProviders(snapshot: StoreEpisodeSelectionSnapshot, generation: UInt64) -> [NSItemProvider] {
        if let ids = snapshot.knownIDs { return pasteboardProviders(ids: ids) }
        return snapshot.indexes.subtracting(snapshot.ignoredIndexes).compactMap { index in
            if let entryIDs = snapshot.entryIDs, entryIDs.indices.contains(index) {
                let id = entryIDs[index]
                return pasteboardProvider { id }
            }
            guard snapshot.order.indices.contains(index) else { return nil }
            let rowID = snapshot.order[index]
            return pasteboardProvider {
                try await identities(rowIDs: [rowID], generation: generation).value.first?.id
            }
        }
    }

    @MainActor private func pasteboardProvider(resolve: @escaping @Sendable () async throws -> String?) -> NSItemProvider {
        let provider = NSItemProvider()
        for type in [UTType.utf8PlainText, .url] {
            provider.registerDataRepresentation(forTypeIdentifier: type.identifier, visibility: .all) { completion in
                let task = Task {
                    do {
                        guard let id = try await resolve() else { throw CocoaError(.fileNoSuchFile) }
                        let summary = try await summaries(ids: [id], generation: 0).value.first
                        let url = ShareLinks.web(summary?.shareURL)
                        if type == .url {
                            guard let url else { throw CocoaError(.fileNoSuchFile) }
                            completion(Data(url.absoluteString.utf8), nil)
                        } else {
                            let text = SelectionCopyContent(title: summary?.title ?? "Episode details pending sync", url: url).text
                            completion(Data(text.utf8), nil)
                        }
                    } catch { completion(nil, error) }
                }
                let progress = Progress(totalUnitCount: 1)
                progress.cancellationHandler = { task.cancel() }
                return progress
            }
        }
        return provider
    }

    @MainActor func readingDrag(snapshot: StoreEpisodeSelectionSnapshot, generation: UInt64,
                                 playlistID: String?) -> NSItemProvider {
        let provider = NSItemProvider()
        for type in [UTType.podListEpisode, .url, .utf8PlainText] {
            provider.registerDataRepresentation(forTypeIdentifier: type.identifier, visibility: .all) { completion in
                let task = Task {
                    do {
                        let ids = try await snapshot.resolve(using: self, generation: generation)
                        let metadata = try await summaries(ids: ids, generation: generation).value
                        let found = Dictionary(metadata.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })
                        let references = ids.map { id in
                            DraggedEpisode(episodeID: id, title: found[id]?.title ?? "Episode details pending sync")
                        }
                        guard let first = references.first else { throw CocoaError(.fileNoSuchFile) }
                        let title = first.title ?? "Episode"
                        let url = first.episodeID.flatMap { ShareLinks.web(found[$0]?.shareURL) }
                        switch type {
                        case .utf8PlainText: completion(Data(title.utf8), nil)
                        case .url:
                            guard let url else { throw CocoaError(.fileNoSuchFile) }
                            completion(url.dataRepresentation, nil)
                        default:
                            let transfer = EpisodeTransfer(episodes: references, sourcePlaylistID: playlistID, title: title, shareURL: url)
                            completion(try transfer.encoded(), nil)
                        }
                    } catch { completion(nil, error) }
                }
                let progress = Progress(totalUnitCount: 1)
                progress.cancellationHandler = { task.cancel() }
                return progress
            }
        }
        return provider
    }
}

struct StoredEpisodeDrag: Sendable {
    let rowID: Int64
    let id: String?
    let summary: EpisodeSummary?
    let lookup: EpisodePasteboardLookup?
}

/// AppKit promises must supply the requested representation during the
/// callback. Off-screen promises use an indexed read with no busy timeout.
@MainActor
final class EpisodePasteboardProvider: NSObject, NSPasteboardItemDataProvider {
    private let id: String?
    private let summary: EpisodeSummary?
    private let source: StoredEpisodeDrag?
    private let lookup: EpisodePasteboardLookup?
    private let drag: Bool
    private let sourcePlaylistID: String?

    private init(id: String?, summary: EpisodeSummary?, lookup: EpisodePasteboardLookup?, drag: Bool,
                 source: StoredEpisodeDrag? = nil, sourcePlaylistID: String? = nil) {
        self.id = id
        self.summary = summary
        self.lookup = lookup
        self.drag = drag
        self.source = source
        self.sourcePlaylistID = sourcePlaylistID
    }

    static func copy(ids: [String], rows: StoreEpisodeRows) {
        guard !ids.isEmpty else { return }
        let items = ids.map { id in
            EpisodePasteboardProvider(id: id, summary: rows.summary(for: id), lookup: rows.store?.pasteboardLookup, drag: false).item()
        }
        let pasteboard = NSPasteboard.general
        pasteboard.clearContents()
        pasteboard.writeObjects(items)
    }

    static func drag(_ source: StoredEpisodeDrag, playlistID: String? = nil) -> NSPasteboardItem {
        EpisodePasteboardProvider(id: source.id, summary: source.summary, lookup: source.lookup, drag: true,
                                  source: source, sourcePlaylistID: playlistID).item()
    }

    static func dragProvider(_ source: StoredEpisodeDrag) -> EpisodePasteboardProvider {
        EpisodePasteboardProvider(id: source.id, summary: source.summary, lookup: source.lookup, drag: true, source: source)
    }

    private func item() -> NSPasteboardItem {
        let item = NSPasteboardItem()
        // Match EpisodeTransfer for drags. Copy still prefers the formatted text.
        let types: [NSPasteboard.PasteboardType] = drag
            ? [.init(UTType.podListEpisode.identifier), .URL, .string]
            : [.string, .URL]
        item.setDataProvider(self, forTypes: types)
        return item
    }

    func pasteboard(_ pasteboard: NSPasteboard?, item: NSPasteboardItem, provideDataForType type: NSPasteboard.PasteboardType) {
        let metadata: EpisodePasteboardLookup.Metadata?
        if summary != nil { metadata = nil }
        else if let id { metadata = lookup?.metadata(id: id) }
        else if let source { metadata = lookup?.metadata(rowID: source.rowID) }
        else { metadata = nil }
        guard let id = id ?? metadata?.id else { return }
        let title = summary?.title ?? metadata?.title ?? "Episode details pending sync"
        let url = ShareLinks.web(summary?.shareURL) ?? metadata?.url
        switch type {
        case .string:
            item.setString(drag ? title : SelectionCopyContent(title: title, url: url).text, forType: .string)
        case .URL:
            if let url { item.setData(url.dataRepresentation, forType: .URL) }
        case .init(UTType.podListEpisode.identifier):
            let transfer = EpisodeTransfer(episodes: [DraggedEpisode(episodeID: id, title: title)],
                                           sourcePlaylistID: sourcePlaylistID, title: title, shareURL: url)
            if let data = try? transfer.encoded() { item.setData(data, forType: type) }
        default:
            break
        }
    }
}
#endif

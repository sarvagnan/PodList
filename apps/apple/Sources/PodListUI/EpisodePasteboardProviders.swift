#if os(macOS)
import AppKit
import Foundation
import PodListData
import UniformTypeIdentifiers

extension EpisodeStore {
    /// Item providers request off-screen metadata only when a destination asks for data.
    /// AppKit's synchronous table methods can use the pinned cache for on-screen items.
    @MainActor func pasteboardProviders(ids: [String]) -> [NSItemProvider] {
        ids.map { id in
            let provider = NSItemProvider()
            provider.registerDataRepresentation(forTypeIdentifier: UTType.utf8PlainText.identifier, visibility: .all) { completion in
                let task = Task {
                    do {
                        let summary = try await summaries(ids: [id], generation: 0).value.first
                        let text = SelectionCopyContent(title: summary?.title ?? "Episode details pending sync",
                                                        url: ShareLinks.web(summary?.shareURL)).text
                        completion(Data(text.utf8), nil)
                    } catch { completion(nil, error) }
                }
                let progress = Progress(totalUnitCount: 1)
                progress.cancellationHandler = { task.cancel() }
                return progress
            }
            provider.registerDataRepresentation(forTypeIdentifier: UTType.url.identifier, visibility: .all) { completion in
                let task = Task {
                    do {
                        let summary = try await summaries(ids: [id], generation: 0).value.first
                        guard let url = ShareLinks.web(summary?.shareURL) else { throw CocoaError(.fileNoSuchFile) }
                        completion(Data(url.absoluteString.utf8), nil)
                    } catch { completion(nil, error) }
                }
                let progress = Progress(totalUnitCount: 1)
                progress.cancellationHandler = { task.cancel() }
                return progress
            }
            return provider
        }
    }

    @MainActor func pasteboardProviders(snapshot: StoreEpisodeSelectionSnapshot, generation: UInt64) -> [NSItemProvider] {
        let provider = NSItemProvider()
        provider.registerDataRepresentation(forTypeIdentifier: UTType.utf8PlainText.identifier, visibility: .all) { completion in
            let task = Task {
                do {
                    let ids = try await snapshot.resolve(using: self, generation: generation)
                    let summaries = try await summaries(ids: ids, generation: generation).value
                    let contents = summaries.map {
                        SelectionCopyContent(title: $0.title, url: ShareLinks.web($0.shareURL)).text
                    }
                    completion(Data(contents.joined(separator: "\n").utf8), nil)
                } catch { completion(nil, error) }
            }
            let progress = Progress(totalUnitCount: 1)
            progress.cancellationHandler = { task.cancel() }
            return progress
        }
        return [provider]
    }
}

struct StoredEpisodeDrag: Sendable {
    let rowID: Int64
    let id: String?
    let summary: EpisodeSummary?
    let lookup: EpisodePasteboardLookup?
}

/// AppKit promises must supply the requested representation during the
/// callback. The retained catalogue can answer an off-screen ID by lookup
/// while the current stage still keeps it available for legacy destinations.
@MainActor
final class EpisodePasteboardProvider: NSObject, NSPasteboardItemDataProvider {
    private let id: String?
    private let summary: EpisodeSummary?
    private let source: StoredEpisodeDrag?
    private let library: LibraryModel
    private let drag: Bool
    private let sourcePlaylistID: String?

    private init(id: String?, summary: EpisodeSummary?, library: LibraryModel, drag: Bool,
                 source: StoredEpisodeDrag? = nil, sourcePlaylistID: String? = nil) {
        self.id = id
        self.summary = summary
        self.library = library
        self.drag = drag
        self.source = source
        self.sourcePlaylistID = sourcePlaylistID
    }

    static func copy(ids: [String], rows: StoreEpisodeRows, library: LibraryModel) {
        guard !ids.isEmpty else { return }
        let items = ids.map { id in
            EpisodePasteboardProvider(id: id, summary: rows.summary(for: id), library: library, drag: false).item()
        }
        let pasteboard = NSPasteboard.general
        pasteboard.clearContents()
        pasteboard.writeObjects(items)
    }

    static func drag(_ source: StoredEpisodeDrag, library: LibraryModel, playlistID: String? = nil) -> NSPasteboardItem {
        EpisodePasteboardProvider(id: source.id, summary: source.summary, library: library, drag: true,
                                  source: source, sourcePlaylistID: playlistID).item()
    }

    static func dragProvider(_ source: StoredEpisodeDrag, library: LibraryModel) -> EpisodePasteboardProvider {
        EpisodePasteboardProvider(id: source.id, summary: source.summary, library: library, drag: true, source: source)
    }

    private func item() -> NSPasteboardItem {
        let item = NSPasteboardItem()
        var types: [NSPasteboard.PasteboardType] = [.string, .URL]
        if drag { types.append(.init(UTType.podListEpisode.identifier)) }
        item.setDataProvider(self, forTypes: types)
        return item
    }

    func pasteboard(_ pasteboard: NSPasteboard?, item: NSPasteboardItem, provideDataForType type: NSPasteboard.PasteboardType) {
        let metadata: EpisodePasteboardLookup.Metadata?
        if id == nil, let source { metadata = source.lookup?.metadata(rowID: source.rowID) }
        else { metadata = nil }
        guard let id = id ?? metadata?.id else { return }
        let title = summary?.title ?? metadata?.title ?? library.episodeTitle(id)
        let url = ShareLinks.web(summary?.shareURL) ?? metadata?.url ?? library.episodeShareURL(id)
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

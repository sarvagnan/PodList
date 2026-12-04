#if os(macOS)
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
                                                        url: summary?.shareURL.flatMap(URL.init(string:))).text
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
                        guard let url = summary?.shareURL.flatMap(URL.init(string:)) else { throw CocoaError(.fileNoSuchFile) }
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
}
#endif

#if os(iOS)
import SwiftUI

struct PhoneSelectionBar: View {
    let app: ApplicationModel
    let editing: PlaylistEditingModel
    let playlists: [BrowseItem]
    let rows: [BrowseEpisode]
    let selection: Set<String>
    let done: () -> Void
    @State private var batch: Batch?

    private struct Batch: Identifiable {
        let id = UUID()
        let first: BrowseEpisode
        let ids: [String]
    }

    var body: some View {
        HStack {
            Text("\(selection.count) Selected").monospacedDigit()
            Spacer()
            Button("Add to Playlist", systemImage: "plus") {
                let selected = rows.filter { selection.contains($0.id) }
                if let first = selected.first { batch = Batch(first: first, ids: selected.map(\.id)) }
            }.labelStyle(.iconOnly).frame(width: 44, height: 44)
            Menu("Episode Actions", systemImage: "ellipsis.circle") {
                Button("Star") { edit { await editing.setStar($0, starred: true) } }
                Button("Unstar") { edit { await editing.setStar($0, starred: false) } }
                Button("Mark Played") { edit { await editing.markPlayed($0, played: true) } }
                Button("Mark Unplayed") { edit { await editing.markPlayed($0, played: false) } }
                if app.supportsManualDownloads {
                    Button("Download") {
                        let ids = rows.compactMap { row -> String? in
                            guard selection.contains(row.id), !row.isPlaceholder else { return nil }
                            let phase = app.downloadStatus(for: row.id)?.phase
                            return phase == nil || phase == .failed ? row.id : nil
                        }
                        if !ids.isEmpty { app.download(ids) }
                        done()
                    }
                }
            }.labelStyle(.iconOnly).frame(width: 44, height: 44)
        }
        .disabled(selection.isEmpty || editing.busy)
        .padding(.horizontal).background(.bar)
        .sheet(item: $batch) { batch in
            PhoneAddToPlaylist(episode: batch.first, playlists: playlists, library: app.library,
                               editing: editing, batch: batch.ids, added: done)
        }
    }

    private var selectedIDs: [String] { rows.compactMap { selection.contains($0.id) ? $0.id : nil } }

    private func edit(_ change: @escaping @MainActor ([String]) async -> Bool) {
        let ids = selectedIDs
        guard !ids.isEmpty else { return }
        Task { if await change(ids) { done() } }
    }
}

/// The system Undo manager holds a reference to the same history step as the
/// inline buttons. A stale shake gesture can never undo an unrelated edit.
struct PhoneUndoBridge: ViewModifier {
    let editing: PlaylistEditingModel?
    @Environment(\.undoManager) private var manager
    @State private var lastRedo: UUID?

    func body(content: Content) -> some View {
        content.onChange(of: editing?.history.undo?.id) { previous, next in
            guard let editing, let manager else { return }
            defer { lastRedo = editing.history.redo?.id }
            if let next, next == lastRedo { return }
            if let previous, previous == editing.history.redo?.id { return }
            editing.registerIntentUndo(manager, since: previous)
        }
        .onDisappear { if let editing { manager?.removeAllActions(withTarget: editing) } }
    }
}
#endif

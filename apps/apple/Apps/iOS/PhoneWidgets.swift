import Foundation
import PodListUI
import PodListDomain
import PodListData
import WidgetKit

@MainActor enum PhoneWidgets {
    static func follow(_ app: ApplicationModel) async {
        guard let library = app.library, let db = app.database else { clear(); return }
        let changes = await db.subscribeToLibraryChanges()
        var revision = changes.revision
        await refresh(app, database: db, library: library)
        for await _ in changes.updates {
            guard !Task.isCancelled else { return }
            let batch = await db.libraryChanges(since: revision, publishedOnly: true)
            switch batch {
            case .reset(let through): revision = through
            case .changes(let through, let values):
                revision = through
                guard values.contains(where: { $0.affectsEpisodeMetadata || $0.catalogueComplete ||
                    !$0.stateParts.isDisjoint(with: ["playlist", "setting", "entry_index"]) }) else { continue }
            }
            do { try await Task.sleep(for: .milliseconds(350)) } catch { return }
            await refresh(app, database: db, library: library)
        }
    }

    static func clear() {
        guard let file = WidgetLibrary.file, FileManager.default.fileExists(atPath: file.path) else { return }
        try? FileManager.default.removeItem(at: file)
        WidgetCenter.shared.reloadAllTimelines()
    }

    private static func refresh(_ app: ApplicationModel, database: LocalDatabase, library: LibraryModel) async {
        guard let file = WidgetLibrary.file, library.snapshot.isReady else { return }
        let state = library.state
        let active = state.playlists.first { $0.id == state.activePlaylistId }
        let store = database.episodeStore
        guard let newest = try? await store.firstScreen(.search(""), size: 4, generation: 0).value else { return }
        var current: WidgetLibrary.Item?
        if let id = active?.cursor,
           let row = try? await store.summaries(ids: [id], generation: 0).value.first, !row.isPlaceholder {
            current = .init(id: id, name: row.title, url: PodListLink.episode(id).url)
        }
        guard !Task.isCancelled, app.database === database else { return }
        let snapshot = WidgetLibrary(device: library.deviceID, current: current, active: active?.name ?? "",
            playlists: state.playlists.map { .init(id: $0.id, name: $0.name, url: PodListLink.playlist($0.id).url) },
            recent: newest.map { .init(id: $0.id, name: $0.title, url: PodListLink.episode($0.id).url) })
        guard snapshot != WidgetLibrary.read() else { return }
        do {
            try JSONEncoder().encode(snapshot).write(to: file, options: [.atomic, .completeFileProtection])
            WidgetCenter.shared.reloadAllTimelines()
        } catch { /* Protected storage may be locked. Retry on the next update. */ }
    }

    static func perform(_ command: WidgetCommand, playlist: WidgetPlaylist?, expected: String?) async throws {
        let app = PodListSession.app
        await app.prepareForIntent()
        guard let library = app.library, let editor = app.editing else { throw WidgetFailure.missing }
        let state = library.state
        switch command {
        case .resume, .star:
            guard let id = state.playlists.first(where: { $0.id == state.activePlaylistId })?.cursor,
                  expected == nil || expected == library.deviceID + ":" + id else { throw WidgetFailure.missing }
            if command == .resume { _ = try await app.actions.perform("play") }
            else { _ = try await app.actions.perform("set_starred", arguments: ["episode_ids": [.string(id)], "starred": true]) }
        case .switchPlaylist:
            guard let playlist, let target = state.playlists.first(where: { library.deviceID + ":" + $0.id == playlist.id }) else {
                throw WidgetFailure.missing
            }
            if target.id == state.activePlaylistId { return }
            let changed = await editor.edit(name: "Switch Playlist", reload: true) { latest in
                guard let target = latest.playlists.first(where: { $0.id == target.id }) else { return [] }
                var edits: [Change] = [.setActivePlaylist(playlistId: target.id)]
                if target.cursor == nil, let first = target.entries.first {
                    edits.append(.setCursor(playlistId: target.id, episodeId: first.episodeId))
                }
                return edits
            }
            if !changed { throw WidgetFailure.missing }
        }
    }
}

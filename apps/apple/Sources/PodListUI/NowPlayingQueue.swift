#if os(macOS)
import AppKit
import SwiftUI
import PodListData
import PodListDomain

struct PlaybackQueueSummary: Equatable, Sendable {
    let name: String
    let countText: String
    let compactCountText: String
    let accessibilityValue: String
    let currentID: String?

    init(_ entries: PlaylistEntryLookup, loaded: PlaybackQueueTarget?) {
        let playlist = entries.playlist
        name = playlist.name
        let count = playlist.entries.count
        // The cursor can advance before the loaded episode finishes playing.
        // If Clear on Played removed it, no remaining row is current yet.
        let candidate: String?
        if let loaded { candidate = loaded.playlistID == playlist.id ? loaded.episodeID : nil }
        else { candidate = playlist.cursor }
        if let candidate, let index = entries.index(of: candidate) {
            currentID = candidate
            compactCountText = "\(index + 1) of \(count)"
            countText = "Episode \(compactCountText)"
        } else {
            currentID = nil
            compactCountText = "\(count)"
            countText = count == 1 ? "1 episode" : "\(count) episodes"
        }
        accessibilityValue = "\(name), \(countText)"
    }

    @concurrent static func prepare(_ library: LibraryModel, loaded: PlaybackQueueTarget?) async -> Self? {
        guard let entries = library.playlistEntries(library.state.activePlaylistId) else { return nil }
        return Self(entries, loaded: loaded)
    }
}

@MainActor struct NowPlayingQueueCommand {
    let playlistID: String
    let episodeID: String
    let canMoveUp: Bool
    let canMoveDown: Bool
    let loaded: PlaybackQueueTarget?
    let origin: EditOrigin?
    var metadata: EpisodeCommandMetadata? = nil

    @discardableResult
    func play(_ editing: PlaylistEditingModel?) -> Task<Void, Never>? {
        guard let editing else { return nil }
        return EditOrigin.start(origin) { await editing.playFromQueue(playlistID: playlistID, episodeID: episodeID) }
    }

    @discardableResult
    func remove(_ editing: PlaylistEditingModel?) -> Task<Void, Never>? {
        guard let editing else { return nil }
        return EditOrigin.start(origin) { await editing.removeFromQueue(playlistID: playlistID, episodeID: episodeID) }
    }

    func move(_ editing: PlaylistEditingModel?, down: Bool) {
        guard let editing, down ? canMoveDown : canMoveUp else { return }
        EditOrigin.start(origin) {
            await editing.moveInQueue(playlistID: playlistID, episodeID: episodeID, loaded: loaded, down: down)
        }
    }

    /// The Entry dragged from this list, unless something else was dropped or the list changed meanwhile.
    static func dragged(_ values: [EpisodeTransfer], playlistID: String, copying: Bool = false) -> String? {
        // An Episode can occur only once in a Playlist. A requested copy
        // must never move the original Entry.
        guard !copying, values.count == 1, let value = values.first, value.isValid,
              value.sourcePlaylistID == playlistID, value.episodes.count == 1 else { return nil }
        return value.episodes.first?.episodeID
    }
}

/// A focused scope gates every covered Library selection, even when Up Next has no selection.
struct NowPlayingQueueCommandScope {
    let isOpen: Bool
    let librarySelection: (() -> Void)?
    let queueSelection: NowPlayingQueueCommand?

    var visibleQueueSelection: NowPlayingQueueCommand? { isOpen ? queueSelection : nil }
    var visibleLibrarySelection: (() -> Void)? { isOpen ? nil : librarySelection }

    @MainActor func episodeTarget(library: EpisodeCommandContext?, playing: NowPlayingEpisodeContext?) -> EpisodeMenuTarget {
        if let queue = visibleQueueSelection { return .init(ids: [queue.episodeID], metadata: queue.metadata) }
        if isOpen { return .init(ids: playing.map { [$0.id] } ?? [], metadata: playing?.metadata) }
        return .init(ids: library?.ids ?? [], metadata: library?.commandMetadata, selection: library?.storedSelection)
    }
}

struct EpisodeMenuTarget {
    let ids: [String]
    let metadata: EpisodeCommandMetadata?
    var selection: StoreEpisodeRows.Selection? = nil

    @MainActor func podcastDestination(in library: LibraryModel) -> String? {
        guard ids.count == 1, let id = ids.first else { return nil }
        let subscriptionID: String?
        if let summary = selection?.summary, summary.id == id {
            subscriptionID = summary.subscriptionID
        } else if let detail = selection?.detail, detail.episode.id == id {
            subscriptionID = detail.episode.subscriptionId
        } else {
            subscriptionID = metadata?.id == id ? metadata?.subscriptionID : nil
        }
        guard let subscriptionID, library.activeSubscription(subscriptionID) != nil else { return nil }
        return subscriptionID
    }
}

private struct NowPlayingQueueSelectionKey: FocusedValueKey {
    typealias Value = NowPlayingQueueCommand
}

extension FocusedValues {
    var podListQueueSelection: NowPlayingQueueCommand? {
        get { self[NowPlayingQueueSelectionKey.self] }
        set { self[NowPlayingQueueSelectionKey.self] = newValue }
    }
}

struct NowPlayingQueueInput: Equatable {
    let identity: LibraryProjectionIdentity
    let loaded: PlaybackQueueTarget?
}

struct NowPlayingQueue: SwiftUI.View {
    private struct Row: Identifiable, Equatable, Sendable {
        let id: String
        let title: String
        let number: Int
        let subtitle: String
        let artwork: URL?
        let podcast: String
        let initials: String
        let canMoveUp: Bool
        let canMoveDown: Bool
    }

    private struct Choice: Identifiable, Equatable, Sendable {
        let id: String
        let name: String
        let active: Bool
    }

    private struct Contents: Equatable, Sendable {
        let playlistID: String
        let summary: PlaybackQueueSummary
        let firstUpcoming: Int
        let rows: [Row]
        let rowIndex: [String: Int]
        let choices: [Choice]
    }

    let library: LibraryModel
    let app: ApplicationModel
    let controller: PlaybackController
    let focus: NowPlayingFocusBindings
    private var editing: PlaylistEditingModel? { app.editing }
    let openPlaylist: () -> Void
    let presentation: NowPlayingPresentation
    @Environment(\.libraryEditOrigin) private var origin
    @State private var contents: Contents?
    @State private var contentsInput: NowPlayingQueueInput?
    @State private var selected: String?
    @State private var selectedMetadata: EpisodeCommandMetadata?

    var body: some SwiftUI.View {
        #if DEBUG
        let _ = app.nowPlayingListBodyEvaluated?(.upNext)
        #endif
        let input = NowPlayingQueueInput(identity: library.snapshotIdentity, loaded: controller.queueTarget)
        let switching = presentation.choosingPlaylist
        let selectedCommand = if !switching, contentsInput == input, let selected, let contents,
                                 let index = contents.rowIndex[selected] {
            command(contents.rows[index], contents: contents, loaded: input.loaded,
                    metadata: selectedMetadata?.id == selected ? selectedMetadata : nil)
        } else { nil as NowPlayingQueueCommand? }
        VStack(alignment: .leading, spacing: 10) {
            HStack(alignment: .top) {
                VStack(alignment: .leading, spacing: 4) {
                    Text("Up Next").macContentFont(.title3.weight(.semibold))
                    if let contents {
                        Text("\(contents.summary.name) · \(contents.summary.countText)").lineLimit(1)
                            .macContentFont(.caption).foregroundStyle(MacReadableSecondaryStyle())
                    }
                }
                Spacer()
                if !switching, contents?.summary.currentID != nil {
                    Button("Current Episode", systemImage: "scope") { presentation.revealCurrentEpisode() }
                        .labelStyle(.iconOnly)
                        .help("Scroll to the current episode")
                        .accessibilityIdentifier("nowPlaying.currentEpisode")
                }
                Button(switching ? "Done" : "Switch Playlist", systemImage: switching ? "checkmark" : "music.note.list") {
                    presentation.choosingPlaylist.toggle()
                }
                .disabled(editing == nil || contents == nil)
                .help(switching ? "Return to Up Next" : "Choose a Playlist without starting playback")
                .accessibilityIdentifier("nowPlaying.switchPlaylist")
                .modifier(focus.modifier(.upNext, enabled: editing != nil && contents != nil))
            }
            if let contents {
                if switching { playlistChoices(contents.choices) }
                else { queue(contents, loaded: contentsInput?.loaded) }
            } else {
                ProgressView("Loading Up Next…").frame(maxWidth: .infinity, maxHeight: .infinity)
            }
            Button(action: openPlaylist) {
                Text("Open Active Playlist").foregroundStyle(MacRowAccentStyle())
                    .frame(minHeight: 20).contentShape(Rectangle())
            }
            .buttonStyle(.borderless)
            .help("Show the Active Playlist in the Library")
        }
        .padding(.horizontal, 20).padding(.vertical, 16)
        .focusedSceneValue(\.podListQueueSelection, selectedCommand)
        .task(id: input) {
            guard let database = app.database else {
                _ = await refresh(input, store: nil)
                return
            }
            await observeLibraryResults(in: database, affects: { $0.affectsEpisodeMetadata }) { minimum, _ in
                guard let revision = await refresh(input, store: database.episodeStore, minimum: minimum) else { return nil }
                return (revision, nil)
            }
        }
        .task(id: EpisodeMetadataRequest(selected, in: app.database)) {
            guard let selected, let database = app.database else { selectedMetadata = nil; return }
            await observeLibraryResults(in: database, affects: { $0.affectsEpisodeMetadata }) { minimum, _ in
                guard let result = try? await database.episodeStore.detail(selected), result.revision >= minimum else { return nil }
                let metadata = await Self.prepareCommand(selected, detail: result.value)
                guard !Task.isCancelled else { return nil }
                if selectedMetadata != metadata { selectedMetadata = metadata }
                return (result.revision, nil)
            }
        }
    }

    @concurrent private static func prepareCommand(_ id: String, detail: EpisodeDetail?) async -> EpisodeCommandMetadata {
        EpisodeCommandMetadata(id: id, detail: detail)
    }

    private func refresh(_ input: NowPlayingQueueInput, store: EpisodeStore?, minimum: Int64 = 0) async -> Int64? {
        let previous = contents
        let result = await Self.prepareUpdate(library, loaded: input.loaded, store: store, previous: previous)
        guard !Task.isCancelled, result.revision >= minimum else { return nil }
        if contents?.playlistID != result.contents?.playlistID ||
            selected.map({ result.contents?.rowIndex[$0] == nil }) == true { selected = nil }
        if result.changed { contents = result.contents }
        if contentsInput != input { contentsInput = input }
        return result.revision
    }

    @ViewBuilder private func queue(_ contents: Contents, loaded: PlaybackQueueTarget?) -> some SwiftUI.View {
        if contents.rows.isEmpty {
            PodListEmptyState("No Entries", systemImage: "music.note.list",
                              description: "Use Play Next on an Episode to add it here.")
                .frame(maxWidth: .infinity, maxHeight: .infinity)
        } else {
            table(contents, loaded: loaded)
                .background {
                    if let id = contents.summary.currentID, presentation.isExpanded {
                        MacRowScroll(ids: [], anchor: .constant(nil), countRows: { contents.rows.count },
                                     indexOfRow: { contents.rowIndex[$0] },
                                     center: .init(id: id, request: presentation.currentEpisodeRequest))
                            .id(contents.playlistID)
                    }
                }
        }
    }

    private func table(_ contents: Contents, loaded: PlaybackQueueTarget?) -> some SwiftUI.View {
        Table(of: Row.self, selection: $selected) {
            TableColumn("Playlist Entries") { row in
                entry(row, contents: contents, loaded: loaded)
            }
        } rows: {
            ForEach(contents.rows) { row in
                if row.canMoveUp || row.canMoveDown {
                    TableRow(row).draggable(EpisodeTransfer(episodes: [DraggedEpisode(episodeID: row.id, title: row.title)],
                                                            sourcePlaylistID: contents.playlistID, title: row.title, shareURL: nil))
                } else {
                    TableRow(row)
                }
            }
            .dropDestination(for: EpisodeTransfer.self) { index, values in
                drop(values, at: index, contents: contents, loaded: loaded)
            }
        }
        .tableStyle(.inset(alternatesRowBackgrounds: false))
        .tableColumnHeaders(.hidden)
        .contextMenu(forSelectionType: String.self) { ids in
            if let id = ids.first, let index = contents.rowIndex[id] {
                let action = command(contents.rows[index], contents: contents, loaded: loaded)
                Button("Play from Here") { action.play(editing) }
                if action.canMoveUp { Button("Move Up") { action.move(editing, down: false) } }
                if action.canMoveDown { Button("Move Down") { action.move(editing, down: true) } }
                Button("Remove from Playlist") { action.remove(editing) }
            }
        } primaryAction: { ids in
            if let id = ids.first, let index = contents.rowIndex[id] {
                activate(contents.rows[index], contents: contents, loaded: loaded)
            }
        }
        .scrollContentBackground(.hidden)
        .accessibilityLabel("Up Next, full playlist in order. Drag upcoming episodes to reorder.")
        .accessibilityIdentifier("nowPlaying.queue")
    }

    private func activate(_ row: Row, contents: Contents, loaded: PlaybackQueueTarget?) {
        if row.id == contents.summary.currentID, loaded == controller.queueTarget {
            controller.toggle()
        } else {
            command(row, contents: contents, loaded: loaded).play(editing)
        }
    }

    private func entry(_ row: Row, contents: Contents, loaded: PlaybackQueueTarget?) -> some SwiftUI.View {
        let current = row.id == contents.summary.currentID
        let chosen = selected == row.id
        let title = current ? (controller.wantsPlayback ? "Pause" : "Resume") : "Play from Here"
        return HStack(spacing: 8) {
            Group {
                if current {
                    Image(systemName: "waveform").foregroundStyle(MacRowAccentStyle())
                        .accessibilityLabel("Current episode")
                } else {
                    Text("\(row.number)").monospacedDigit()
                        .foregroundStyle(MacReadableSecondaryStyle(isSelected: chosen))
                }
            }
            .macContentFont(.caption)
            .frame(minWidth: 18)
            ArtworkView(url: row.artwork, title: row.podcast, size: 28, initials: row.initials)
            VStack(alignment: .leading, spacing: 2) {
                Text(row.title).fontWeight(current ? .semibold : .medium).lineLimit(1)
                Text(row.subtitle).macContentFont(.caption)
                    .foregroundStyle(MacReadableSecondaryStyle(isSelected: chosen)).lineLimit(1)
            }
            Spacer(minLength: 2)
            Button { activate(row, contents: contents, loaded: loaded) } label: {
                MacIconLabel(title: title, systemImage: current && controller.wantsPlayback ? "pause.fill" : "play.fill")
            }
            .buttonStyle(.borderless)
            .accessibilityLabel("\(title): \(row.title)").help(title)
            .disabled(editing?.busy != false)
        }
        .padding(.horizontal, 5).padding(.vertical, 4)
        .background { if current && !chosen { RoundedRectangle(cornerRadius: 6).fill(Color.accentColor.opacity(0.14)) } }
        .macRowActions(isSelected: chosen)
    }

    private func playlistChoices(_ choices: [Choice]) -> some SwiftUI.View {
        ScrollView {
            LazyVStack(spacing: 4) {
                ForEach(choices) { choice in
                    Button {
                        if choice.active { presentation.choosingPlaylist = false }
                        else { switchPlaylist(choice.id) }
                    } label: {
                        HStack {
                            Text(choice.name)
                            Spacer()
                            if choice.active { Image(systemName: "checkmark").accessibilityHidden(true) }
                        }
                        .padding(5).frame(maxWidth: .infinity, minHeight: 20).contentShape(Rectangle())
                    }
                    .buttonStyle(.plain).accessibilityAddTraits(choice.active ? .isSelected : [])
                    .disabled(editing?.busy != false)
                }
            }
        }
    }

    private func drop(_ values: [EpisodeTransfer], at index: Int, contents: Contents, loaded: PlaybackQueueTarget?) {
        guard index >= contents.firstUpcoming, let editing, !editing.busy,
              let id = NowPlayingQueueCommand.dragged(values, playlistID: contents.playlistID, copying: NSEvent.modifierFlags.contains(.option)) else { return }
        let before = contents.rows.indices.contains(index) ? contents.rows[index].id : nil
        EditOrigin.start(origin) {
            await editing.moveInQueue(playlistID: contents.playlistID, episodeID: id, loaded: loaded, before: before)
        }
    }

    private func command(_ row: Row, contents: Contents, loaded: PlaybackQueueTarget?, metadata: EpisodeCommandMetadata? = nil) -> NowPlayingQueueCommand {
        NowPlayingQueueCommand(playlistID: contents.playlistID, episodeID: row.id,
                               canMoveUp: row.canMoveUp, canMoveDown: row.canMoveDown, loaded: loaded, origin: origin, metadata: metadata)
    }

    private func switchPlaylist(_ id: String) {
        guard let editing else { return }
        EditOrigin.start(origin) {
            if await editing.switchPlaylist(id) { presentation.choosingPlaylist = false }
        }
    }

    @concurrent private static func prepareUpdate(_ library: LibraryModel, loaded: PlaybackQueueTarget?,
                                                  store: EpisodeStore?, previous: Contents?) async -> (contents: Contents?, changed: Bool, revision: Int64) {
        let (next, revision) = await prepare(library, loaded: loaded, store: store)
        return (next, next != previous, revision)
    }

    @concurrent private static func prepare(_ library: LibraryModel, loaded: PlaybackQueueTarget?, store: EpisodeStore?) async -> (Contents?, Int64) {
        let state = library.state
        guard let lookup = library.playlistEntries(state.activePlaylistId) else { return (nil, store?.publishedRevision ?? 0) }
        let playlist = lookup.playlist
        let first = PlaybackQueueTarget.firstUpcoming(in: playlist, loaded: loaded, indexOf: lookup.index(of:))
        let ids = playlist.entries.map(\.episodeId)
        let result = try? await store?.summaries(ids: ids, generation: 0)
        let summaries = result?.value ?? []
        let byID = Dictionary(uniqueKeysWithValues: summaries.map { ($0.id, $0) })
        let rows = ids.enumerated().map { index, id in
            let summary = byID[id]
            let podcast = summary?.podcast ?? "Podcast details pending sync"
            let duration = summary?.duration.map(Presentation.time) ?? "—"
            return Row(id: id, title: summary?.title ?? "Episode details pending sync",
                       number: index + 1, subtitle: "\(podcast) · \(duration)", artwork: ShareLinks.web(summary?.artworkURL),
                       podcast: podcast, initials: Presentation.initials(podcast),
                       canMoveUp: index > first, canMoveDown: index >= first && index + 1 < playlist.entries.count)
        }
        let rowIndex = Dictionary(rows.enumerated().map { ($0.element.id, $0.offset) }, uniquingKeysWith: { first, _ in first })
        let choices = state.playlists.map { Choice(id: $0.id, name: $0.name, active: $0.id == playlist.id) }
        return (Contents(playlistID: playlist.id, summary: PlaybackQueueSummary(lookup, loaded: loaded),
                        firstUpcoming: first, rows: rows, rowIndex: rowIndex, choices: choices), result?.revision ?? 0)
    }
}
#endif

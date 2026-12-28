#if os(iOS)
import SwiftUI

/// Search, then Views, Playlists and Library in the phone's tab order. Playlists
/// accept dropped Episodes; every row offers its commands by secondary click.
struct PadSidebar: View {
    let app: ApplicationModel
    let sections: [BrowseSection]
    @Binding var selection: Destination?
    let subscribe: () -> Void
    let settings: () -> Void
    let newPlaylist: () -> Void
    let newView: () -> Void
    let playlistPanel: (PhonePlaylistPanel) -> Void
    let editView: (String) -> Void
    let openInNewWindow: ((Destination) -> Void)?

    @State private var showingPodcasts = false
    @State private var filter = ""
    @State private var dropTarget: String?

    var body: some View {
        List(selection: $selection) {
            if let editor = app.libraryEditing, editor.showGettingStarted {
                PhoneIntroduction(editor: editor, subscribe: subscribe)
            }
            NavigationLink(value: Destination.search) {
                Label(PhoneTab.search.rawValue, systemImage: PhoneTab.search.symbol)
            }
            ForEach(sections) { section in
                Section(Self.title(section.kind)) {
                    if section.kind == .subscriptions {
                        Button { filter = ""; showingPodcasts = true } label: {
                            Label("Podcasts", systemImage: "books.vertical")
                        }.badge(section.items.count)
                    } else {
                        ForEach(section.items) { item in
                            row(item, kind: section.kind)
                        }
                    }
                    if section.items.isEmpty {
                        Text(Self.empty(section.kind)).font(.callout).foregroundStyle(.secondary)
                    }
                }
            }
        }
        .sheet(isPresented: $showingPodcasts) {
            NavigationStack {
                let items = sections.first { $0.kind == .subscriptions }?.items ?? []
                let matches = items.matchingPodcasts(filter)
                List(matches) { item in
                    Button {
                        showingPodcasts = false
                        selection = item.destination
                    } label: {
                        HStack {
                            Text(item.title)
                            Spacer()
                            if selection == item.destination { Image(systemName: "checkmark") }
                        }.contentShape(Rectangle())
                    }.buttonStyle(.plain).contextMenu { menu(item) }
                }
                .overlay { if matches.isEmpty { ContentUnavailableView.search(text: filter) } }
                .navigationTitle("Podcasts")
                .searchable(text: $filter, prompt: "Find a podcast")
                .toolbar { Button("Done") { showingPodcasts = false } }
            }
        }
        .navigationTitle("PodList")
        .toolbar {
            ToolbarItemGroup(placement: .topBarTrailing) {
                Button("Settings", systemImage: "gearshape", action: settings)
                Menu("Add", systemImage: "plus") {
                    Button("New Playlist", systemImage: "music.note.list", action: newPlaylist).disabled(app.editing == nil)
                    Button("New View", systemImage: "line.3.horizontal.decrease.circle", action: newView)
                        .disabled(app.libraryEditing == nil)
                    Button("Add Podcast", systemImage: "dot.radiowaves.left.and.right", action: subscribe)
                    Divider()
                    Button("Playlist Trash", systemImage: "trash") { playlistPanel(.trash) }.disabled(app.editing == nil)
                }
            }
        }
        // Standalone pull to refresh checks the feeds that are due. With a server it syncs.
        .refreshable {
            if app.isStandalone { await app.refreshFeeds(.all) } else { await app.sync() }
        }
        .safeAreaInset(edge: .bottom) {
            VStack(alignment: .leading, spacing: 4) {
                if let editor = app.libraryEditing, editor.busy && editor.importTotal > 0 {
                    Button("Importing \(editor.importCompleted) of \(editor.importTotal) podcasts", action: settings)
                }
                if let status = app.feedRefreshIssue?.message ?? app.feedRefreshStatus ?? app.syncError {
                    Text(status).font(.footnote).foregroundStyle(.secondary)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal)
        }
    }

    static func title(_ kind: BrowseSection.Kind) -> String {
        switch kind {
        case .views: PhoneTab.views.rawValue
        case .playlists: PhoneTab.playlists.rawValue
        case .subscriptions: PhoneTab.library.rawValue
        }
    }

    private static func empty(_ kind: BrowseSection.Kind) -> String {
        switch kind {
        case .views: "No Views"
        case .playlists: "No Playlists"
        case .subscriptions: "No Podcasts"
        }
    }

    @ViewBuilder private func row(_ item: BrowseItem, kind: BrowseSection.Kind) -> some View {
        let link = NavigationLink(value: item.destination) {
            Label(item.title, systemImage: PhoneSidebar.symbol(kind, active: item.active))
        }
        .accessibilityValue(item.active ? "Active" : "")
        .contextMenu { menu(item) }
        if case let .playlist(id) = item.destination {
            link
                .badge(app.library?.playlist(id)?.entries.count ?? 0)
                .dropDestination(for: PadEpisodeDrag.self) { drops, _ in
                    drop(drops, on: id, name: item.title)
                } isTargeted: { targeted in
                    if targeted { dropTarget = id } else if dropTarget == id { dropTarget = nil }
                }
                .listRowBackground(dropTarget == id ? Color.accentColor.opacity(0.25) : nil)
        } else {
            link
        }
    }

    @ViewBuilder private func menu(_ item: BrowseItem) -> some View {
        if let openInNewWindow {
            Button("Open in New Window", systemImage: "macwindow.badge.plus") { openInNewWindow(item.destination) }
        }
        switch item.destination {
        case let .view(id):
            Button("Edit View", systemImage: "slider.horizontal.3") { editView(id) }
        case let .playlist(id):
            if let playlist = app.library?.playlist(id) {
                if !item.active {
                    Button(playlist.entries.isEmpty ? "Make Active" : "Play This", systemImage: "play") {
                        Task {
                            await app.editing?.playFromHere(playlistID: id,
                                episodeID: playlist.cursor ?? playlist.entries.first?.episodeId)
                        }
                    }
                }
                Button("History and Timeline", systemImage: "clock.arrow.circlepath") { playlistPanel(.activity(id)) }
                Button("Playlist Settings", systemImage: "gearshape") { playlistPanel(.settings(playlist)) }
            }
        default:
            EmptyView()
        }
    }

    /// Copies, in drag order, to the end of the Playlist. Episodes already there keep their place.
    private func drop(_ drops: [PadEpisodeDrag], on playlistID: String, name: String) -> Bool {
        dropTarget = nil
        let ids = PadEpisodeDrag(ids: drops.flatMap(\.ids), sourcePlaylistID: nil, title: "").ids
        guard let editing = app.editing, !editing.busy, !ids.isEmpty else { return false }
        let insertions = ids.map { DroppedEpisodeInsertion(episodeID: $0, beforeID: nil, fallbackBeforeID: nil) }
        Task { await editing.addDropped(insertions, to: playlistID, name: "Add to \(name)") }
        return true
    }
}
#endif

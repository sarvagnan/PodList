#if os(macOS)
import AppKit
import SwiftUI
import Observation
import PodListData

/// Retained by the Library editor across closing and reopening the discovery window.
@MainActor @Observable
final class PodcastDiscoveryModel {
    var query = ""
    var results: [DirectoryPodcast] = [] {
        didSet {
            keyboardRows = results.map { TypeSelectionRow(id: $0.feedUrl, title: $0.title) }
            physicalIDs = keyboardRows.map { Optional($0.id) }
            resultsByFeed = Dictionary(results.map { ($0.feedUrl, $0) }, uniquingKeysWith: { first, _ in first })
        }
    }
    private(set) var keyboardRows: [TypeSelectionRow] = []
    private(set) var physicalIDs: [String?] = []
    private var resultsByFeed: [String: DirectoryPodcast] = [:]
    var selectedFeed: String?
    var loading = false
    var searched = false
    var error: String?
    var subscribing = Set<String>()
    var searchTask: Task<Void, Never>?
    var initialized = false
    var selectedResult: DirectoryPodcast? { selectedFeed.flatMap { resultsByFeed[$0] } }
    func result(for feeds: Set<String>) -> DirectoryPodcast? {
        if feeds.count == 1, let feed = feeds.first { return resultsByFeed[feed] }
        return results.first { feeds.contains($0.feedUrl) }
    }

    func restoreDraft(from editor: LibraryEditingModel) {
        guard !initialized else { return }
        query = editor.draft("addPodcasts"); initialized = true
    }
}

public struct AddPodcastsWindow: SwiftUI.View {
    @Bindable private var app: ApplicationModel
    @Environment(\.openWindow) private var openWindow
    @Environment(\.dismissWindow) private var dismissWindow
    public init(app: ApplicationModel) { self.app = app }
    public var body: some SwiftUI.View {
        Group {
            if let editor = app.libraryEditing, let library = app.library {
                AddPodcastsScreen(editor: editor, library: library, state: editor.podcastDiscovery, open: { feed in
                    if !app.libraryNavigation.perform(.podcast(feed)) { openWindow(id: "library") }
                }, close: { dismissWindow(id: "add-podcasts") })
                .id(editor.scope)
            } else { PodListEmptyState("Open a Library", systemImage: "books.vertical", description: "Open a Library to find and subscribe to Podcasts.") }
        }
        .frame(minWidth: 560, minHeight: 440)
    }
}

struct AddPodcastsScreen: SwiftUI.View {
    @Bindable var editor: LibraryEditingModel
    let library: LibraryModel
    @Bindable var state: PodcastDiscoveryModel
    let open: (String) -> Void
    let close: () -> Void
    @FocusState private var focused: Bool
    @State private var resultsAnchor: RowAnchor?
    private let queryTitle = "Podcast name or feed address"
    private var canSearch: Bool { !state.loading && !state.query.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }
    var body: some SwiftUI.View {
        VStack(spacing: 0) {
            ScrollView {
                VStack(alignment: .leading, spacing: 16) {
                    Text(queryTitle).accessibilityHidden(true)
                    HStack {
                        TextField("", text: $state.query).textFieldStyle(.roundedBorder).focused($focused)
                            .accessibilityLabel(queryTitle)
                            .accessibilityIdentifier("addPodcasts.query")
                            .onSubmit { if canSearch { search() } }
                            .onChange(of: state.query) { _, text in editor.setDraft(text, field: "addPodcasts"); state.searchTask?.cancel(); state.loading = false; state.searched = false; state.results = []; state.error = nil }
                        Button("Search") { search() }.disabled(!canSearch)
                    }
                    Text("Import OPML from File › Import OPML… or Settings › Playlists and Podcasts. Follow import progress in the Library window.").macContentFont(.caption).foregroundStyle(MacReadableSecondaryStyle())
                        .frame(maxWidth: 420, alignment: .leading)
                    if !state.searched, !state.loading {
                        PodListEmptyState("Find Your Next Podcast", systemImage: "magnifyingglass",
                                          description: "Search for a podcast by name, or paste its RSS feed address, such as https://example.com/podcast.xml.")
                            .frame(maxWidth: .infinity)
                    }
                    if state.loading { ProgressView("Finding Podcasts…") }
                    if let error = state.error { FailureFeedback(message: error, announcements: editor.edits.announcements, indexedElsewhere: true) { search() } }
                    if state.searched && !state.loading && state.results.isEmpty && state.error == nil { Text("No podcasts found. Try a name or a feed address.") }
                    if !state.results.isEmpty {
                        List(state.results, selection: $state.selectedFeed) { result in
                            HStack {
                                Button { openResult(result) } label: {
                                    HStack {
                                        ArtworkView(url: result.thumbnailArtworkUrl.flatMap(URL.init(string:)), title: result.title, size: 48, direct: true)
                                        VStack(alignment: .leading) { Text(result.title); Text(result.author ?? "").foregroundStyle(MacReadableSecondaryStyle()) }
                                    }
                                }.buttonStyle(.plain).accessibilityLabel("Open Podcast page for \(result.title)")
                                Spacer()
                                if library.isSubscribed(to: result.feedUrl) { Label("Subscribed", systemImage: "checkmark.circle.fill").foregroundStyle(.primary) }
                                else {
                                    Button(state.subscribing.contains(result.feedUrl) ? "Subscribing…" : "Subscribe") {
                                        subscribe(result)
                                    }.disabled(state.subscribing.contains(result.feedUrl)).accessibilityLabel("Subscribe to \(result.title)")
                                }
                            }.padding(.vertical, 5).tag(result.feedUrl)
                        }
                        .contextMenu(forSelectionType: String.self) { feeds in
                            if let result = state.result(for: feeds) {
                                Button(PodcastCommandContext.openPodcastPageTitle) { openResult(result) }
                                if canSubscribe(result) {
                                    Button("Subscribe") { subscribe(result) }
                                }
                            }
                        } primaryAction: { activateResult($0) }
                        .typeSelectingRows(state.keyboardRows, physicalIDs: state.physicalIDs,
                            selection: $state.selectedFeed, anchor: $resultsAnchor, activate: activateResult)
                        .accessibilityIdentifier("addPodcasts.results")
                        .frame(height: min(320, CGFloat(state.results.count) * 70))
                    }
                }.padding(24).frame(maxWidth: .infinity, alignment: .leading)
            }
            LibraryFeedback(editor: editor, reservesSpace: false)
        }
        .macContentFont(.body)
        // Let the window's initial focus evaluation choose the input after it becomes key.
        .defaultFocus($focused, true, priority: .userInitiated)
        .closesOnEscape(close)
        .focusedSceneValue(\.podListPanelActions, MenuActionContext(actions: [.done: { close() }]))
        .focusedSceneValue(\.podListDiscoveryActions, MenuActionContext(actions: [
            .searchPodcasts: canSearch ? { search() } : nil
        ].compactMapValues { $0 }))
        .focusedSceneValue(\.podListPodcast, discoveryCommands)
        .onAppear {
            editor.beginAddingPodcasts(); state.restoreDraft(from: editor)
            // defaultFocus alone loses to the window's own key-view loop when it is
            // opened by openWindow; claim the field once the window is on screen.
            Task { @MainActor in focused = true }
        }
        .onDisappear { editor.endAddingPodcasts() }
        .background(KeyUtilityPanel())
    }
    private var discoveryCommands: PodcastCommandContext {
        let openTitle = PodcastCommandContext.openPodcastPageTitle
        guard let result = state.selectedResult else {
            return PodcastCommandContext(openTitle: openTitle)
        }
        let subscribed = library.isSubscribed(to: result.feedUrl)
        return PodcastCommandContext(open: { openResult(result) }, openTitle: openTitle, subscribed: subscribed,
            subscriptionAction: canSubscribe(result) ? { subscribe(result) } : nil)
    }
    private func canSubscribe(_ result: DirectoryPodcast) -> Bool {
        !library.isSubscribed(to: result.feedUrl)
            && !state.subscribing.contains(result.feedUrl) && !editor.busy && !editor.edits.busy
    }
    private func activateResult(_ feeds: Set<String>) {
        if let result = state.result(for: feeds) { openResult(result) }
    }
    private func openResult(_ result: DirectoryPodcast) { open(result.feedUrl) }
    private func subscribe(_ result: DirectoryPodcast) {
        state.subscribing.insert(result.feedUrl)
        Task { do { try await editor.subscribe(result.feedUrl) } catch { editor.error = LibraryMessages.failure(error) }; state.subscribing.remove(result.feedUrl) }
    }
    private func search() {
        state.searchTask?.cancel()
        state.loading = true; state.error = nil; state.searched = true
        let submitted = state.query
        state.searchTask = Task {
            do {
                let found = try await editor.source.search(submitted)
                guard !Task.isCancelled, state.query == submitted else { return }
                var seen = Set<String>()
                state.results = found.filter { seen.insert($0.feedUrl).inserted }
            } catch {
                guard !Task.isCancelled, state.query == submitted else { return }
                state.error = LibraryMessages.failure(error)
            }
            state.loading = false
        }
    }
}

/// A utility panel becomes key only when a click needs it, so opening Add Podcasts
/// would leave typing in the Library window. Make the panel key when it opens so the
/// search field can take focus.
private struct KeyUtilityPanel: NSViewRepresentable {
    func makeNSView(context: Context) -> NSView { KeyView() }
    func updateNSView(_ view: NSView, context: Context) {}
    private final class KeyView: NSView {
        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            guard let panel = window as? NSPanel else { return }
            panel.becomesKeyOnlyIfNeeded = false
            // Utility panels offer only Close, like the Fonts and Colors panels.
            for button in [NSWindow.ButtonType.miniaturizeButton, .zoomButton] { panel.standardWindowButton(button)?.isHidden = true }
            DispatchQueue.main.async { panel.makeKey() }
        }
    }
}
#endif

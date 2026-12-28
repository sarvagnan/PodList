#if os(macOS)
import SwiftUI
import PodListData
import PodListDomain

/// Resolved artwork, or the podcast's initials when there is none. Callers pass the podcast title, since
/// Episode artwork falls back to the podcast's.
/// Library images come from ``ArtworkImages``: one small version of each, kept on disk, never the
/// feed's original. `direct` is for images outside the Library (search results, an unsubscribed
/// podcast), which the server won't resize: those load as a one-off view of the original.
struct ArtworkView: SwiftUI.View {
    let url: URL?
    let title: String
    let size: CGFloat
    var initials: String? = nil
    var direct = false
    var resolution: ArtworkImages.Size = .standard
    @State private var loaded: Loaded?

    private struct Loaded { let url: URL; let resolution: ArtworkImages.Size; let direct: Bool; let image: NSImage }

    var body: some SwiftUI.View {
        let resolvedImage: NSImage? = if let url, Self.canLoad(url) {
            if let loaded, loaded.url == url, loaded.resolution == resolution, loaded.direct == direct {
                loaded.image
            } else {
                ArtworkImages.shared.cachedImage(url, size: resolution, direct: direct)
            }
        } else {
            nil
        }
        Group {
            if let resolvedImage {
                Image(nsImage: resolvedImage).resizable().scaledToFill()
                    .frame(width: size, height: size)
                    .clipShape(RoundedRectangle(cornerRadius: min(12, size / 8)))
            } else {
                placeholder
            }
        }
        .accessibilityLabel("Artwork for \(title)")
        .task(id: "\(direct ? "d" : "l")#\(url?.absoluteString ?? "")#\(resolution.rawValue)") {
            guard let url, Self.canLoad(url) else { loaded = nil; return }
            if let cached = ArtworkImages.shared.cachedImage(url, size: resolution, direct: direct) {
                if loaded?.url != url || loaded?.resolution != resolution || loaded?.direct != direct {
                    loaded = Loaded(url: url, resolution: resolution, direct: direct, image: cached)
                }
                return
            }
            let image = direct
                ? await ArtworkImages.shared.directImage(url, size: resolution)
                : await ArtworkImages.shared.image(url, size: resolution)
            if let image, !Task.isCancelled {
                loaded = Loaded(url: url, resolution: resolution, direct: direct, image: image)
            }
        }
    }

    static func canLoad(_ url: URL) -> Bool {
        ["https", "http"].contains(url.scheme?.lowercased() ?? "")
    }

    private var placeholder: some SwiftUI.View {
        ZStack {
            // Composite initials over an opaque base, including in selected rows.
            Color(nsColor: .windowBackgroundColor)
            Color.podListBrand.opacity(0.12)
            Text(initials ?? Presentation.initials(title)).font(.system(size: size * 0.34, weight: .medium)).foregroundStyle(Color.podListBrand)
        }
        .frame(width: size, height: size)
        .clipShape(RoundedRectangle(cornerRadius: min(12, size / 8)))
    }
}

@MainActor final class EpisodeNavigationActions {
    var openPodcast: ((String) -> Void)?
    var openInspector: (() -> Void)?
}

extension EnvironmentValues {
    @Entry var episodeNavigationActions: EpisodeNavigationActions? = nil
}

struct PodcastNameLinkButton: SwiftUI.View {
    let title: String
    let font: Font
    let action: () -> Void
    @State private var hovered = false

    var body: some SwiftUI.View {
        Button(action: action) {
            Text(title)
                .macContentFont(font)
                .underline(hovered)
                .foregroundStyle(hovered ? AnyShapeStyle(MacRowAccentStyle()) : AnyShapeStyle(MacReadableSecondaryStyle()))
                .lineLimit(1)
                .frame(minWidth: 20, minHeight: 20, alignment: .leading)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .modifier(MacButtonShape(cornerRadius: 4, outset: 1))
        .onHover { isHovering in
            hovered = isHovering
            if isHovering { NSCursor.pointingHand.push() } else { NSCursor.pop() }
        }
        .onDisappear {
            if hovered {
                hovered = false
                NSCursor.pop()
            }
        }
        .help("Open \(title) in Subscriptions")
        .accessibilityLabel("Open \(title) in Subscriptions")
    }
}

enum InspectorLayout {
    static let horizontalInset: CGFloat = 8
    static let notesFont = Font.body

    /// Leave room for a one-line title, facts and both rows of actions at default text size.
    /// Longer titles and larger text can still scroll.
    static func artworkLimit(viewportHeight: CGFloat) -> CGFloat {
        min(180, max(88, viewportHeight - 296))
    }
}

struct InspectorScrollView<Content: SwiftUI.View>: SwiftUI.View {
    let episodeID: String
    @ViewBuilder let content: (CGFloat) -> Content

    private enum Anchor: Hashable { case top }

    var body: some SwiftUI.View {
        GeometryReader { viewport in
            ScrollViewReader { proxy in
                ScrollView {
                    content(InspectorLayout.artworkLimit(viewportHeight: viewport.size.height)).id(Anchor.top)
                }
                .onChange(of: episodeID) { _, _ in
                    // A one-time request leaves later scrolling and layout to SwiftUI.
                    proxy.scrollTo(Anchor.top, anchor: .top)
                }
            }
        }
    }
}

struct EpisodeInspector: SwiftUI.View {
    @Environment(\.libraryEditOrigin) private var origin
    @Environment(\.libraryPlaybackBarInset) private var playerInset
    let row: EpisodeRow?
    let library: LibraryModel
    @Bindable var app: ApplicationModel
    let playlistPresentation: PlaylistPresentation
    var startedPlayback: () -> Void = {}
    var scrolls = true
    var selectedIDs: [String] = []
    var podcastPreview: PodcastEpisodePreview? = nil
    var storedSelection: StoreEpisodeRows.Selection? = nil
    #if PODLIST_UI_TOUR
    var timingKey: String?
    #endif

    var body: some SwiftUI.View {
        if selectedIDs.count > 1 {
            selectionSummary
        } else if let row {
            Group {
                if scrolls {
                    InspectorScrollView(episodeID: row.id) { artworkLimit in
                        InspectorEpisodeDetail(row: row, library: library, app: app,
                            playlistPresentation: playlistPresentation, startedPlayback: startedPlayback,
                            deferDetails: true, artworkLimit: artworkLimit, timingKey: inspectorTimingKey)
                            .padding(.vertical, 20).padding(.horizontal, InspectorLayout.horizontalInset)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    // Clip the viewport above the player so actions remain reachable as it resizes.
                    .padding(.bottom, playerInset ?? 0)
                } else {
                    InspectorEpisodeDetail(row: row, library: library, app: app,
                        playlistPresentation: playlistPresentation, startedPlayback: startedPlayback,
                        deferDetails: false, inNowPlaying: true)
                        .padding(20).frame(maxWidth: .infinity, alignment: .leading)
                }
            }
            .macContentFont(.body)
            // One labelled container. Without it, the unscrolled Inspector (inside Now Playing)
            // passed this label to every child, so all its buttons read "Episode Inspector".
            .accessibilityElement(children: .contain)
            .accessibilityLabel("Episode Inspector")
        } else if let podcastPreview {
            let artworkSize: CGFloat = podcastPreview.artworkURL.map(ArtworkView.canLoad) == true ? 180 : 88
            ScrollView {
                VStack(alignment: .leading, spacing: 16) {
                    ArtworkView(url: podcastPreview.artworkURL, title: podcastPreview.podcast, size: artworkSize, direct: true,
                                resolution: artworkSize > 128 ? .large : .standard)
                        .frame(maxWidth: .infinity)
                    Text(podcastPreview.title).macContentFont(.title2).bold().fixedSize(horizontal: false, vertical: true)
                    Text(podcastPreview.podcast).macContentFont(.headline).foregroundStyle(MacReadableSecondaryStyle())
                    VStack(alignment: .leading, spacing: 8) {
                        LabeledContent("Published", value: podcastPreview.dateText)
                        LabeledContent("Length", value: podcastPreview.durationText)
                    }.macContentFont(.subheadline).labeledContentStyle(InspectorLabeledContentStyle())
                    Divider()
                    Text("Show Notes").macContentFont(.headline)
                    Text(Presentation.plainShowNotes(podcastPreview.notes)).textSelection(.enabled)
                }
                .padding(.vertical, 20).padding(.horizontal, InspectorLayout.horizontalInset).frame(maxWidth: .infinity, alignment: .leading)
            }
            .padding(.bottom, playerInset ?? 0)
            .macContentFont(.body)
            .accessibilityElement(children: .contain)
            .accessibilityLabel("Episode Inspector")
        } else {
            PodListEmptyState("Select an Episode", systemImage: "info.circle",
                              description: "Its details and Playlists appear here.")
        }
    }

    private var inspectorTimingKey: String? {
        #if PODLIST_UI_TOUR
        timingKey
        #else
        nil
        #endif
    }

    @State private var selectionFacts: (ids: [String], facts: PodListData.EpisodeSelectionSummary, badges: [EpisodeBadge])?

    private var selectionSummary: some SwiftUI.View {
        let prepared = selectionFacts.flatMap { $0.ids == selectedIDs ? $0 : nil }
        let summary = if let storedSelection {
            EpisodeSelectionSummary(ids: selectedIDs, facts: storedSelection.facts)
        } else {
            EpisodeSelectionSummary(ids: selectedIDs, facts: prepared?.facts)
        }
        return ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                Label(summary.title, systemImage: "square.stack")
                    .macContentFont(.title2).bold()
                LabeledContent("Total length", value: summary.lengthText)
                    .labeledContentStyle(InspectorLabeledContentStyle())
                if let editing = app.editing, summary.allAvailable {
                    Button("Add to a Playlist…", systemImage: EpisodeSwipeLabel.add.symbol) {
                        playlistPresentation.present(.add(summary.ids, false), from: origin)
                    }
                    let allStarred = storedSelection?.allStarred ?? (prepared?.badges.allSatisfy(\.starred) == true)
                    Button(allStarred ? "Unstar" : "Star", systemImage: allStarred ? "star.fill" : "star") {
                        EditOrigin.start(origin) { await editing.setStar(summary.ids, starred: !allStarred) }
                    }
                    let allPlayed = storedSelection?.allPlayed ?? (prepared?.badges.allSatisfy(\.played) == true)
                    Button(allPlayed ? "Mark Unplayed" : "Mark Played", systemImage: "checkmark.circle") {
                        EditOrigin.start(origin) { await editing.markPlayed(summary.ids, played: !allPlayed) }
                    }
                }
            }
            .disabled(app.editing?.busy == true)
            .padding(20).frame(maxWidth: .infinity, alignment: .leading)
        }
        .padding(.bottom, playerInset ?? 0)
        .macContentFont(.body)
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Episode selection inspector")
        .task(id: selectedIDs) {
            guard storedSelection == nil, let store = app.database?.episodeStore else { return }
            let ids = selectedIDs
            if let facts = try? await store.selectionFacts(ids: ids, generation: 0).value {
                let badges = await Self.badges(for: ids, in: library)
                if !Task.isCancelled { selectionFacts = (ids, facts, badges) }
            }
        }
        .accessibilityIdentifier("library.episodeSelectionInspector")
    }

    @concurrent private static func badges(for ids: [String], in library: LibraryModel) async -> [EpisodeBadge] {
        ids.map(library.episodeBadge)
    }
}

private struct InspectorEpisodeDetail: SwiftUI.View {
    @Environment(\.libraryEditOrigin) private var origin
    @Environment(\.episodeNavigationActions) private var episodeNavigationActions
    let row: EpisodeRow
    let library: LibraryModel
    let app: ApplicationModel
    let playlistPresentation: PlaylistPresentation
    let startedPlayback: () -> Void
    let deferDetails: Bool
    /// Inside Now Playing, the artwork is the large version.
    var inNowPlaying = false
    var artworkLimit: CGFloat = 180
    var timingKey: String? = nil
    @State private var readyEpisodeID: String?
    @State private var preparedChapters: (id: String, rows: [ChapterRow])?
    private struct ChapterInput: Equatable {
        let id: String
        let chapters: [Chapter]
    }
    private var ready: Bool { !deferDetails || readyEpisodeID == row.id }

    var body: some SwiftUI.View {
        #if PODLIST_UI_TOUR
        defer {
            if let timingKey { TourResponseTiming.inspectorBodyEvaluated(timingKey) }
        }
        #endif
        return VStack(alignment: .leading, spacing: 16) { content }
        .task(id: row.id) {
            let episodeID = row.id
            if !ready {
                // Give the shell a frame to lay out before adding the heavier sections.
                // The task ends or cancels once for each selection.
                do { try await Task.sleep(for: .milliseconds(17)) }
                catch { return }
                guard !Task.isCancelled else { return }
                readyEpisodeID = episodeID
            }
        }
        .task(id: ChapterInput(id: row.id, chapters: row.episode?.chapters ?? [])) {
            let id = row.id
            let chapters = await Self.prepareChapters(row.episode?.chapters ?? [])
            if !Task.isCancelled { preparedChapters = (id, chapters) }
        }
    }

    @concurrent private static func prepareChapters(_ chapters: [Chapter]) async -> [ChapterRow] {
        ChapterRow.rows(chapters)
    }

    @ViewBuilder private var content: some SwiftUI.View {
        InspectorArtwork(row: row, app: app, loadsArtwork: ready, inNowPlaying: inNowPlaying, artworkLimit: artworkLimit)
            // Hold the shell's artwork footprint while this Episode's metadata arrives.
            .id(row.id)
            .frame(maxWidth: .infinity)
        Text(row.title).macContentFont(.title2).bold().fixedSize(horizontal: false, vertical: true)
            .accessibilityIdentifier("inspector.episodeTitle")
            #if PODLIST_UI_TOUR
            .tourInspectorResponse(key: timingKey)
            #endif
        if let subID = row.subscriptionID, let openPodcast = episodeNavigationActions?.openPodcast, library.activeSubscription(subID) != nil {
            PodcastNameLinkButton(title: row.podcast, font: .headline) {
                openPodcast(subID)
            }
        } else {
            Text(row.podcast).macContentFont(.headline).foregroundStyle(MacReadableSecondaryStyle())
        }
        if ready { details }
    }

    @ViewBuilder private var details: some SwiftUI.View {
        if row.available {
            VStack(alignment: .leading, spacing: 8) {
                LabeledContent("Published", value: Presentation.shortDate(row.published))
                LabeledContent("Length", value: row.durationText)
                LabeledContent("State", value: row.stateText)
                if let editing = app.editing {
                    InspectorActions(row: row, app: app, editing: editing,
                                     presentation: playlistPresentation, startedPlayback: startedPlayback)
                }
                DownloadStatusText(id: row.id, app: app)
                if row.position != nil { LabeledContent("Position", value: row.positionText) }
            }.macContentFont(.subheadline).labeledContentStyle(InspectorLabeledContentStyle()).disabled(app.editing?.busy == true)
            Divider()
            Text("In Your Playlists").macContentFont(.headline)
            let memberships = library.memberships(row.id)
            if memberships.isEmpty { Text("No Playlists").foregroundStyle(MacReadableSecondaryStyle()) }
            ForEach(memberships, id: \.id) { membership in
                let position = Presentation.time(membership.position)
                HStack {
                    LabeledContent(membership.name, value: position)
                        .labeledContentStyle(InspectorLabeledContentStyle())
                    Button {
                        EditOrigin.start(origin) {
                            await EpisodePlaybackAction.resume(episodeID: row.id, playlistID: membership.id, app: app, started: startedPlayback)
                        }
                    } label: { MacIconLabel(title: "Play", systemImage: "play.circle") }
                    .buttonStyle(.borderless).help("Resume in this playlist")
                    .accessibilityLabel("Resume in \(membership.name) at \(position)")
                }
            }
            Divider()
            // The summary says whether chapters exist, so their heading holds its place until the detail lands.
            if row.hasChapters {
                Text("Chapters").macContentFont(.headline)
                if let chapterRows {
                    chapterList(chapterRows)
                } else {
                    InspectorPendingSection(label: "Loading Chapters").frame(height: 40)
                }
                Divider()
            }
            InspectorShowNotes(description: row.episode?.description,
                               duration: row.episode?.duration, font: deferDetails ? InspectorLayout.notesFont : .body) { seconds in
                if let player = app.playback, player.displayedEpisodeID == row.id {
                    player.seek(seconds)
                } else {
                    EditOrigin.start(origin) {
                        await EpisodePlaybackAction.chapter(seconds, episodeID: row.id, app: app, started: startedPlayback)
                    }
                }
            }
        } else {
            Text("Episode details will appear when Library sync catches up.").foregroundStyle(MacReadableSecondaryStyle())
        }
    }

    /// Prepared rows for this Episode's loaded chapters, or nil while its detail or their preparation is pending.
    private var chapterRows: [ChapterRow]? {
        guard let chapters = row.episode?.chapters, let prepared = preparedChapters,
              prepared.id == row.id, prepared.rows.count == chapters.count else { return nil }
        return prepared.rows
    }

    private func chapterList(_ chapterRows: [ChapterRow]) -> some SwiftUI.View {
        ForEach(chapterRows) { chapterRow in
            let index = chapterRow.index
            let chapter = chapterRow.chapter
            HStack {
                ArtworkView(url: chapter.artwork.flatMap { URL(string: $0.url) } ?? row.artworkURL,
                            title: row.podcast, size: 40)
                VStack(alignment: .leading) {
                    Text(chapter.title.isEmpty ? "Chapter \(index + 1)" : chapter.title)
                    Text(Presentation.time(chapter.start)).macContentFont(.caption).foregroundStyle(MacReadableSecondaryStyle())
                }
                Spacer()
                Button {
                    EditOrigin.start(origin) {
                        await EpisodePlaybackAction.chapter(chapter.start, episodeID: row.id, app: app, started: startedPlayback)
                    }
                } label: { MacIconLabel(title: "Play", systemImage: "play.circle") }
                .buttonStyle(.borderless).help("Play this chapter").accessibilityLabel("Play Chapter \(index + 1): \(chapter.title)")
            }
        }
    }
}

/// Holds a section's place while the selected Episode's detail is read.
private struct InspectorPendingSection: SwiftUI.View {
    let label: String
    var body: some SwiftUI.View {
        ProgressView().controlSize(.small).accessibilityLabel(label)
            .frame(maxWidth: .infinity, alignment: .leading)
    }
}

struct InspectorArtwork: SwiftUI.View {
    let row: EpisodeRow
    let app: ApplicationModel
    let loadsArtwork: Bool
    /// The large version only inside Now Playing; the Library's Inspector uses 256 px.
    let resolution: ArtworkImages.Size
    let artworkLimit: CGFloat
    @State private var size: CGFloat

    init(row: EpisodeRow, app: ApplicationModel, loadsArtwork: Bool, inNowPlaying: Bool = false,
         artworkLimit: CGFloat = 180) {
        self.row = row
        self.app = app
        self.loadsArtwork = loadsArtwork
        self.artworkLimit = artworkLimit
        resolution = inNowPlaying ? .large : .standard
        let canLoad = row.artworkURL.map(ArtworkView.canLoad) == true ||
            row.episode?.chapters.contains(where: { $0.artwork != nil }) == true
        _size = State(initialValue: canLoad ? 180 : 88)
    }

    var body: some SwiftUI.View {
        ArtworkView(url: loadsArtwork ? resolvedArtwork : nil, title: row.podcast,
                    size: min(size, artworkLimit), resolution: resolution)
    }

    static func artworkPosition(for row: EpisodeRow, playback: PlaybackDisplay?) -> Double {
        if let playback, playback.episodeID == row.id,
           row.badge.playlistID == nil || row.badge.playlistID == playback.playlistID {
            return playback.position
        }
        return row.position ?? 0
    }

    @MainActor
    static func resolvedArtworkURL(for row: EpisodeRow, playback: PlaybackController?) -> URL? {
        guard let chapters = row.episode?.chapters, !chapters.isEmpty else { return row.artworkURL }
        let index: Int?
        if let playback,
           let target = playback.queueTarget,
           target.episodeID == row.id,
           row.badge.playlistID == nil || row.badge.playlistID == target.playlistID {
            let matchesChapters = playback.chapterRows.count == chapters.count &&
                zip(playback.chapterRows, chapters).allSatisfy { $0.chapter.start == $1.start }
            if matchesChapters {
                index = playback.chapterIndex
            } else {
                index = PlaybackPolicy.chapterIndex(chapters, position: Self.artworkPosition(for: row, playback: playback.display))
            }
        } else {
            index = PlaybackPolicy.chapterIndex(chapters, position: row.position ?? 0)
        }
        return index.flatMap { chapters.indices.contains($0) ? chapters[$0].artwork : nil }
            .flatMap { URL(string: $0.url) } ?? row.artworkURL
    }

    private var resolvedArtwork: URL? {
        Self.resolvedArtworkURL(for: row, playback: app.playback)
    }
}

/// Keep scanning and stripping publisher descriptions off the main actor.
private struct InspectorShowNotes: SwiftUI.View {
    /// Nil while the selected Episode's detail is still being read.
    let description: String?
    let duration: Double?
    var font = InspectorLayout.notesFont
    let seek: (Double) -> Void
    private struct Input: Equatable { let text: String?; let duration: Double? }
    @State private var prepared: (Input, PlaybackShowNotes.Document)?

    var body: some SwiftUI.View {
        let input = Input(text: description, duration: duration)
        VStack(alignment: .leading, spacing: 8) {
            Text("Show Notes").macContentFont(.headline)
            if let (key, document) = prepared, key == input {
                if document.sections.isEmpty { Text("No show notes") }
                ForEach(document.sections) { section in
                    Text(section.text).macContentFont(font).lineSpacing(3).textSelection(.enabled)
                }.environment(\.openURL, OpenURLAction { url in
                    if let web = ShareLinks.web(url.absoluteString) { return .systemAction(web) }
                    return document.activate(url, seek: seek, scroll: { _ in }, resource: { _ in }) ? .handled : .discarded
                })
            } else {
                InspectorPendingSection(label: "Preparing Show Notes")
            }
        }
        .task(id: input) {
            guard let description else { return }
            let notes = await Self.prepare(description, duration)
            if !Task.isCancelled { prepared = (input, notes) }
        }
    }

    @concurrent private static func prepare(_ description: String, _ duration: Double?) async -> PlaybackShowNotes.Document {
        PlaybackShowNotes.document(description, duration: duration)
    }
}

struct InspectorActions: SwiftUI.View {
    let row: EpisodeRow
    @Bindable var app: ApplicationModel
    let editing: PlaylistEditingModel
    let presentation: PlaylistPresentation
    let startedPlayback: () -> Void
    @Environment(\.libraryEditOrigin) private var origin
    private var starred: Bool { row.badge.starred }
    private var played: Bool { row.badge.played }
    private var playing: Bool { app.playback?.displayedEpisodeID == row.id && app.playback?.wantsPlayback == true }
    var body: some SwiftUI.View {
        GlassEffectContainer(spacing: 8) {
            VStack(spacing: 10) {
                Button {
                    if playing { app.playback?.pause() }
                    else { EditOrigin.start(origin) { if await editing.add([row.id], placement: .now) != nil { startedPlayback() } } }
                } label: {
                    Image(systemName: playing ? "pause.fill" : "play.fill").macContentFont(.body.weight(.semibold))
                        .frame(minWidth: 32, minHeight: 32)
                }.buttonStyle(MacGlassButtonStyle()).buttonBorderShape(.circle).help(playing ? "Pause" : "Play now")
                    .accessibilityLabel(playing ? "Pause \(row.title), playing" : "Play Now: \(row.title), not playing")
                HStack(spacing: 8) {
                    icon("Add to a Playlist", help: "Add to a playlist", symbol: EpisodeSwipeLabel.add.symbol) { presentation.present(.add([row.id], false), from: origin) }
                    icon(starred ? "Unstar" : "Star", state: starred ? "Starred" : "Not starred", symbol: starred ? "star.fill" : "star") { EditOrigin.start(origin) { await editing.setStar([row.id], starred: !starred) } }
                    let playedState = Binding(get: { played }, set: { value in
                        EditOrigin.start(origin) { await editing.markPlayed([row.id], played: value) }
                    })
                    icon(played ? "Mark Unplayed" : "Mark Played", help: played ? "Mark unplayed" : "Mark played",
                         symbol: played ? "checkmark.circle.fill" : "checkmark.circle") {
                        playedState.wrappedValue.toggle()
                    }
                    // A checkmark symbol can imply selection even when the Episode is unplayed.
                    .accessibilityRepresentation {
                        Toggle("Played", isOn: playedState)
                            .accessibilityIdentifier("inspector.played")
                    }
                    DownloadIcon(id: row.id, app: app)
                    if let url = row.shareURL {
                        ShareLink(item: url) {
                            MacIconLabel(title: "Share Episode", systemImage: "square.and.arrow.up")
                        }.buttonStyle(.borderless)
                            .help("Share this episode").accessibilityLabel("Share Episode: \(row.title)")
                    }
                }.padding(8).macGlassSurface()
            }.frame(maxWidth: .infinity).foregroundStyle(.primary).tint(.primary).disabled(editing.busy)
        }
    }
    private func icon(_ name: String, help: String? = nil, state: String? = nil, symbol: String, action: @escaping () -> Void) -> some SwiftUI.View {
        Button(action: action) { MacIconLabel(title: name, systemImage: symbol) }
            .buttonStyle(.borderless).help(help ?? name).accessibilityLabel(state.map { "\(name), \($0)" } ?? name)
    }
}

#endif

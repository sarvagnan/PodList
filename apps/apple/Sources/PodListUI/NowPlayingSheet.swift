#if os(macOS)
import AppKit
import SwiftUI
import PodListDomain

@MainActor @Observable
final class NowPlayingPresentation {
    enum Tab: String, CaseIterable { case chapters = "Chapters", details = "Details" }

    private(set) var isOpen = false
    var tab: Tab = .chapters

    func open(_ tab: Tab? = nil) {
        if let tab { self.tab = tab }
        isOpen = true
    }

    func close() { isOpen = false }
    func toggle() { isOpen ? close() : open() }

    @discardableResult
    func escape(inKeyWindow: Bool, hasAttachedSheet: Bool) -> Bool {
        guard isOpen, inKeyWindow, !hasAttachedSheet else { return false }
        close()
        return true
    }
}

/// Escape belongs to the owning Library even when focus is on its underlying table.
private struct NowPlayingEscapeHost: NSViewRepresentable {
    let presentation: NowPlayingPresentation

    func makeNSView(context: Context) -> Host { Host(presentation: presentation) }
    func updateNSView(_ view: Host, context: Context) { view.presentation = presentation }

    final class Host: NSView {
        var presentation: NowPlayingPresentation
        private var monitor: Any?

        init(presentation: NowPlayingPresentation) {
            self.presentation = presentation
            super.init(frame: .zero)
        }

        required init?(coder: NSCoder) { fatalError("init(coder:) has not been implemented") }

        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            if let monitor { NSEvent.removeMonitor(monitor); self.monitor = nil }
            guard window != nil else { return }
            monitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [weak self] event in
                guard let self, let window = self.window, event.keyCode == 53,
                      event.modifierFlags.intersection([.command, .option, .control, .shift]).isEmpty,
                      self.presentation.escape(inKeyWindow: NSApp.keyWindow === window,
                                               hasAttachedSheet: window.attachedSheet != nil) else { return event }
                return nil
            }
        }

        isolated deinit { if let monitor { NSEvent.removeMonitor(monitor) } }
    }
}

struct NowPlayingSurface: SwiftUI.View {
    let presentation: NowPlayingPresentation
    let controller: PlaybackController
    let library: LibraryModel
    let app: ApplicationModel
    let playlistPresentation: PlaylistPresentation
    let openPlaylist: () -> Void
    let barHeightChanged: (CGFloat) -> Void

    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var barHeight: CGFloat = 96
    @State private var retainingContents = false
    @State private var queueSummary: PlaybackQueueSummary?

    private let margin: CGFloat = 8
    private let motionDuration = 0.38

    var body: some SwiftUI.View {
        let isOpen = presentation.isOpen
        GeometryReader { geometry in
            surface(height: max(barHeight, geometry.size.height - margin), isOpen: isOpen)
                .padding(.horizontal, margin)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottom)
        }
        .background(NowPlayingEscapeHost(presentation: presentation))
        .environment(\.libraryPlaybackBarInset, nil)
        .macContentFont(.body)
        .task(id: library.snapshotIdentity) {
            let summary = await PlaybackQueueSummary.prepare(library)
            if !Task.isCancelled { queueSummary = summary }
        }
        .task(id: isOpen) {
            if isOpen {
                retainingContents = true
            } else {
                if !reduceMotion { try? await Task.sleep(for: .seconds(motionDuration)) }
                if !Task.isCancelled { retainingContents = false }
            }
        }
    }

    private func surface(height: CGFloat, isOpen: Bool) -> some SwiftUI.View {
        let shape = UnevenRoundedRectangle(topLeadingRadius: 14, topTrailingRadius: 14)
        let animation: Animation? = reduceMotion ? nil : .spring(duration: motionDuration, bounce: 0.08)
        return surfaceContent(height: height, isOpen: isOpen)
            .frame(height: isOpen ? height : barHeight, alignment: .top)
            .background { shape.fill(Material.regular) }
            .clipShape(shape)
            .shadow(color: .black.opacity(0.20), radius: 10, y: 2)
            .animation(animation, value: isOpen)
    }

    private func surfaceContent(height: CGFloat, isOpen: Bool) -> some SwiftUI.View {
        VStack(spacing: 0) {
            header(isOpen: isOpen)
            if isOpen || retainingContents {
                NowPlayingSheet(presentation: presentation, controller: controller, library: library, app: app,
                                playlistPresentation: playlistPresentation, openPlaylist: openPlaylist)
                    .frame(height: max(0, height - barHeight))
                    .allowsHitTesting(isOpen)
                    .accessibilityHidden(!isOpen)
                    .transition(.identity)
            }
        }
    }

    private func header(isOpen: Bool) -> some SwiftUI.View {
        let close: (() -> Void)? = isOpen ? { presentation.close() } : nil
        return PlayerBar(controller: controller, queue: queueSummary, toggleNowPlaying: { presentation.toggle() }, openNowPlaying: { presentation.open() },
            openChapters: { presentation.open(.chapters) }, openQueue: { presentation.open() }, close: close)
            .onGeometryChange(for: CGFloat.self) {
                EpisodeTableLayout.viewportDimension($0.size.height)
            } action: { height in
                barHeight = height
                barHeightChanged(height)
            }
    }
}

private struct NowPlayingSheet: SwiftUI.View {
    @Bindable var presentation: NowPlayingPresentation
    let controller: PlaybackController
    let library: LibraryModel
    let app: ApplicationModel
    let playlistPresentation: PlaylistPresentation
    let openPlaylist: () -> Void

    var body: some SwiftUI.View {
        VStack(spacing: 0) {
            Divider()
            HStack(spacing: 0) {
                VStack(alignment: .leading, spacing: 10) {
                    Picker("Now Playing Section", selection: $presentation.tab) {
                        ForEach(NowPlayingPresentation.Tab.allCases, id: \.self) { Text($0.rawValue).tag($0) }
                    }
                    .pickerStyle(.segmented).labelsHidden()
                    .accessibilityIdentifier("nowPlaying.section")
                    switch presentation.tab {
                    case .chapters:
                        NowPlayingChapters(controller: controller, library: library, app: app)
                    case .details:
                        NowPlayingDetails(controller: controller, library: library, app: app,
                                          playlistPresentation: playlistPresentation)
                    }
                }
                .padding(.horizontal, 20).padding(.top, 16)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                Divider()
                NowPlayingQueue(library: library, app: app, openPlaylist: openPlaylist)
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Now Playing").accessibilityIdentifier("nowPlaying.sheet")
        .focusedSceneValue(\.podListEpisodeDetails, presentation.isOpen ? { presentation.open(.details) } : nil)
        .focusedSceneValue(\.podListNowPlayingEpisode, (presentation.isOpen ? controller.displayedEpisodeID : nil).map {
            NowPlayingEpisodeContext(id: $0, library: library, presentation: playlistPresentation)
        })
        .focusedSceneValue(\.podListPlayerActions, MenuActionContext(actions: [
            .backToNowPlaying: presentation.isOpen && presentation.tab == .details ? { presentation.open(.chapters) } : nil,
            .retryPlayback: controller.error != nil ? controller.play : nil
        ].compactMapValues { $0 }))
    }
}

private struct NowPlayingChapters: SwiftUI.View {
    struct Row: Identifiable, Sendable {
        let chapter: ChapterRow
        let artwork: URL?
        let podcast: String
        let initials: String
        let time: String
        var id: ChapterRow.ID { chapter.id }
    }

    private struct Input: Equatable {
        let episodeID: String?
        let library: LibraryProjectionIdentity
        let chapters: [ChapterRow]
    }

    let controller: PlaybackController
    let library: LibraryModel
    let app: ApplicationModel
    @State private var prepared: (input: Input, rows: [Row])?

    var body: some SwiftUI.View {
        #if DEBUG
        let _ = app.nowPlayingListBodyEvaluated?(.chapters)
        #endif
        let chapters = controller.chapterRows
        let input = Input(episodeID: controller.displayedEpisodeID, library: library.snapshotIdentity,
                          chapters: chapters)
        Group {
            if chapters.isEmpty {
                ContentUnavailableView("No Chapters", systemImage: "list.bullet")
            } else if let prepared, prepared.input == input {
                ScrollView {
                    LazyVStack(spacing: 0) {
                        ForEach(prepared.rows) { row in
                            NowPlayingChapterRow(row: row, controller: controller)
                            Divider()
                        }
                    }
                    .padding(.bottom, 12)
                }
                .accessibilityIdentifier("nowPlaying.chapters")
            } else {
                ProgressView("Loading Chapters…").frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .task(id: input) {
            let rows = await Self.prepare(chapters, episodeID: input.episodeID, library: library)
            if !Task.isCancelled { prepared = (input, rows) }
        }
    }

    @concurrent private static func prepare(_ chapters: [ChapterRow], episodeID: String?, library: LibraryModel) async -> [Row] {
        let episode = episodeID.map { library.row($0) }
        let podcast = episode?.podcast ?? ""
        let initials = Presentation.initials(podcast)
        return chapters.map {
            Row(chapter: $0, artwork: $0.chapter.artwork.flatMap { URL(string: $0.url) } ?? episode?.artworkURL,
                podcast: podcast, initials: initials, time: Presentation.time($0.chapter.start))
        }
    }
}

private struct NowPlayingChapterRow: SwiftUI.View {
    let row: NowPlayingChapters.Row
    let controller: PlaybackController

    var body: some SwiftUI.View {
        let active = controller.chapterIndex == row.chapter.index
        Button { controller.seek(row.chapter.chapter.start) } label: {
            HStack(spacing: 8) {
                ArtworkView(url: row.artwork, title: row.podcast, size: 28, initials: row.initials)
                Text(row.chapter.title).fontWeight(active ? .semibold : .regular)
                Spacer()
                Text(row.time).macContentFont(.caption).monospacedDigit()
            }
            .padding(5).frame(maxWidth: .infinity, alignment: .leading)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .background(active ? Color.accentColor.opacity(0.12) : .clear, in: .rect(cornerRadius: 5))
        .accessibilityLabel("Go to \(row.chapter.title) at \(row.time)")
        .accessibilityAddTraits(active ? .isSelected : [])
    }
}
#endif

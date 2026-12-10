#if os(macOS)
import AppKit
import SwiftUI
import PodListDomain
import PodListData

enum NowPlayingFocusTarget: Hashable {
    case artwork, chapter, queue, section, upNext
}

@MainActor struct NowPlayingFocusBindings {
    let keyboard: FocusState<NowPlayingFocusTarget?>.Binding
    let voiceOver: AccessibilityFocusState<NowPlayingFocusTarget?>.Binding
    let request: NowPlayingPresentation.FocusRequest?

    func modifier(_ target: NowPlayingFocusTarget, enabled: Bool = true) -> some ViewModifier {
        NowPlayingFocusModifier(bindings: self, target: target, enabled: enabled)
    }
}

struct NowPlayingFocusModifier: ViewModifier {
    let bindings: NowPlayingFocusBindings?
    let target: NowPlayingFocusTarget
    var enabled = true
    #if DEBUG
    @Environment(\.nowPlayingFocusProbe) private var focusProbe
    #endif

    func body(content: Content) -> some SwiftUI.View {
        if let bindings {
            content.focused(bindings.keyboard, equals: target)
                .accessibilityFocused(bindings.voiceOver, equals: target)
                .task(id: enabled ? bindings.request : nil) {
                    guard enabled, bindings.request?.target == target else { return }
                    // The target itself owns delivery when it joins the focus tree.
                    await Task.yield()
                    guard !Task.isCancelled else { return }
                    bindings.keyboard.wrappedValue = target
                    bindings.voiceOver.wrappedValue = target
                    #if DEBUG
                    focusProbe?.delivered = target
                    #endif
                }
        } else {
            content
        }
    }
}

#if DEBUG
@MainActor final class NowPlayingFocusProbe {
    var delivered: NowPlayingFocusTarget?
}

extension EnvironmentValues {
    @Entry var nowPlayingFocusProbe: NowPlayingFocusProbe?
}
#endif

@MainActor @Observable
final class NowPlayingPresentation {
    enum Tab: String, CaseIterable { case chapters = "Chapters", details = "Details" }

    struct FocusRequest: Equatable {
        let target: NowPlayingFocusTarget
        let revision: Int
    }

    private(set) var isOpen = false
    private(set) var focusRequest: FocusRequest?
    @ObservationIgnored private var opener: NowPlayingFocusTarget = .artwork
    var tab: Tab = .chapters

    func open(_ tab: Tab? = nil, from source: NowPlayingFocusTarget = .artwork) {
        if let tab { self.tab = tab }
        if !isOpen { opener = source }
        isOpen = true
        requestFocus(source == .queue ? .upNext : .section)
    }

    func close() {
        guard isOpen else { return }
        isOpen = false
        requestFocus(opener)
    }

    func toggle() { isOpen ? close() : open() }

    private func requestFocus(_ target: NowPlayingFocusTarget) {
        focusRequest = FocusRequest(target: target, revision: (focusRequest?.revision ?? 0) + 1)
    }

    @discardableResult
    func escape(inKeyWindow: Bool, hasAttachedSheet: Bool) -> Bool {
        guard isOpen, inKeyWindow, !hasAttachedSheet else { return false }
        close()
        return true
    }
}

private struct NowPlayingPresentationKey: FocusedValueKey {
    typealias Value = NowPlayingPresentation
}

extension FocusedValues {
    var podListNowPlayingPresentation: NowPlayingPresentation? {
        get { self[NowPlayingPresentationKey.self] }
        set { self[NowPlayingPresentationKey.self] = newValue }
    }
}

struct NowPlayingBrowsingContent: ViewModifier {
    let presentation: NowPlayingPresentation

    func body(content: Content) -> some SwiftUI.View {
        content.accessibilityHidden(presentation.isOpen).allowsHitTesting(!presentation.isOpen)
    }
}

/// Escape belongs to the owning Library even when focus is on its underlying table.
struct NowPlayingEscapeHost: NSViewRepresentable {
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

        override func hitTest(_ point: NSPoint) -> NSView? { nil }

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
    @FocusState private var keyboardFocus: NowPlayingFocusTarget?
    @AccessibilityFocusState(for: .voiceOver) private var voiceOverFocus: NowPlayingFocusTarget?
    private var focus: NowPlayingFocusBindings {
        var request = presentation.focusRequest
        if let pending = request, pending.target == .chapter, controller.chapterRows.isEmpty {
            request = .init(target: .artwork, revision: pending.revision)
        }
        return .init(keyboard: $keyboardFocus, voiceOver: $voiceOverFocus, request: request)
    }

    private let margin: CGFloat = 8
    private let motionDuration = 0.38

    var body: some SwiftUI.View {
        let isOpen = presentation.isOpen
        let queueInput = NowPlayingQueueInput(identity: library.snapshotIdentity, loaded: controller.queueTarget)
        GeometryReader { geometry in
            surface(height: max(barHeight, geometry.size.height - margin), isOpen: isOpen)
                .padding(.horizontal, margin)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottom)
        }
        .background(NowPlayingEscapeHost(presentation: presentation))
        .environment(\.libraryPlaybackBarInset, nil)
        .macContentFont(.body)
        .task(id: queueInput) {
            let summary = await PlaybackQueueSummary.prepare(library, loaded: queueInput.loaded)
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
            .contentShape(shape)
            .shadow(color: .black.opacity(0.20), radius: 10, y: 2)
            .animation(animation, value: isOpen)
    }

    private func surfaceContent(height: CGFloat, isOpen: Bool) -> some SwiftUI.View {
        VStack(spacing: 0) {
            header(isOpen: isOpen)
            if isOpen || retainingContents {
                NowPlayingSheet(presentation: presentation, controller: controller, library: library, app: app,
                                playlistPresentation: playlistPresentation, openPlaylist: openPlaylist, focus: focus)
                    .frame(height: max(0, height - barHeight))
                    .modifier(NowPlayingLayoutBounds(region: .sections))
                    .allowsHitTesting(isOpen)
                    .accessibilityHidden(!isOpen)
                    .transition(.identity)
            }
        }
    }

    private func header(isOpen: Bool) -> some SwiftUI.View {
        let close: (() -> Void)? = isOpen ? { presentation.close() } : nil
        return PlayerBar(controller: controller, queue: queueSummary, toggleNowPlaying: { presentation.toggle() }, openNowPlaying: { presentation.open() },
            openChapters: { presentation.open(.chapters, from: .chapter) },
            openQueue: { presentation.open(from: .queue) }, close: close, focus: focus)
            .modifier(NowPlayingLayoutBounds(region: .bar))
            .onGeometryChange(for: CGFloat.self) {
                EpisodeTableLayout.viewportDimension($0.size.height)
            } action: { height in
                barHeight = height
                barHeightChanged(height)
            }
    }
}

struct NowPlayingLayoutBounds: ViewModifier {
    enum Region: String {
        case bar = "nowPlaying.layout.bar"
        case sections = "nowPlaying.layout.sections"
        case lastNote = "nowPlaying.layout.lastNote"
    }

    let region: Region?
    #if DEBUG
    @Environment(\.nowPlayingLayoutProbes) private var enabled
    #endif

    func body(content: Content) -> some SwiftUI.View {
        #if DEBUG || PODLIST_UI_TOUR
        if let region, exposes(region) {
            content.background {
                NowPlayingLayoutProbe(identifier: region.rawValue)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        } else {
            content
        }
        #else
        content
        #endif
    }

    #if DEBUG || PODLIST_UI_TOUR
    private func exposes(_ region: Region) -> Bool {
        #if PODLIST_UI_TOUR
        if region == .bar || region == .sections { return true }
        #endif
        #if DEBUG
        return enabled
        #else
        return false
        #endif
    }
    #endif
}

#if DEBUG
extension EnvironmentValues {
    @Entry var nowPlayingLayoutProbes = false
}
#endif

#if DEBUG || PODLIST_UI_TOUR
/// Reports layout in the AX value without placing a full-size accessibility element over the pane.
struct NowPlayingLayoutProbe: NSViewRepresentable {
    let identifier: String

    func makeNSView(context: Context) -> Marker { Marker(identifier: identifier) }
    func updateNSView(_ view: Marker, context: Context) {}

    final class Marker: NSView {
        init(identifier: String) {
            super.init(frame: .zero)
            setAccessibilityElement(true)
            setAccessibilityRole(.staticText)
            setAccessibilityIdentifier(identifier)
            setAccessibilityLabel(identifier)
        }

        required init?(coder: NSCoder) { fatalError("init(coder:) has not been implemented") }

        override func hitTest(_ point: NSPoint) -> NSView? { nil }

        override func accessibilityHitTest(_ point: NSPoint) -> Any? { nil }

        var layoutFrame: NSRect {
            window?.convertToScreen(convert(bounds, to: nil)) ?? .zero
        }

        override func accessibilityFrame() -> NSRect {
            let frame = layoutFrame
            guard !frame.isEmpty else { return .zero }
            // Keep a discoverable leaf in the surface's inset for AX snapshots.
            return NSRect(x: frame.minX + min(8, max(0, frame.width - 1)),
                          y: frame.maxY - min(8, frame.height),
                          width: min(1, frame.width), height: min(1, frame.height))
        }

        override func accessibilityValue() -> Any? {
            guard let window else { return nil }
            let frame = layoutFrame
            // Window-relative, top down, so the tour can add the XCUI window origin.
            return "\(frame.minX - window.frame.minX),\(window.frame.maxY - frame.maxY),\(frame.width),\(frame.height)"
        }
    }
}
#endif

private struct NowPlayingSheet: SwiftUI.View {
    @Bindable var presentation: NowPlayingPresentation
    let controller: PlaybackController
    let library: LibraryModel
    let app: ApplicationModel
    let playlistPresentation: PlaylistPresentation
    let openPlaylist: () -> Void
    let focus: NowPlayingFocusBindings
    @State private var episode: NowPlayingEpisodeMetadata?

    var body: some SwiftUI.View {
        let episodeID = presentation.isOpen ? controller.displayedEpisodeID : nil
        let currentEpisode = episode?.id == episodeID ? episode : nil
        VStack(spacing: 0) {
            Divider()
            HStack(spacing: 0) {
                VStack(alignment: .leading, spacing: 10) {
                    Picker("Now Playing Section", selection: $presentation.tab) {
                        ForEach(NowPlayingPresentation.Tab.allCases, id: \.self) { Text($0.rawValue).tag($0) }
                    }
                    .pickerStyle(.segmented).labelsHidden()
                    .accessibilityLabel("Now Playing Section")
                    .accessibilityIdentifier("nowPlaying.section")
                    .modifier(focus.modifier(.section))
                    switch presentation.tab {
                    case .chapters:
                        NowPlayingChapters(controller: controller, app: app)
                    case .details:
                        NowPlayingDetails(controller: controller, library: library, app: app,
                                          playlistPresentation: playlistPresentation, metadata: currentEpisode)
                    }
                }
                .padding(.horizontal, 20).padding(.top, 16)
                .frame(minWidth: 0, maxWidth: .infinity, minHeight: 0, maxHeight: .infinity, alignment: .topLeading)
                .clipped()
                Divider()
                NowPlayingQueue(library: library, app: app, controller: controller, focus: focus, openPlaylist: openPlaylist)
                    .frame(minWidth: 0, maxWidth: .infinity, minHeight: 0, maxHeight: .infinity, alignment: .topLeading)
                    .clipped()
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Now Playing").accessibilityIdentifier("nowPlaying.sheet")
        .focusedSceneValue(\.podListEpisodeDetails, presentation.isOpen ? { presentation.open(.details) } : nil)
        .task(id: EpisodeMetadataRequest(episodeID, in: app.database)) {
            guard let episodeID, let database = app.database else { episode = nil; return }
            await observeNowPlayingEpisode(episodeID, in: database) { metadata in
                if episode != metadata { episode = metadata }
            }
        }
        .focusedSceneValue(\.podListNowPlayingEpisode, episodeID.map { id in
            NowPlayingEpisodeContext(id: id, library: library, presentation: playlistPresentation,
                metadata: .init(id: id, shareURL: currentEpisode?.shareURL, chapters: controller.chapterRows))
        })
        .focusedSceneValue(\.podListPlayerActions, MenuActionContext(actions: [
            .backToNowPlaying: presentation.isOpen && presentation.tab == .details ? { presentation.open(.chapters) } : nil,
            .retryPlayback: controller.error != nil ? controller.play : nil
        ].compactMapValues { $0 }))
    }
}

struct NowPlayingChapters: SwiftUI.View {
    struct Row: Identifiable, Sendable {
        let chapter: ChapterRow
        let artwork: URL?
        let podcast: String
        let initials: String
        let time: String
        let seekLabel: String
        let selection: LibraryValue<Bool>
        var id: ChapterRow.ID { chapter.id }
    }

    private struct Input: Equatable {
        let metadata: PlaybackDisplay.Metadata?
        let chapters: [ChapterRow]
    }

    let controller: PlaybackController
    let app: ApplicationModel
    @State private var prepared: (input: Input, rows: [Row])?

    var body: some SwiftUI.View {
        #if DEBUG
        let _ = app.nowPlayingListBodyEvaluated?(.chapters)
        #endif
        let chapters = controller.chapterRows
        let selections = controller.chapterSelection
        let input = Input(metadata: controller.metadata, chapters: chapters)
        Group {
            if chapters.isEmpty {
                ContentUnavailableView("No Chapters", systemImage: "list.bullet")
            } else if let prepared, prepared.input == input {
                ScrollView {
                    LazyVStack(spacing: 0) {
                        ForEach(prepared.rows) { row in
                            NowPlayingChapterRow(row: row, controller: controller, app: app)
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
            let rows = await Self.prepare(chapters, selections: selections, metadata: input.metadata)
            if !Task.isCancelled { prepared = (input, rows) }
        }
    }

    @concurrent private static func prepare(_ chapters: [ChapterRow], selections: [LibraryValue<Bool>], metadata: PlaybackDisplay.Metadata?) async -> [Row] {
        let podcast = metadata?.podcast ?? ""
        let initials = Presentation.initials(podcast)
        return zip(chapters, selections).map { chapter, selection in
            let time = Presentation.time(chapter.chapter.start)
            return Row(chapter: chapter, artwork: chapter.chapter.artwork.flatMap { URL(string: $0.url) } ?? metadata?.artwork,
                       podcast: podcast, initials: initials, time: time, seekLabel: "Go to \(chapter.title) at \(time)",
                       selection: selection)
        }
    }
}

private struct NowPlayingChapterRow: SwiftUI.View {
    let row: NowPlayingChapters.Row
    let controller: PlaybackController

    let app: ApplicationModel

    var body: some SwiftUI.View {
        #if DEBUG
        let _ = app.nowPlayingChapterRowEvaluated?(row.chapter.index)
        #endif
        let active = row.selection.value
        NowPlayingChapterButton(title: row.seekLabel, selected: active,
                                controller: controller, position: row.chapter.chapter.start) {
            HStack(spacing: 8) {
                ArtworkView(url: row.artwork, title: row.podcast, size: 28, initials: row.initials, resolution: .thumbnail)
                Text(row.chapter.title).fontWeight(active ? .semibold : .regular)
                Spacer()
                Text(row.time).macContentFont(.caption).monospacedDigit()
            }
            .padding(5).frame(maxWidth: .infinity, alignment: .leading)
        }
        .background(active ? Color.accentColor.opacity(0.12) : .clear, in: .rect(cornerRadius: 5))
    }
}

/// Keep the chapter controls native inside the lazy scroll view. AppKit's
/// point queries reach the button instead of stopping at the scroll container.
private struct NowPlayingChapterButton<Label: SwiftUI.View>: NSViewRepresentable {
    let title: String
    let selected: Bool
    let controller: PlaybackController
    let position: Double
    @ViewBuilder let label: Label

    struct Content: SwiftUI.View {
        let label: Label
        let environment: EnvironmentValues

        var body: some SwiftUI.View {
            label.environment(\.self, environment).accessibilityHidden(true)
        }
    }

    func makeNSView(context: Context) -> Host {
        Host(content: Content(label: label, environment: context.environment))
    }

    func updateNSView(_ button: Host, context: Context) {
        button.hosted.rootView = Content(label: label, environment: context.environment)
        button.title = title
        button.setAccessibilityLabel(title)
        button.setAccessibilitySelected(selected)
        button.controller = controller
        button.position = position
    }

    func sizeThatFits(_ proposal: ProposedViewSize, nsView: Host, context: Context) -> CGSize? {
        guard let width = proposal.width, width.isFinite else { return nil }
        return nsView.hosted.sizeThatFits(in: CGSize(width: width, height: .greatestFiniteMagnitude))
    }

    final class Host: NSButton {
        let hosted: NSHostingController<Content>
        weak var controller: PlaybackController?
        var position: Double = 0

        init(content: Content) {
            hosted = NSHostingController(rootView: content)
            super.init(frame: .zero)
            cell = Cell()
            isBordered = false
            target = self
            action = #selector(seek)
            hosted.sizingOptions = []
            hosted.view.autoresizingMask = [.width, .height]
            hosted.view.frame = bounds
            addSubview(hosted.view)
        }

        required init?(coder: NSCoder) { nil }

        override func hitTest(_ point: NSPoint) -> NSView? { super.hitTest(point) == nil ? nil : self }

        @objc private func seek() { controller?.seek(position) }

        final class Cell: NSButtonCell {
            override func accessibilityLabel() -> String? { title }

            override func drawTitle(_ title: NSAttributedString, withFrame frame: NSRect, in controlView: NSView) -> NSRect {
                frame // The hosting view draws the row's label.
            }
        }
    }
}
#endif

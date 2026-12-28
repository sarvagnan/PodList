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
    fileprivate(set) var isExpanded = false
    private(set) var currentEpisodeRequest = 0

    func revealCurrentEpisode() { currentEpisodeRequest += 1 }

    private(set) var focusRequest: FocusRequest?
    @ObservationIgnored private var opener: NowPlayingFocusTarget = .artwork
    var tab: Tab = .chapters
    var choosingPlaylist = false

    func open(_ tab: Tab? = nil, from source: NowPlayingFocusTarget = .artwork) {
        if let tab { self.tab = tab }
        if !isOpen { opener = source }
        isOpen = true
        requestFocus(source == .queue ? .upNext : .section)
    }

    /// The Playlist menu and Up Next use the same chooser in this Library window.
    func showPlaylistChooser() {
        choosingPlaylist = true
        open(from: .queue)
    }

    func close() {
        guard isOpen else { return }
        choosingPlaylist = false
        isOpen = false
        isExpanded = false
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

/// Recognizes deliberate two-finger vertical trackpad swipes on the playback bar / Now Playing surface.
struct NowPlayingScrollGesturePolicy {
    enum Action: Equatable { case open, close }

    static let triggerThreshold: CGFloat = 32
    private var accumulatedX: CGFloat = 0
    private var accumulatedFingerUp: CGFloat = 0
    private var triggered = false

    mutating func reset() {
        accumulatedX = 0
        accumulatedFingerUp = 0
        triggered = false
    }

    // A close swipe can leave the shrinking surface before the fingers lift.
    // Consume its remaining deltas and inertia even over the exposed Library.
    mutating func consumesTail(phase: NSEvent.Phase, momentum: NSEvent.Phase, precise: Bool) -> Bool {
        guard triggered else { return false }
        if !precise || phase == .began || phase == .mayBegin || (phase.isEmpty && momentum.isEmpty) {
            reset()
            return false
        }
        if phase == .cancelled || momentum == .ended || momentum == .cancelled { reset() }
        return true
    }

    mutating func handle(
        deltaX: CGFloat,
        deltaY: CGFloat,
        isDirectionInvertedFromDevice: Bool,
        hasPreciseDeltas: Bool,
        isMomentum: Bool,
        isGestureStart: Bool,
        isGestureEnd: Bool,
        isOpen: Bool,
        canCloseFromLocation: Bool
    ) -> Action? {
        if isGestureEnd {
            reset()
            return nil
        }
        guard hasPreciseDeltas, !isMomentum else { return nil }
        if isGestureStart { reset() }
        guard !triggered else { return nil }

        // Convert macOS scroll delta into physical finger movement (+ = fingers moving up).
        let fingerUp = isDirectionInvertedFromDevice ? -deltaY : deltaY
        accumulatedX += deltaX
        accumulatedFingerUp += fingerUp

        guard abs(accumulatedFingerUp) >= Self.triggerThreshold,
              abs(accumulatedFingerUp) > abs(accumulatedX) * 1.3 else { return nil }

        if !isOpen && accumulatedFingerUp >= Self.triggerThreshold {
            triggered = true
            return .open
        }
        if isOpen && canCloseFromLocation && accumulatedFingerUp <= -Self.triggerThreshold {
            triggered = true
            return .close
        }
        return nil
    }
}

/// Monitors trackpad two-finger scroll up on the collapsed playback bar (open) and down on Now Playing (close).
struct NowPlayingScrollGestureHost: NSViewRepresentable {
    let presentation: NowPlayingPresentation
    let barHeight: CGFloat

    func makeNSView(context: Context) -> Host { Host(presentation: presentation, barHeight: barHeight) }
    func updateNSView(_ view: Host, context: Context) {
        view.presentation = presentation
        view.barHeight = barHeight
    }

    final class Host: NSView {
        var presentation: NowPlayingPresentation
        var barHeight: CGFloat
        private var monitor: Any?
        private var policy = NowPlayingScrollGesturePolicy()

        init(presentation: NowPlayingPresentation, barHeight: CGFloat) {
            self.presentation = presentation
            self.barHeight = barHeight
            super.init(frame: .zero)
        }

        required init?(coder: NSCoder) { fatalError("init(coder:) has not been implemented") }

        override func hitTest(_ point: NSPoint) -> NSView? { nil }

        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            if let monitor { NSEvent.removeMonitor(monitor); self.monitor = nil }
            guard window != nil else { return }
            monitor = NSEvent.addLocalMonitorForEvents(matching: .scrollWheel) { [weak self] event in
                guard let self, let window = self.window, event.window === window,
                      window.attachedSheet == nil else { return event }
                if self.policy.consumesTail(phase: event.phase, momentum: event.momentumPhase,
                                            precise: event.hasPreciseScrollingDeltas) { return nil }
                let localPoint = self.convert(event.locationInWindow, from: nil)
                guard self.bounds.contains(localPoint) else {
                    if event.phase == .ended || event.phase == .cancelled { self.policy.reset() }
                    return event
                }
                let isOpen = self.presentation.isOpen
                let canClose = isOpen && self.canClose(at: localPoint, windowPoint: event.locationInWindow, in: window)
                let action = self.policy.handle(
                    deltaX: event.scrollingDeltaX,
                    deltaY: event.scrollingDeltaY,
                    isDirectionInvertedFromDevice: event.isDirectionInvertedFromDevice,
                    hasPreciseDeltas: event.hasPreciseScrollingDeltas,
                    isMomentum: !event.momentumPhase.isEmpty,
                    isGestureStart: event.phase == .began || event.phase == .mayBegin,
                    isGestureEnd: event.phase == .ended || event.phase == .cancelled,
                    isOpen: isOpen,
                    canCloseFromLocation: canClose
                )
                switch action {
                case .open:
                    self.presentation.open()
                    return nil
                case .close:
                    self.presentation.close()
                    return nil
                case nil:
                    // While collapsed, prevent trackpad scroll over the floating bar from scrolling content behind it.
                    return !isOpen && event.hasPreciseScrollingDeltas ? nil : event
                }
            }
        }

        private func canClose(at localPoint: NSPoint, windowPoint: NSPoint, in window: NSWindow) -> Bool {
            // In non-flipped NSView coordinates, the header sits along the top edge (maxY - barHeight ... maxY).
            if localPoint.y >= bounds.maxY - max(barHeight, PlayerBar.barHeight) {
                return true
            }
            guard let contentView = window.contentView,
                  let hit = contentView.hitTest(windowPoint) else { return true }
            var cursor: NSView? = hit
            while let view = cursor {
                if let scrollView = view as? NSScrollView {
                    let clipBounds = scrollView.contentView.bounds
                    let minY = scrollView.documentView?.bounds.minY ?? 0
                    let topOffset = scrollView.contentView.isFlipped ? clipBounds.minY - minY : (scrollView.documentView?.bounds.maxY ?? 0) - clipBounds.maxY
                    return topOffset <= 1
                }
                cursor = view.superview
            }
            return true
        }

        isolated deinit { if let monitor { NSEvent.removeMonitor(monitor) } }
    }
}

private extension NSColor {
    /// 100% opaque playback bar surface (light #f6f6f8, dark #2a2a2f).
    static let podListPlaybackBarSurface = NSColor(name: "PodListPlaybackBarSurface") { appearance in
        let match = appearance.bestMatch(from: [.accessibilityHighContrastDarkAqua, .accessibilityHighContrastAqua, .darkAqua, .aqua])
        if match == .accessibilityHighContrastDarkAqua { return .black }
        if match == .accessibilityHighContrastAqua { return .white }
        return match == .darkAqua
            ? NSColor(srgbRed: 42 / 255, green: 42 / 255, blue: 47 / 255, alpha: 1)
            : NSColor(srgbRed: 246 / 255, green: 246 / 255, blue: 248 / 255, alpha: 1)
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
    @State private var barHeight: CGFloat = PlayerBar.barHeight
    @State private var expanded = false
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

    private let horizontalMargin: CGFloat = 14
    private let bottomMargin: CGFloat = 12
    private let topMargin: CGFloat = 8
    private let motionDuration = 0.18

    var body: some SwiftUI.View {
        let isOpen = presentation.isOpen
        let queueInput = NowPlayingQueueInput(identity: library.snapshotIdentity, loaded: controller.queueTarget)
        GeometryReader { geometry in
            surface(height: max(barHeight, geometry.size.height - topMargin - bottomMargin), isOpen: isOpen)
                .padding(.horizontal, horizontalMargin)
                .padding(.bottom, bottomMargin)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottom)
        }
        .background {
            // Avoid fragments of list text showing through the narrow margins.
            if isOpen { Rectangle().fill(.regularMaterial).allowsHitTesting(false).accessibilityHidden(true) }
        }
        .background(NowPlayingEscapeHost(presentation: presentation))
        .environment(\.libraryPlaybackBarInset, nil)
        .macContentFont(.body)
        .task(id: queueInput) {
            let summary = await PlaybackQueueSummary.prepare(library, loaded: queueInput.loaded)
            if !Task.isCancelled { queueSummary = summary }
        }
        .onChange(of: isOpen, initial: true) { _, open in
            if open { retainingContents = true }
            withAnimation(reduceMotion ? nil : .easeOut(duration: motionDuration), completionCriteria: .removed) {
                expanded = open
            } completion: {
                if open && presentation.isOpen { presentation.isExpanded = true }
                if !open && !presentation.isOpen { retainingContents = false }
            }
        }
    }

    private func surface(height: CGFloat, isOpen: Bool) -> some SwiftUI.View {
        let shape = RoundedRectangle(cornerRadius: 16, style: .continuous)
        return surfaceContent(height: height, isOpen: isOpen)
            // Lay out the two panes at their destination size. Only the visible
            // frame changes during the reveal, never the Library's safe area.
            .frame(height: height, alignment: .top)
            // Rows that arrive during the reveal must move with their header,
            // including the AppKit-backed list inside Up Next.
            .geometryGroup()
            .frame(height: expanded ? height : barHeight, alignment: .top)
            .background {
                ZStack {
                    shape.fill(Color(nsColor: .podListPlaybackBarSurface))
                    NowPlayingScrollGestureHost(presentation: presentation, barHeight: barHeight)
                }
            }
            .overlay {
                shape.strokeBorder(Color.primary.opacity(0.12), lineWidth: 1)
                    .allowsHitTesting(false)
            }
            .clipShape(shape)
            .contentShape(shape)
            .shadow(color: .black.opacity(0.14), radius: 14, y: 4)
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
                barHeightChanged(height + bottomMargin)
            }
    }
}

struct NowPlayingLayoutBounds: ViewModifier {
    enum Region: String {
        case bar = "nowPlaying.layout.bar"
        case titles = "nowPlaying.layout.titles"
        case close = "nowPlaying.layout.close"
        case queue = "nowPlaying.layout.queue"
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
        let episodeID = controller.displayedEpisodeID
        let currentEpisode = episode?.id == episodeID ? episode : nil
        VStack(spacing: 0) {
            Divider()
            HStack(spacing: 0) {
                VStack(alignment: .leading, spacing: 10) {
                    Picker("", selection: $presentation.tab) {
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
                NowPlayingQueue(library: library, app: app, controller: controller, focus: focus,
                                openPlaylist: openPlaylist, presentation: presentation)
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
                metadata: .init(id: id, shareURL: currentEpisode?.shareURL, chapters: controller.chapterRows,
                                subscriptionID: currentEpisode?.detail?.episode.subscriptionId))
        })
        .focusedSceneValue(\.podListPlayerActions, MenuActionContext(actions: [
            .backToNowPlaying: presentation.isOpen && presentation.tab == .details ? { presentation.open(.chapters) } : nil,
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
                PodListEmptyState("No Chapters", systemImage: "list.bullet",
                                  description: "Choose Details for show notes.")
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
                ArtworkView(url: row.artwork, title: row.podcast, size: 28, initials: row.initials)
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

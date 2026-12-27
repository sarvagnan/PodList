#if os(macOS)
import PodListCore
import PodListDomain
import SwiftUI

extension EnvironmentValues {
    /// The floating bar's measured height, including its outer padding.
    @Entry var libraryPlaybackBarInset: CGFloat? = nil
}

private struct PlaybackBarScrollClearance: ViewModifier {
    @Environment(\.libraryPlaybackBarInset) private var inset
    var usesNativeInsets = false

    @ViewBuilder
    func body(content: Content) -> some SwiftUI.View {
        if usesNativeInsets {
            content.safeAreaPadding(.bottom, inset)
        } else {
            content.contentMargins(.bottom, inset, for: .scrollContent)
        }
    }
}

extension SwiftUI.View {
    func playbackBarScrollClearance(usesNativeInsets: Bool = false) -> some SwiftUI.View {
        modifier(PlaybackBarScrollClearance(usesNativeInsets: usesNativeInsets))
    }
}

/// Center short content in the unobstructed viewport and let longer content scroll.
struct LibraryEmptyStateScroll<Content: SwiftUI.View>: SwiftUI.View {
    @Environment(\.libraryPlaybackBarInset) private var inset
    @ViewBuilder let content: () -> Content

    var body: some SwiftUI.View {
        GeometryReader { viewport in
            ScrollView {
                content()
                    .fixedSize(horizontal: false, vertical: true)
                    .frame(maxWidth: .infinity)
                    .frame(minHeight: max(0, viewport.size.height - (inset ?? 0)))
            }
            .playbackBarScrollClearance()
            .scrollBounceBehavior(.basedOnSize)
        }
    }
}

struct PlayerBar: SwiftUI.View {
    static let barHeight: CGFloat = 86
    // Reserve the same space collapsed and expanded. The 28 pt Close target
    // sits 6 pt from the edge, leaving a 4 pt gap to the queue control.
    private static let trailingInset: CGFloat = 38
    static let pillWidth: CGFloat = 80
    static let pillSpacing: CGFloat = 8
    static let railWidth = 3 * pillWidth + 2 * pillSpacing

    let controller: PlaybackController
    let queue: PlaybackQueueSummary?
    let toggleNowPlaying: () -> Void
    let openNowPlaying: () -> Void
    let openChapters: () -> Void
    let openQueue: () -> Void
    var close: (() -> Void)?
    var focus: NowPlayingFocusBindings?
    @Environment(\.macTextScale) private var textScale

    var body: some SwiftUI.View {
        if let value = controller.metadata {
            VStack(spacing: 0) {
                if let playing = controller.playing, let status = playing.status {
                    MacPlayingStatus(status: status, choose: playing.choose)
                        // The button that closes Now Playing is in this corner.
                        .padding(.trailing, close == nil ? 0 : Self.trailingInset)
                    Divider()
                }
                ViewThatFits(in: .horizontal) {
                    singleRow(value, compact: false)
                    singleRow(value, compact: true)
                    VStack(spacing: 8) {
                        HStack(spacing: 12) { transport(value); middle }
                        extras.frame(maxWidth: .infinity, alignment: .trailing)
                    }
                    .padding(.leading, 14)
                    .padding(.trailing, Self.trailingInset)
                    .padding(.vertical, 10)
                }
                if let error = controller.error {
                    FailureFeedback(message: error, retryTitle: "Retry Playback") { controller.play() }
                        .macContentFont(.caption).padding([.horizontal, .bottom], 8)
                }
            }
            .fixedSize(horizontal: false, vertical: true)
            .macContentFont(.body).tint(.primary)
            .background {
                Button(action: toggleNowPlaying) {
                    Color.clear.contentShape(Rectangle())
                }
                .buttonStyle(.plain).focusable(false).accessibilityHidden(true)
            }
            .overlay(alignment: .topTrailing) {
                if let close {
                    Button(action: close) {
                        MacIconLabel(title: "Close Now Playing", systemImage: "chevron.down")
                    }
                    .buttonStyle(.borderless).help("Close Now Playing (Escape)")
                    .accessibilityIdentifier("nowPlaying.close")
                    .modifier(NowPlayingLayoutBounds(region: .close))
                    .padding(6)
                }
            }
            .accessibilityElement(children: .contain).accessibilityLabel("Player")
            .accessibilityIdentifier("library.player")
        }
    }

    private func singleRow(_ value: PlaybackDisplay.Metadata, compact: Bool) -> some SwiftUI.View {
        let railWidth = Self.railWidth * textScale
        // Reclaim 4 pt on each side of the title in the compact layout so
        // the Close clearance doesn't force a second row at minimum width.
        return HStack(spacing: compact ? 6 : 18) {
            // Keep the title centered on wide windows. At minimum width, reclaim
            // the unused space beside the transport before adding a second row.
            transport(value)
                .frame(width: compact ? nil : railWidth, alignment: .leading)
            // ViewThatFits measures the room needed to seek regardless of title length.
            middle
                .frame(minWidth: 200 * textScale, idealWidth: 200 * textScale, maxWidth: .infinity)
            extras
                .frame(width: railWidth, alignment: .trailing)
        }
        .padding(.leading, 14)
        .padding(.trailing, Self.trailingInset)
        .frame(height: Self.barHeight * textScale)
    }

    private func transport(_ value: PlaybackDisplay.Metadata) -> some SwiftUI.View {
        HStack(spacing: 14) {
            Button(action: openNowPlaying) {
                ArtworkView(url: value.artwork, title: value.podcast, size: 56, initials: controller.artworkInitials)
            }
            .buttonStyle(.plain).modifier(MacButtonShape(cornerRadius: 10))
            .help("Open Now Playing").accessibilityLabel("Open Now Playing")
            .modifier(NowPlayingFocusModifier(bindings: focus, target: .artwork))
            TransportControls(controller: controller)
        }
    }

    /// Fixed-height metadata slot above a pinned seek bar so toggling chapters
    /// only re-centers the text block without shifting the seek bar or bar height.
    private var middle: some SwiftUI.View {
        VStack(spacing: 0) {
            VStack(spacing: 1.5) {
                PlayerChapterControls(controller: controller, openChapters: openChapters, focus: focus)
                Button(action: toggleNowPlaying) {
                    VStack(spacing: 1.5) {
                        Text(controller.metadata?.title ?? "")
                            .macContentFont(.headline).lineLimit(1)
                        PlayerSubtitle(controller: controller)
                            .macContentFont(.caption)
                            .foregroundStyle(MacReadableSecondaryStyle()).lineLimit(1)
                    }
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .contentShape(Rectangle())
                    .modifier(NowPlayingLayoutBounds(region: .titles))
                }
                .buttonStyle(.plain)
                .modifier(MacButtonShape(cornerRadius: 5))
                .accessibilityIdentifier("player.title")
                .accessibilityHint(close == nil ? "Open Now Playing" : "Close Now Playing")
                .help(Presentation.tooltip("\(close == nil ? "Open Now Playing" : "Close Now Playing") — \(controller.metadata?.title ?? "")"))
            }
            .frame(height: 48 * textScale, alignment: .center)
            PlayerSeek(controller: controller)
                .disabled(!controller.acceptsButtons)
                .frame(height: 18 * textScale)
        }
        .frame(height: 68 * textScale)
        .multilineTextAlignment(.center)
    }

    private var extras: some SwiftUI.View {
        HStack(spacing: Self.pillSpacing * textScale) {
            Group {
                PlayerSleepControl(controller: controller)
                PlayerSpeedControl(controller: controller)
            }
            .disabled(!controller.acceptsButtons)
            PlayerQueueControl(queue: queue, open: openQueue, focus: focus)
                .modifier(NowPlayingLayoutBounds(region: .queue))
        }
    }
}

/// The line about another Device, above the player: what it does, and what can be done about it.
private struct MacPlayingStatus: SwiftUI.View {
    let status: PlayingStatus
    let choose: (CorePlayingChoice) -> Void
    @Environment(\.macTextScale) private var textScale

    var body: some SwiftUI.View {
        HStack(spacing: 8) {
            if status.busy || status.symbol != nil {
                ZStack {
                    if status.busy { ProgressView().controlSize(.mini) }
                    else if let symbol = status.symbol { Image(systemName: symbol) }
                }
                .frame(width: 16 * textScale)
                .accessibilityHidden(true)
            }
            HStack(spacing: 6) {
                Text(status.title).fontWeight(.semibold)
                if let detail = status.detail { Text(detail).foregroundStyle(MacReadableSecondaryStyle()) }
            }
            .lineLimit(1).truncationMode(.middle)
            .accessibilityElement(children: .combine)
            .accessibilityValue(status.busy ? "In progress" : "")
            .accessibilityIdentifier("player.elsewhere")
            Spacer(minLength: 8)
            ForEach(status.actions) { action in
                Button { choose(action.choice) } label: {
                    Text(action.title).macContentFont(.callout).fontWeight(action.main ? .semibold : .regular)
                }
                    .disabled(!action.enabled)
                    .accessibilityLabel(action.spoken ?? action.title)
                    .fixedSize()
            }
            if let dismiss = status.dismiss {
                Button { choose(dismiss) } label: { MacIconLabel(title: "Dismiss", systemImage: "xmark") }
                    .buttonStyle(.borderless).help("Dismiss").frame(height: 16 * textScale)
            }
        }
        .macContentFont(.callout)
        .controlSize(.small)
        .padding(.horizontal, 14)
        .padding(.vertical, 6)
    }
}

/// The podcast, and quietly what an older app or a paused Device played last.
private struct PlayerSubtitle: SwiftUI.View {
    let controller: PlaybackController

    var body: some SwiftUI.View {
        let podcast = controller.metadata?.podcast ?? ""
        if controller.playedElsewhere(now: .now) != nil {
            TimelineView(.everyMinute) { context in
                Text("\(podcast) · \(controller.playedElsewhere(now: max(context.date, .now)) ?? "")")
            }
        } else { Text(podcast) }
    }
}

private struct PlayerChapterControls: SwiftUI.View {
    let controller: PlaybackController
    let openChapters: () -> Void
    let focus: NowPlayingFocusBindings?
    @Environment(\.macTextScale) private var textScale

    var body: some SwiftUI.View {
        if !controller.chapterRows.isEmpty {
            let chapter = controller.chapterNavigation
            HStack(spacing: 6) {
                Button { controller.chapter(-1) } label: {
                    MacIconLabel(title: "Previous Chapter", systemImage: "backward.end.fill")
                }
                .disabled(!chapter.canGoBack || !controller.acceptsButtons).help("Previous Chapter")
                Button(action: openChapters) {
                    Text(chapter.title).fontWeight(.semibold).lineLimit(1)
                }
                .accessibilityIdentifier("player.chapter")
                .modifier(NowPlayingFocusModifier(bindings: focus, target: .chapter))
                .help("Open Chapters")
                Button { controller.chapter(1) } label: {
                    MacIconLabel(title: "Next Chapter", systemImage: "forward.end.fill")
                }
                .disabled(!chapter.canGoForward || !controller.acceptsButtons).help("Next Chapter")
            }
            .macContentFont(.caption2).buttonStyle(.borderless)
            .foregroundStyle(MacRowAccentStyle())
            .opacity(controller.acceptsButtons ? 1 : 0.5)
            // The buttons are taller than the text, and would push the podcast into the seek bar.
            .frame(height: 14 * textScale)
        }
    }
}

private struct PlayerPill: SwiftUI.View {
    let symbol: String?
    let value: String
    let hovered: Bool
    @Environment(\.macTextScale) private var textScale

    var body: some SwiftUI.View {
        HStack(spacing: 4) {
            if let symbol {
                Image(systemName: symbol)
                    .font(.system(size: 10.5 * textScale, weight: .semibold))
                    .accessibilityHidden(true)
            }
            Text(value).monospacedDigit().lineLimit(1).fontWeight(.semibold)
        }
        .macContentFont(.caption)
        .padding(.horizontal, 5)
        .frame(width: PlayerBar.pillWidth * textScale, height: 27 * textScale)
        .background(Capsule().fill(Color.primary.opacity(hovered ? 0.11 : 0.07)))
        .overlay(Capsule().strokeBorder(Color.primary.opacity(hovered ? 0.16 : 0.08), lineWidth: 1))
        .modifier(MacButtonShape(cornerRadius: 13.5 * textScale))
        .contentShape(Capsule())
    }
}

private struct PlayerQueueControl: SwiftUI.View {
    let queue: PlaybackQueueSummary?
    let open: () -> Void
    let focus: NowPlayingFocusBindings?
    @State private var hovered = false

    var body: some SwiftUI.View {
        Button(action: open) {
            PlayerPill(symbol: "music.note.list", value: queue?.compactCountText ?? "0 next", hovered: hovered)
        }
        .buttonStyle(.plain)
        .onHover { hovered = $0 }
        .accessibilityLabel("Up Next").accessibilityValue(queue?.accessibilityValue ?? "")
        .help(Presentation.tooltip("Show Up Next — \(queue?.name ?? "Active Playlist")"))
        .modifier(NowPlayingFocusModifier(bindings: focus, target: .queue))
    }
}

/// SwiftUI can deliver hover only to the nested pill button in Now Playing.
/// Track the entire stepper, including the gaps between buttons, without
/// intercepting clicks or changing the pill's accessible actions.
private struct PlayerStepHover: NSViewRepresentable {
    let changed: (Bool) -> Void

    func makeNSView(context: Context) -> Region { Region(frame: .zero) }
    func updateNSView(_ view: Region, context: Context) { view.changed = changed }

    final class Region: NSView {
        var changed: ((Bool) -> Void)?
        override init(frame: NSRect) {
            super.init(frame: frame)
            addTrackingArea(NSTrackingArea(rect: .zero, options: [.mouseEnteredAndExited, .activeInKeyWindow, .inVisibleRect],
                                           owner: self, userInfo: nil))
        }
        required init?(coder: NSCoder) { nil }
        override func hitTest(_ point: NSPoint) -> NSView? { nil }
        override func mouseEntered(with event: NSEvent) { changed?(true) }
        override func mouseExited(with event: NSEvent) { changed?(false) }
    }
}

private struct PlayerStepper: SwiftUI.View {
    let title: String
    let value: String
    let description: String
    var symbol: String?
    var active = false
    var muted = false
    let increaseTitle: String
    let decreaseTitle: String
    let canIncrease: Bool
    let canDecrease: Bool
    let cycle: () -> Void
    let increase: () -> Void
    let decrease: () -> Void

    @Environment(\.macTextScale) private var textScale
    @State private var pointerInside = false
    @FocusState private var hasFocus: Bool
    private var hovered: Bool { pointerInside || hasFocus }

    var body: some SwiftUI.View {
        VStack(spacing: 2) {
            step(increaseTitle, symbol: "plus", enabled: canIncrease, action: increase)
            Button(action: cycle) {
                PlayerPill(symbol: symbol, value: value, hovered: hovered)
                    .foregroundStyle(pillForeground)
            }
            .buttonStyle(.plain)
            .accessibilityLabel(title)
            .accessibilityValue(description)
            .accessibilityHint("Activate to cycle")
            .accessibilityAdjustableAction { direction in
                switch direction {
                case .increment: if canIncrease { increase() }
                case .decrement: if canDecrease { decrease() }
                @unknown default: break
                }
            }
            .help("Cycle \(title) (\(description))")
            step(decreaseTitle, symbol: "minus", enabled: canDecrease, action: decrease)
        }
        .macContentFont(.caption)
        .contentShape(Rectangle())
        .background(PlayerStepHover { pointerInside = $0 })
        .focused($hasFocus)
        .animation(.easeOut(duration: 0.14), value: hovered)
        .accessibilityElement(children: .contain)
    }

    private var pillForeground: AnyShapeStyle {
        if active { return AnyShapeStyle(MacRowAccentStyle()) }
        if muted { return AnyShapeStyle(MacReadableSecondaryStyle()) }
        return AnyShapeStyle(.primary)
    }

    private func step(_ title: String, symbol: String, enabled: Bool, action: @escaping () -> Void) -> some SwiftUI.View {
        Button(action: action) {
            MacIconLabel(title: title, systemImage: symbol)
                .font(.system(size: 10 * textScale, weight: .bold))
                .frame(width: 32 * textScale, height: 20 * textScale)
                .contentShape(RoundedRectangle(cornerRadius: 6))
        }
        .buttonStyle(.plain)
        .foregroundStyle(MacReadableSecondaryStyle())
        .disabled(!enabled)
        .help(title)
        .opacity(hovered ? (enabled ? 1 : 0.3) : 0)
        .allowsHitTesting(hovered)
    }
}

private struct PlayerSpeedControl: SwiftUI.View {
    let controller: PlaybackController

    var body: some SwiftUI.View {
        let trimmed = controller.trimmedSeconds
        let detail = trimmed > 0 ? "\(controller.speedTitle), \(trimmed) s of silence trimmed" : controller.speedTitle
        PlayerStepper(title: "Playback Speed", value: controller.speedTitle, description: detail,
            increaseTitle: "Increase speed by 0.25×", decreaseTitle: "Decrease speed by 0.25×",
            canIncrease: controller.displaySpeed < 3, canDecrease: controller.displaySpeed > 0.5,
            cycle: controller.cycleSpeed, increase: { controller.stepSpeed(up: true) }, decrease: { controller.stepSpeed(up: false) })
    }
}

private struct PlayerSleepControl: SwiftUI.View {
    let controller: PlaybackController

    var body: some SwiftUI.View {
        let sleep = controller.sleepValue
        PlayerStepper(title: "Sleep Timer", value: sleep.compactTitle, description: sleep.description,
            symbol: sleep.active ? "moon.fill" : "moon",
            active: sleep.active, muted: !sleep.active,
            increaseTitle: "Add 5 minutes", decreaseTitle: "Remove 5 minutes",
            canIncrease: true, canDecrease: sleep.active, cycle: controller.cycleSleep,
            increase: { controller.stepSleep(up: true) }, decrease: { controller.stepSleep(up: false) })
    }
}

struct TransportControls: SwiftUI.View {
    @Bindable var controller: PlaybackController
    @State private var hoveredBack = false
    @State private var hoveredForward = false

    var body: some SwiftUI.View {
        HStack(spacing: 8) {
            Button { controller.skip(-15) } label: {
                MacIconLabel(title: "Back 15 Seconds", systemImage: "gobackward.15")
                    .font(.system(size: 20, weight: .regular))
                    .frame(width: 38, height: 38)
                    .background(Circle().fill(Color.primary.opacity(hoveredBack ? 0.08 : 0)))
            }
            .buttonStyle(.plain)
            .onHover { hoveredBack = $0 }
            .disabled(!controller.acceptsButtons)
            .help("Back 15 Seconds")

            Button { controller.toggle() } label: {
                MacIconLabel(title: controller.wantsPlayback ? "Pause" : "Play",
                             systemImage: controller.wantsPlayback ? "pause.fill" : "play.fill")
                    .font(.system(size: 18, weight: .bold))
                    .foregroundStyle(Color(nsColor: .windowBackgroundColor))
                    .frame(width: 46, height: 46)
                    .background(Circle().fill(Color.primary))
            }
            .buttonStyle(.plain)
            .help(controller.wantsPlayback ? "Pause (Space in Library)" : "Play (Space in Library)")

            Button { controller.skip(30) } label: {
                MacIconLabel(title: "Forward 30 Seconds", systemImage: "goforward.30")
                    .font(.system(size: 20, weight: .regular))
                    .frame(width: 38, height: 38)
                    .background(Circle().fill(Color.primary.opacity(hoveredForward ? 0.08 : 0)))
            }
            .buttonStyle(.plain)
            .onHover { hoveredForward = $0 }
            .disabled(!controller.acceptsButtons)
            .help("Forward 30 Seconds")
        }
        .labelStyle(.iconOnly)
    }
}
struct PlayerSeek: SwiftUI.View {
    let controller: PlaybackController
    @State private var draft: Double?
    @State private var draftText: PlaybackPositionText?
    @State private var scrubbing = false

    var body: some SwiftUI.View {
        let duration = controller.seekDuration
        let position = controller.display?.position ?? 0
        let upperBound = max(1, duration ?? 1)
        let text = draftText ?? controller.positionText
        HStack(spacing: 8) {
            Text(text.elapsed).accessibilityHidden(true)
            VStack(spacing: 0) {
                Slider(value: Binding(get: { min(upperBound, draft ?? position) }, set: { value in
                    if scrubbing {
                        draft = value
                        draftText = PlaybackPositionText(position: value, duration: duration)
                    } else {
                        controller.seek(value)
                    }
                }), in: 0...upperBound) { editing in
                    scrubbing = editing
                    if editing {
                        if draft == nil {
                            draft = position
                            draftText = PlaybackPositionText(position: position, duration: duration)
                        }
                    } else {
                        if let draft { controller.seek(draft) }
                        draft = nil
                        draftText = nil
                    }
                }
                .controlSize(.mini).disabled(duration == nil)
                .accessibilityLabel("Position").accessibilityValue(text.elapsed)
                PlayerChapterMarkers(rows: controller.chapterRows, duration: upperBound).equatable()
            }
            Text(text.remaining).accessibilityHidden(true)
        }
        .macContentFont(.caption2).foregroundStyle(MacReadableSecondaryStyle()).monospacedDigit()
        .onChange(of: controller.displayedEpisodeID) { _, _ in
            scrubbing = false; draft = nil; draftText = nil
        }
    }
}

private struct PlayerChapterMarkers: SwiftUI.View, Equatable {
    let rows: [ChapterRow]
    let duration: Double

    var body: some SwiftUI.View {
        GeometryReader { geometry in
            ForEach(rows) { row in
                Rectangle().fill(.secondary).frame(width: 1, height: 4)
                    .offset(x: min(geometry.size.width, max(0, geometry.size.width * row.chapter.start / duration)))
                    .help(Presentation.tooltip(row.title))
            }
        }
        .frame(height: 4).accessibilityHidden(true)
    }
}

struct SpeedMenu: SwiftUI.View {
    let controller: PlaybackController?
    var body: some SwiftUI.View {
        Menu("Playback Speed") {
            if let controller {
                Button("Increase Speed by 0.25×") { controller.stepSpeed(up: true) }
                    .disabled(controller.displaySpeed >= PlaybackController.speedRange.upperBound)
                Button("Decrease Speed by 0.25×") { controller.stepSpeed(up: false) }
                    .disabled(controller.displaySpeed <= PlaybackController.speedRange.lowerBound)
                Button("Cycle Speed") { controller.cycleSpeed() }
                Divider()
                PlaybackSpeedItems(controller: controller)
            }
        }.menuStyle(.borderlessButton).fixedSize()
    }
}
struct SleepMenu: SwiftUI.View {
    let controller: PlaybackController?
    private func choice(_ title: String, selected: Bool, action: @escaping () -> Void) -> some SwiftUI.View {
        Toggle(title, isOn: Binding(get: { selected }, set: { if $0 { action() } }))
    }
    var body: some SwiftUI.View {
        Menu("Sleep Timer") {
            Button("Add 5 Minutes") { controller?.stepSleep(up: true) }
            Button("Remove 5 Minutes") { controller?.stepSleep(up: false) }
                .disabled(controller?.sleepTimer == nil)
            Button("Cycle Sleep Timer") { controller?.cycleSleep() }
            Divider()
            ForEach([5, 10, 15, 30, 45, 60, 90, 120], id: \.self) { minutes in
                choice("\(minutes) minutes", selected: timerSelected(minutes)) { controller?.sleepAfter(minutes: Double(minutes)) }
            }
            choice("End of Chapter", selected: chapterSelected) { controller?.sleepAtChapterEnd() }
                .disabled(controller?.chapterRows.isEmpty != false)
            choice("End of Episode", selected: controller?.sleepTimer == .episodeEnd) { controller?.setSleep(.episodeEnd) }
            choice("Sleep Off", selected: controller?.sleepTimer == nil) { controller?.setSleep(nil) }
        }.menuStyle(.borderlessButton).fixedSize()
    }
    private func timerSelected(_ minutes: Int) -> Bool {
        guard case .until = controller?.sleepTimer else { return false }
        return controller?.sleepMinutes == Double(minutes)
    }
    private var chapterSelected: Bool { if case .chapterEnd = controller?.sleepTimer { true } else { false } }
}
/// Each playback window owns its seek dialog; the focused menu never opens a
/// sheet in another Library window.
struct PlaybackSeekHost: ViewModifier {
    let app: ApplicationModel
    @State private var presented = false
    func body(content: Content) -> some SwiftUI.View {
        content
            .focusedSceneValue(\.podListSeek, app.playback?.acceptsButtons == true && app.playback?.seekDuration.map { $0 > 0 } == true ? { presented = true } : nil)
            .sheet(isPresented: $presented) {
                if let controller = app.playback { PlaybackSeekSheet(controller: controller) }
            }
    }
}
private struct PlaybackSeekSheet: SwiftUI.View {
    @Bindable var controller: PlaybackController
    @Environment(\.dismiss) private var dismiss
    @Environment(\.locale) private var locale
    @State private var time = ""
    @State private var episodeID: String?
    @State private var validation = FormValidationVisibility()
    private var episodeChanged: Bool { episodeID != nil && episodeID != controller.displayedEpisodeID }
    private var position: Double? {
        guard episodeID != nil, !episodeChanged else { return nil }
        return FormNumbers.seekPosition(time, duration: controller.seekDuration, locale: locale)
    }
    private var problem: String? {
        if episodeChanged { return "The playing Episode changed. Cancel and reopen Go to Time." }
        return validation.message(FormNumbers.seekProblem(time, duration: controller.seekDuration, locale: locale))
    }
    var body: some SwiftUI.View {
        PodListSheet(title: "Go to Time", width: 420, actionTitle: "Go", actionEnabled: position != nil,
                     cancel: { dismiss() }, action: go) {
            VStack(alignment: .leading, spacing: 16) {
                LabeledContent("Position") {
                    VStack(alignment: .leading, spacing: 4) {
                        TextField("Position", text: Binding(get: { time }, set: { text in
                            validation.edited(from: time, to: text); time = text
                        })).labelsHidden().accessibilityIdentifier("seek.position").onSubmit { go() }
                        if !episodeChanged, let hint = FormNumbers.seekHint(duration: controller.seekDuration) {
                            Text(hint).macContentFont(.caption).foregroundStyle(MacReadableSecondaryStyle())
                                .fixedSize(horizontal: false, vertical: true)
                        }
                        if let message = problem {
                            Text(message).macContentFont(.caption).foregroundStyle(Color.podListError)
                                .fixedSize(horizontal: false, vertical: true)
                        }
                    }
                }
            }
        }
        .onAppear { episodeID = controller.displayedEpisodeID }
        .focusedSceneValue(\.podListPanelActions, MenuActionContext(actions: [
            .cancel: { dismiss() }, .go: position == nil ? nil : { go() }
        ].compactMapValues { $0 }))
    }
    private func go() { guard let position else { return }; controller.seek(position); dismiss() }
}
#endif

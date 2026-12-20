#if os(macOS)
import SwiftUI
import PodListDomain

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
                ViewThatFits(in: .horizontal) {
                    HStack(spacing: 16) {
                        transport(value)
                        middle.frame(minWidth: 200 * textScale, maxWidth: .infinity)
                        extras
                    }
                    VStack(spacing: 8) {
                        HStack(spacing: 12) { transport(value); middle }
                        extras.frame(maxWidth: .infinity, alignment: .trailing)
                    }
                }
                .padding(.leading, 18).padding(.trailing, 32).padding(.vertical, 10)
                .frame(minHeight: 96)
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
                    .padding(6)
                }
            }
            .accessibilityElement(children: .contain).accessibilityLabel("Player")
            .accessibilityIdentifier("library.player")
        }
    }

    private func transport(_ value: PlaybackDisplay.Metadata) -> some SwiftUI.View {
        HStack(spacing: 10) {
            Button(action: openNowPlaying) { ArtworkView(url: value.artwork, title: value.podcast, size: 48, initials: controller.artworkInitials) }
                .buttonStyle(.plain).modifier(MacButtonShape(cornerRadius: 8))
                .help("Open Now Playing").accessibilityLabel("Open Now Playing")
                .modifier(NowPlayingFocusModifier(bindings: focus, target: .artwork))
            TransportControls(controller: controller)
        }
    }

    private var middle: some SwiftUI.View {
        VStack(spacing: 3) {
            ZStack {
                Color.clear
                PlayerChapterControls(controller: controller, openChapters: openChapters, focus: focus)
            }
            .frame(height: 18 * textScale)
            Text(controller.metadata?.title ?? "").macContentFont(.headline).lineLimit(1)
                .help(controller.metadata?.title ?? "")
                .frame(maxWidth: .infinity)
            Text(controller.metadata?.podcast ?? "").macContentFont(.caption)
                .foregroundStyle(MacReadableSecondaryStyle()).lineLimit(1)
            PlayerSeek(controller: controller)
        }
        .multilineTextAlignment(.center)
    }

    private var extras: some SwiftUI.View {
        HStack(spacing: 12) {
            PlayerSleepControl(controller: controller).frame(width: 108 * textScale)
            PlayerSpeedControl(controller: controller).frame(width: 46 * textScale)
            Button(action: openQueue) {
                VStack(alignment: .leading, spacing: 3) {
                    Label(queue?.name ?? "Active Playlist", systemImage: "music.note.list")
                        .fontWeight(.semibold).lineLimit(1)
                    Text(queue?.countText ?? "0 after current").macContentFont(.caption)
                        .foregroundStyle(MacReadableSecondaryStyle())
                }
                .frame(maxWidth: 124 * textScale, alignment: .leading)
            }
            .buttonStyle(.plain).modifier(MacButtonShape(cornerRadius: 6, outset: 5))
            .accessibilityLabel("Up Next").accessibilityValue(queue?.accessibilityValue ?? "")
            .help("Show Up Next")
            .modifier(NowPlayingFocusModifier(bindings: focus, target: .queue))
        }
    }
}

private struct PlayerChapterControls: SwiftUI.View {
    let controller: PlaybackController
    let openChapters: () -> Void
    let focus: NowPlayingFocusBindings?

    var body: some SwiftUI.View {
        if !controller.chapterRows.isEmpty {
            let chapter = controller.chapterNavigation
            HStack(spacing: 8) {
                Button { controller.chapter(-1) } label: {
                    MacIconLabel(title: "Previous Chapter", systemImage: "backward.end.fill")
                }
                .disabled(!chapter.canGoBack).help("Previous Chapter")
                Button(action: openChapters) {
                    Text(chapter.title).fontWeight(.semibold).lineLimit(1)
                }
                .accessibilityIdentifier("player.chapter")
                .modifier(NowPlayingFocusModifier(bindings: focus, target: .chapter))
                .help("Open Chapters")
                Button { controller.chapter(1) } label: {
                    MacIconLabel(title: "Next Chapter", systemImage: "forward.end.fill")
                }
                .disabled(!chapter.canGoForward).help("Next Chapter")
            }
            .macContentFont(.caption).buttonStyle(.borderless)
        }
    }
}

private struct PlayerStepper: SwiftUI.View {
    let title: String
    let value: String
    let description: String
    var symbol: String?
    let increaseTitle: String
    let decreaseTitle: String
    let canIncrease: Bool
    let canDecrease: Bool
    let cycle: () -> Void
    let increase: () -> Void
    let decrease: () -> Void

    var body: some SwiftUI.View {
        VStack(spacing: 2) {
            step(increaseTitle, symbol: "plus", enabled: canIncrease, action: increase)
            Button(action: cycle) {
                HStack(spacing: 4) {
                    if let symbol { Image(systemName: symbol).accessibilityHidden(true) }
                    Text(value).monospacedDigit().lineLimit(1).fontWeight(.semibold)
                }
            }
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
        .buttonStyle(.borderless)
        .accessibilityElement(children: .contain)
    }

    private func step(_ title: String, symbol: String, enabled: Bool, action: @escaping () -> Void) -> some SwiftUI.View {
        Button(action: action) { MacIconLabel(title: title, systemImage: symbol) }
            .disabled(!enabled).help(title)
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
        PlayerStepper(title: "Sleep Timer", value: sleep.title, description: sleep.description,
            symbol: sleep.active ? "moon.fill" : "moon",
            increaseTitle: "Add 5 minutes", decreaseTitle: "Remove 5 minutes",
            canIncrease: true, canDecrease: sleep.active, cycle: controller.cycleSleep,
            increase: { controller.stepSleep(up: true) }, decrease: { controller.stepSleep(up: false) })
    }
}

struct TransportControls: SwiftUI.View {
    @Bindable var controller: PlaybackController
    var body: some SwiftUI.View {
        HStack(spacing: 14) {
            Button { controller.skip(-15) } label: {
                MacIconLabel(title: "Back 15 Seconds", systemImage: "gobackward.15")
            }.help("Go back 15 seconds")
            Button { controller.toggle() } label: {
                MacIconLabel(title: controller.wantsPlayback ? "Pause" : "Play", systemImage: controller.wantsPlayback ? "pause.fill" : "play.fill")
            }.help(controller.wantsPlayback ? "Pause (Space in Library)" : "Play (Space in Library)")
            Button { controller.skip(30) } label: {
                MacIconLabel(title: "Forward 30 Seconds", systemImage: "goforward.30")
            }.help("Go forward 30 seconds")
        }.labelStyle(.iconOnly).buttonStyle(.borderless).font(.title3)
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
                    .help(row.title)
            }
        }
        .frame(height: 4).accessibilityHidden(true)
    }
}

struct SpeedMenu: SwiftUI.View {
    let controller: PlaybackController?
    var body: some SwiftUI.View {
        Menu("Playback Speed") {
            Picker("Speed", selection: Binding(get: { controller?.displaySpeed ?? 1 }, set: { controller?.setSpeed($0) })) {
                ForEach([0.5, 0.75, 1, 1.25, 1.5, 1.75, 2, 2.5, 3, 4], id: \.self) { speed in
                    Text("\(speed.formatted())×").tag(speed)
                }
            }.pickerStyle(.inline)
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
            .focusedSceneValue(\.podListSeek, app.playback?.seekDuration.map { $0 > 0 } == true ? { presented = true } : nil)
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

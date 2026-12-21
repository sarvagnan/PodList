#if os(macOS)
import Foundation
import SwiftUI

/// Device-local reading preference, shared by commands and every window.
@MainActor @Observable public final class MacTextSizePreference {
    static let key = "PodList.textSizePercent"
    static let bounds = 100...200
    static let step = 10
    private let defaults: UserDefaults
    public var percent: Int {
        didSet {
            let bounded = Self.clamp(percent)
            if bounded != percent { percent = bounded }
            defaults.set(bounded, forKey: Self.key)
        }
    }
    public init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
        let saved = defaults.object(forKey: Self.key) == nil ? 100 : defaults.integer(forKey: Self.key)
        percent = Self.clamp(saved)
    }
    static func clamp(_ percent: Int) -> Int { min(bounds.upperBound, max(bounds.lowerBound, percent)) }
    public var scale: CGFloat { CGFloat(percent) / 100 }
    public var canGrow: Bool { percent < Self.bounds.upperBound }
    public var canShrink: Bool { percent > Self.bounds.lowerBound }
    public func bigger() { percent += Self.step }
    public func smaller() { percent -= Self.step }
    public func actualSize() { percent = 100 }
}

extension EnvironmentValues {
    @Entry var macTextScale: CGFloat = 1
}

private struct MacContentFont: ViewModifier {
    @Environment(\.macTextScale) private var scale
    let font: Font
    func body(content: Content) -> some SwiftUI.View { content.font(scale == 1 ? font : font.scaled(by: scale)) }
}

public extension SwiftUI.View {
    /// Set once per scene. Presentations inherit the environment, not a visual transform.
    func macTextSize(_ preference: MacTextSizePreference) -> some SwiftUI.View {
        environment(preference).environment(\.macTextScale, preference.scale)
    }
}

extension SwiftUI.View {
    func macContentFont(_ font: Font) -> some SwiftUI.View { modifier(MacContentFont(font: font)) }
}

struct MacTextSizeControl: SwiftUI.View {
    @Environment(MacTextSizePreference.self) private var preference
    var body: some SwiftUI.View {
        @Bindable var preference = preference
        VStack(alignment: .leading, spacing: 5) {
            Picker("Text Size", selection: $preference.percent) {
                ForEach(Array(stride(from: 100, through: 200, by: 10)), id: \.self) { percent in
                    Text("\(percent)%").tag(percent)
                }
            }.accessibilityLabel("Text Size")
            Text("Enlarges content text in all windows. The sidebar follows macOS sidebar icon size. You can also use View › Bigger or Smaller.")
                .macContentFont(.caption).foregroundStyle(MacReadableSecondaryStyle())
                .fixedSize(horizontal: false, vertical: true)
        }.frame(maxWidth: .infinity, alignment: .leading)
    }
}

public struct MacTextSizeCommands: Commands {
    private let preference: MacTextSizePreference
    public init(preference: MacTextSizePreference) { self.preference = preference }
    public var body: some Commands {
        CommandGroup(after: .sidebar) {
            Divider()
            Button("Bigger") { preference.bigger() }
                .keyboardShortcut("+", modifiers: .command).disabled(!preference.canGrow)
            Button("Smaller") { preference.smaller() }
                .keyboardShortcut("-", modifiers: .command).disabled(!preference.canShrink)
            Button("Actual Size") { preference.actualSize() }
                .keyboardShortcut("0", modifiers: .command).disabled(preference.percent == 100)
        }
    }
}

/// The title and Podcast share the same baseline spacing in every Episode table.
struct MacEpisodeRowTitle: SwiftUI.View {
    let title: String
    let podcast: String
    let isSelected: Bool
    var isCurrentEntry = false
    var openPodcast: (() -> Void)? = nil
    @Environment(\.macTextScale) private var textScale
    @State private var podcastHovered = false

    var body: some SwiftUI.View {
        VStack(alignment: .leading, spacing: 2) {
            Text(title).lineLimit(textScale > 1 ? nil : 1).truncationMode(.tail)
                .fixedSize(horizontal: false, vertical: true)
                .help(title)
            HStack(spacing: 6) {
                if let openPodcast {
                    Button(action: openPodcast) {
                        Text(podcast)
                            .lineLimit(textScale > 1 ? nil : 1)
                            .underline(podcastHovered)
                            .foregroundStyle(MacReadableSecondaryStyle(isSelected: isSelected))
                    }
                    .buttonStyle(.plain)
                    .onHover { isHovering in
                        podcastHovered = isHovering
                        if isHovering { NSCursor.pointingHand.push() } else { NSCursor.pop() }
                    }
                    .onDisappear {
                        if podcastHovered {
                            podcastHovered = false
                            NSCursor.pop()
                        }
                    }
                    .help("Open \(podcast) in Subscriptions")
                } else {
                    Text(podcast).lineLimit(textScale > 1 ? nil : 1)
                        .foregroundStyle(MacReadableSecondaryStyle(isSelected: isSelected))
                }
                if isCurrentEntry {
                    Label("Current Entry", systemImage: "play.circle.fill")
                        .fixedSize().foregroundStyle(MacRowAccentStyle())
                }
            }.macContentFont(.caption)
        }
        .padding(.vertical, textScale > 1 ? 4 : 2)
    }
}

struct MacEpisodeStateMark: SwiftUI.View {
    let state: EpisodePlaybackMark
    let isSelected: Bool

    var body: some SwiftUI.View {
        Image(systemName: state.symbol)
            .foregroundStyle(MacReadableSecondaryStyle(isSelected: isSelected))
            .accessibilityLabel("Playback State")
            .accessibilityValue(state.rawValue)
            .help(state.rawValue)
    }
}

/// At enlarged sizes, metadata flows below the title instead of competing for
/// fixed table columns. A native List keeps selection, keyboard and menu behavior.
struct MacReadingRow<Title: SwiftUI.View>: SwiftUI.View {
    var isSelected = false
    @ViewBuilder let title: () -> Title
    let metadata: () -> String
    var body: some SwiftUI.View {
        VStack(alignment: .leading, spacing: 6) {
            title()
            Text(metadata()).macContentFont(.caption).foregroundStyle(MacReadableSecondaryStyle(isSelected: isSelected))
        }
        .lineLimit(nil).fixedSize(horizontal: false, vertical: true).padding(.vertical, 6)
    }
}
#endif

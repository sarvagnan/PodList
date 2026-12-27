#if os(macOS)
import SwiftUI

/// Reserve readable title/action space before adding metadata columns. Allow for
/// AppKit's inset table margins, inter-column spacing and a vertical scroller.
struct EpisodeTableLayout {
    struct ColumnWidth {
        let minimum: CGFloat
        let ideal: CGFloat
        let maximum: CGFloat

        fileprivate func allowingExtraWidth(_ extra: CGFloat) -> Self {
            Self(minimum: minimum, ideal: ideal, maximum: min(maximum, ideal + max(0, extra)))
        }
    }

    static let minimumTitleWidth: CGFloat = 200
    static let published = ColumnWidth(minimum: 85, ideal: 110, maximum: 200)
    static let position = ColumnWidth(minimum: 70, ideal: 90, maximum: 150)
    static let length = ColumnWidth(minimum: 60, ideal: 75, maximum: 130)
    static let state = ColumnWidth(minimum: 110, ideal: 150, maximum: 260)
    static let podcastState = ColumnWidth(minimum: 110, ideal: 150, maximum: 260)

    let width: CGFloat

    init(width: CGFloat) { self.width = Self.viewportDimension(width) }

    static func viewportDimension(_ measurement: CGFloat) -> CGFloat {
        measurement.isFinite && measurement > 0 ? measurement : 0
    }

    static func viewportSize(_ measurement: CGSize) -> CGSize {
        CGSize(width: viewportDimension(measurement.width), height: viewportDimension(measurement.height))
    }

    var showsDateOrPosition: Bool { width >= 400 }
    var showsLength: Bool { width >= 480 }
    var showsState: Bool { width >= 640 }

    /// Every visible metadata column has a consistent, useful resize range, while the
    /// primary Episode column flexes smoothly to absorb viewport and neighbor changes.
    // The first column also contains artwork, badges and two action buttons.
    // Give it the spare metadata space in a split window. Keep resize limits
    // unchanged so a dragged divider still takes priority over these defaults.
    private func preferred(_ limits: ColumnWidth, compact: CGFloat) -> ColumnWidth {
        let ideal = min(limits.ideal, compact + max(0, width - 700) / 3)
        return ColumnWidth(minimum: limits.minimum, ideal: ideal, maximum: limits.maximum)
    }

    var libraryPublished: ColumnWidth { preferred(Self.published, compact: 96) }
    var libraryLength: ColumnWidth { preferred(Self.length, compact: 60) }
    var libraryState: ColumnWidth { preferred(Self.state, compact: 110) }
    var libraryTitle: ColumnWidth { flexibleTitle(dateOrPosition: libraryPublished, length: libraryLength, state: libraryState) }

    var playlistTitle: ColumnWidth { flexibleTitle(dateOrPosition: Self.position, length: libraryLength, state: libraryState) }
    var podcastTitle: ColumnWidth { flexibleTitle(dateOrPosition: Self.published, length: Self.length, state: Self.podcastState) }

    private func flexibleTitle(dateOrPosition: ColumnWidth, length: ColumnWidth, state: ColumnWidth) -> ColumnWidth {
        let ideal = titleWidth(dateOrPosition: dateOrPosition.ideal, length: length.ideal, state: state.ideal)
        return ColumnWidth(minimum: Self.minimumTitleWidth, ideal: ideal, maximum: max(ideal, width))
    }

    var tableChrome: CGFloat {
        let count: CGFloat = 1 + (showsDateOrPosition ? 1 : 0) + (showsLength ? 1 : 0) + (showsState ? 1 : 0)
        return 17 * count + 36
    }

    private func titleWidth(dateOrPosition: CGFloat, length: CGFloat, state: CGFloat) -> CGFloat {
        let metadata = (showsDateOrPosition ? dateOrPosition : 0)
            + (showsLength ? length : 0) + (showsState ? state : 0)
        return max(Self.minimumTitleWidth, width - metadata - tableChrome)
    }

    func playbackMark(for mark: EpisodePlaybackMark?) -> EpisodePlaybackMark? {
        showsState ? nil : mark
    }
}

extension TableColumn {
    func width(_ limits: EpisodeTableLayout.ColumnWidth) -> Self {
        width(min: limits.minimum, ideal: limits.ideal, max: limits.maximum)
    }
}

/// Wait for a usable measurement before mounting the native table.
struct EpisodeTableViewport<Content: SwiftUI.View>: SwiftUI.View {
    @ViewBuilder let content: (EpisodeTableLayout) -> Content

    var body: some SwiftUI.View {
        GeometryReader { geometry in
            let layout = EpisodeTableLayout(width: geometry.size.width)
            if layout.width > 0 { content(layout) }
        }
    }
}

#endif

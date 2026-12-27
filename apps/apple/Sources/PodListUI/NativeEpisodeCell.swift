#if os(macOS)
import AppKit
import Observation
import enum PodListDomain.PlaylistPlay
import SwiftUI
import Synchronization

/// AppKit owns the selection background and the cell's accessibility role.
final class NativeEpisodeRowView: NSTableRowView {
    private var hoverArea: NSTrackingArea?
    override var isSelected: Bool { didSet { if oldValue != isSelected { titleCell?.rowSelected = isSelected } } }

    private var titleCell: NativeEpisodeTitleCell? {
        numberOfColumns > 0 ? view(atColumn: 0) as? NativeEpisodeTitleCell : nil
    }

    override func updateTrackingAreas() {
        super.updateTrackingAreas()
        if hoverArea == nil {
            let area = NSTrackingArea(rect: .zero, options: [.mouseEnteredAndExited, .inVisibleRect, .activeInKeyWindow],
                                      owner: self, userInfo: nil)
            addTrackingArea(area)
            hoverArea = area
        }
        if let title = titleCell {
            let hovered = window.map {
                $0.isKeyWindow && visibleRect.contains(convert($0.mouseLocationOutsideOfEventStream, from: nil))
            } ?? false
            title.rowHovered = hovered
        }
    }

    override func mouseEntered(with event: NSEvent) { titleCell?.rowHovered = true }
    override func mouseExited(with event: NSEvent) { titleCell?.rowHovered = false }

    // AppKit can ask the hit view for its menu before consulting the table.
    override func menu(for event: NSEvent) -> NSMenu? {
        episodeTable?.menu(for: event)
    }

    override func rightMouseDown(with event: NSEvent) {
        if let episodeTable { episodeTable.rightMouseDown(with: event) }
        else { super.rightMouseDown(with: event) }
    }
}

class NativeEpisodeCell: NSTableCellView {
    let label = NSTextField(labelWithString: "")
    private let managesLabelFrame: Bool
    private let wrapsLabel: Bool
    private var observationToken: UInt64 = 0
    private var observeTick: (@MainActor (UInt64) -> Void)?
    private var subscriptions: [@MainActor () -> Void] = []
    private var lastText: String = ""

    private static let singleLineHeight: CGFloat = {
        let field = NSTextField(labelWithString: "Ag")
        return ceil(field.fittingSize.height)
    }()

    init(column: NativeEpisodeColumn, wraps: Bool = false) {
        managesLabelFrame = column != .episode
        wrapsLabel = wraps
        super.init(frame: .zero)
        identifier = column.cellIdentifier(wraps: wraps)
        textField = label
        if wraps {
            label.cell?.usesSingleLineMode = false
            label.cell?.wraps = true
        }
        label.lineBreakMode = wraps ? .byWordWrapping : .byTruncatingTail
        label.maximumNumberOfLines = wraps ? 2 : 1
        if column == .length {
            label.font = .monospacedDigitSystemFont(ofSize: NSFont.systemFontSize, weight: .regular)
        }
        if managesLabelFrame {
            addSubview(label)
        }
    }

    required init?(coder: NSCoder) { nil }

    isolated deinit {
        cancelSubscriptions()
        observationToken &+= 1
    }

    override func prepareForReuse() {
        super.prepareForReuse()
        stopObservation()
    }

    override func layout() {
        super.layout()
        guard managesLabelFrame else { return }
        let width = bounds.width
        let height: CGFloat
        if wrapsLabel, let cell = label.cell {
            height = min(bounds.height, ceil(cell.cellSize(forBounds: NSRect(x: 0, y: 0, width: max(1, width), height: bounds.height)).height))
        } else {
            height = Self.singleLineHeight
        }
        label.frame = NSRect(x: 0, y: floor((bounds.height - height) / 2), width: width, height: height)
    }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        if window == nil {
            cancelSubscriptions()
            observationToken &+= 1
        } else {
            restartObservation()
        }
    }

    func present(_ text: String) {
        if lastText != text {
            lastText = text
            label.stringValue = text
            label.setAccessibilityIdentifier(text)
            if wrapsLabel { needsLayout = true }
        }
    }

    func observeBadge(_ badge: EpisodeBadge) {
        if badge.isLive {
            let read: @MainActor () -> String = { badge.text }
            observe(read) { cell, text in cell.present(text) }
        } else {
            stopObservation()
            present(badge.text)
        }
    }

    /// Only attached cells watch live values. Uses explicit cancellable observer registration
    /// on `LibraryValue` instead of permanent one-shot `withObservationTracking` closures so
    /// detaching or recycling removes every observer in O(1).
    func observe<Value: Sendable>(_ read: (@MainActor () -> Value)?,
                                  update: @escaping @MainActor (NativeEpisodeCell, Value) -> Void) {
        guard let read else {
            stopObservation()
            return
        }
        observeTick = { [weak self] token in
            guard let self, self.observationToken == token, self.window != nil else { return }
            self.cancelSubscriptions()
            let (value, sources) = LibraryValueTracker.track { read() }
            if !sources.isEmpty {
                var cancels: [@MainActor () -> Void] = []
                cancels.reserveCapacity(sources.count)
                for source in sources {
                    cancels.append(source.addUntypedObserver { [weak self] in
                        guard let self, self.observationToken == token, self.window != nil else { return }
                        self.observeTick?(token)
                    })
                }
                self.subscriptions = cancels
            }
            update(self, value)
        }
        cancelSubscriptions()
        observationToken &+= 1
        if window != nil {
            observeTick?(observationToken)
        } else {
            update(self, LibraryValueTracker.readDetached { read() })
        }
    }

    func stopObservation() {
        cancelSubscriptions()
        observationToken &+= 1
        observeTick = nil
    }

    private func cancelSubscriptions() {
        guard !subscriptions.isEmpty else { return }
        let existing = subscriptions
        subscriptions.removeAll(keepingCapacity: true)
        for cancel in existing { cancel() }
    }

    private func restartObservation() {
        cancelSubscriptions()
        observationToken &+= 1
        guard window != nil, let tick = observeTick else { return }
        tick(observationToken)
    }

    // Static labels must allow normal row selection, drags, and double-click.
    override func hitTest(_ point: NSPoint) -> NSView? {
        super.hitTest(point) as? NSButton
    }
}

/// Keep the link close to its text so clicks on the rest of the row still select the Episode.
private final class NativePodcastLinkButton: NSButton {
    static let minimumTarget: CGFloat = 20
    private var hoverArea: NSTrackingArea?
    private var hovered = false { didSet { if oldValue != hovered { refreshTitle() } } }
    var showBorder = false {
        didSet {
            guard oldValue != showBorder else { return }
            refreshTitle()
            needsDisplay = true
            superview?.needsLayout = true
        }
    }

    override func draw(_ dirtyRect: NSRect) {
        super.draw(dirtyRect)
        if showBorder {
            let outline = NSBezierPath(roundedRect: bounds.insetBy(dx: 0.5, dy: 0.5), xRadius: 5, yRadius: 5)
            linkColor.setStroke()
            outline.stroke()
        }
    }

    private var linkText = ""
    private var linkColor: NSColor = .secondaryLabelColor
    private var hoverColor: NSColor = .controlAccentColor
    private var linkFont: NSFont = .systemFont(ofSize: NSFont.smallSystemFontSize)

    override init(frame frameRect: NSRect) {
        super.init(frame: frameRect)
        isBordered = false
        bezelStyle = .inline
        alignment = .natural
        lineBreakMode = .byTruncatingMiddle
        setButtonType(.momentaryLight)
    }

    required init?(coder: NSCoder) { nil }

    func configure(text: String, font: NSFont, color: NSColor, hoverColor: NSColor) {
        let changed = linkText != text || linkColor != color || self.hoverColor != hoverColor || linkFont != font
        linkText = text
        linkFont = font
        linkColor = color
        self.hoverColor = hoverColor
        if changed {
            toolTip = text.isEmpty ? nil : "Open \(text) in Subscriptions"
            setAccessibilityLabel(text.isEmpty ? nil : "Open \(text) in Subscriptions")
            setAccessibilityIdentifier(text)
            refreshTitle()
        }
    }

    func fittedWidth(maxWidth: CGFloat) -> CGFloat {
        guard !linkText.isEmpty, maxWidth > 0 else { return 0 }
        let measured = ceil((linkText as NSString).size(withAttributes: [.font: linkFont]).width)
        return min(maxWidth, max(Self.minimumTarget, measured + (showBorder ? 10 : 2)))
    }

    private func refreshTitle() {
        let style = NSMutableParagraphStyle()
        style.lineBreakMode = .byTruncatingMiddle
        style.firstLineHeadIndent = showBorder ? 5 : 0
        style.tailIndent = showBorder ? -5 : 0
        var attrs: [NSAttributedString.Key: Any] = [
            .font: linkFont,
            .foregroundColor: hovered ? hoverColor : linkColor,
            .paragraphStyle: style
        ]
        if hovered {
            attrs[.underlineStyle] = NSUnderlineStyle.single.rawValue
        }
        attributedTitle = NSAttributedString(string: linkText, attributes: attrs)
    }

    override func updateTrackingAreas() {
        super.updateTrackingAreas()
        if let hoverArea { removeTrackingArea(hoverArea) }
        let area = NSTrackingArea(rect: bounds, options: [.mouseEnteredAndExited, .activeInKeyWindow, .inVisibleRect],
                                  owner: self, userInfo: nil)
        addTrackingArea(area)
        hoverArea = area
    }

    override func resetCursorRects() {
        super.resetCursorRects()
        if !isHidden, !bounds.isEmpty {
            addCursorRect(bounds, cursor: .pointingHand)
        }
    }

    override func mouseEntered(with event: NSEvent) {
        hovered = true
    }

    override func mouseExited(with event: NSEvent) {
        hovered = false
    }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        if window == nil { hovered = false }
    }

    override func menu(for event: NSEvent) -> NSMenu? {
        episodeTable?.menu(for: event)
    }

    override func rightMouseDown(with event: NSEvent) {
        if let episodeTable { episodeTable.rightMouseDown(with: event) }
        else { super.rightMouseDown(with: event) }
    }
}

/// Flat manual-layout container replacing 3 nested NSStackViews (title, subtitle, currentEntry)
/// inside each episode title cell. Eliminates nested AutoLayout constraint solving during scroll.
private final class NativeTitleTextContainer: NSView {
    private static let titleHeight: CGFloat = {
        let field = NSTextField(labelWithString: "Ag")
        return ceil(field.fittingSize.height)
    }()
    private static let captionFont = NSFont.systemFont(ofSize: NSFont.smallSystemFontSize)
    private static let subtitleHeight: CGFloat = {
        let field = NSTextField(labelWithString: "Ag")
        field.font = captionFont
        return ceil(field.fittingSize.height)
    }()
    private static let currentEntryWidth: CGFloat = {
        let field = NSTextField(labelWithString: "Current Entry")
        field.font = captionFont
        return ceil(field.fittingSize.width)
    }()
    // Keep the centre of the row available for Episode selection. Expand the
    // Podcast link towards the bottom edge, never upwards into the title.
    private static let linkHeight = max(NativePodcastLinkButton.minimumTarget, subtitleHeight)

    let titleLabel: NSTextField
    let podcastLabel: NSTextField
    let podcastButton = NativePodcastLinkButton(frame: .zero)
    private var currentEntryIcon: NSImageView?
    private var currentEntryLabel: NSTextField?
    private var currentAccent: NSColor = .labelColor
    var usesPodcastButton = false {
        didSet {
            guard oldValue != usesPodcastButton else { return }
            podcastLabel.isHidden = usesPodcastButton
            podcastButton.isHidden = !usesPodcastButton
            needsLayout = true
        }
    }
    var showsCurrentEntry = false {
        didSet {
            guard oldValue != showsCurrentEntry else { return }
            if showsCurrentEntry {
                ensureCurrentEntryViews()
                currentEntryIcon?.isHidden = false
                currentEntryLabel?.isHidden = false
            } else {
                currentEntryIcon?.isHidden = true
                currentEntryLabel?.isHidden = true
            }
            needsLayout = true
        }
    }

    init(titleLabel: NSTextField, podcastLabel: NSTextField) {
        self.titleLabel = titleLabel
        self.podcastLabel = podcastLabel
        super.init(frame: .zero)
        podcastButton.isHidden = true
        addSubview(titleLabel)
        addSubview(podcastLabel)
        addSubview(podcastButton)
    }

    required init?(coder: NSCoder) { nil }

    override var isFlipped: Bool { true }

    func setAccentColor(_ color: NSColor) {
        currentAccent = color
        currentEntryLabel?.textColor = color
        currentEntryIcon?.contentTintColor = color
    }

    private func ensureCurrentEntryViews() {
        guard currentEntryIcon == nil else { return }
        let icon = NSImageView()
        icon.image = NSImage(systemSymbolName: "play.circle.fill", accessibilityDescription: nil)
        icon.setAccessibilityElement(false)
        icon.contentTintColor = currentAccent
        let text = NSTextField(labelWithString: "Current Entry")
        text.font = Self.captionFont
        text.textColor = currentAccent
        text.lineBreakMode = .byTruncatingTail
        text.maximumNumberOfLines = 1
        addSubview(icon)
        addSubview(text)
        currentEntryIcon = icon
        currentEntryLabel = text
    }

    override func layout() {
        super.layout()
        let width = max(0, bounds.width)
        let linkY = max(0, bounds.height - Self.linkHeight)
        let titleY = max(0, linkY - Self.titleHeight - 1)
        titleLabel.frame = NSRect(x: 0, y: titleY, width: width, height: min(linkY, Self.titleHeight))
        let subY = linkY + (Self.linkHeight - Self.subtitleHeight) / 2
        let isRTL = userInterfaceLayoutDirection == .rightToLeft
        func positionPodcast(width: CGFloat) {
            let frame = NSRect(x: isRTL ? bounds.width - width : 0, y: subY, width: width, height: Self.subtitleHeight)
            podcastLabel.frame = frame
            podcastButton.frame = usesPodcastButton
                ? NSRect(x: frame.minX, y: linkY, width: width, height: Self.linkHeight) : .zero
        }
        if showsCurrentEntry, let icon = currentEntryIcon, let entry = currentEntryLabel {
            let iconSize = Self.subtitleHeight
            let gapToBadge: CGFloat = 6
            let desiredIconSize = min(iconSize, width)
            let desiredEntryWidth = min(Self.currentEntryWidth, max(0, width - desiredIconSize - 4))
            let desiredIconTextGap: CGFloat = desiredEntryWidth > 0 ? 4 : 0
            let badgeTotal = desiredIconSize + desiredIconTextGap + desiredEntryWidth
            let minimum = usesPodcastButton ? min(width, NativePodcastLinkButton.minimumTarget) : 0
            let maxPodcastWidth = max(minimum, width - badgeTotal - gapToBadge)
            let podcastFit = usesPodcastButton
                ? podcastButton.fittedWidth(maxWidth: maxPodcastWidth)
                : (maxPodcastWidth > 0
                    ? ceil(podcastLabel.cell?.cellSize(forBounds: NSRect(x: 0, y: 0, width: maxPodcastWidth, height: Self.subtitleHeight)).width ?? maxPodcastWidth)
                    : 0)
            let podcastWidth = min(maxPodcastWidth, podcastFit)
            positionPodcast(width: podcastWidth)
            let effectiveGap = podcastWidth > 0 ? min(gapToBadge, width - podcastWidth) : 0
            let remainingForBadge = max(0, width - podcastWidth - effectiveGap)
            let clampedIconWidth = min(iconSize, remainingForBadge)
            let clampedIconTextGap: CGFloat = remainingForBadge > clampedIconWidth + 4 ? 4 : 0
            let clampedEntryWidth = min(Self.currentEntryWidth, max(0, remainingForBadge - clampedIconWidth - clampedIconTextGap))

            if isRTL {
                let podcastX = width - podcastWidth
                let iconX = podcastX - effectiveGap - clampedIconWidth
                let entryX = iconX - clampedIconTextGap - clampedEntryWidth
                icon.frame = NSRect(x: iconX, y: subY, width: clampedIconWidth, height: Self.subtitleHeight)
                entry.frame = NSRect(x: entryX, y: subY, width: clampedEntryWidth, height: Self.subtitleHeight)
            } else {
                let iconX = podcastWidth + effectiveGap
                icon.frame = NSRect(x: iconX, y: subY, width: clampedIconWidth, height: Self.subtitleHeight)
                entry.frame = NSRect(x: iconX + clampedIconWidth + clampedIconTextGap, y: subY, width: clampedEntryWidth, height: Self.subtitleHeight)
            }
        } else {
            positionPodcast(width: usesPodcastButton ? podcastButton.fittedWidth(maxWidth: width) : width)
        }
    }
}

final class NativeEpisodeTitleCell: NativeEpisodeCell {
    private enum Symbols {
        static let downloaded = NSImage(systemSymbolName: "arrow.down.circle.fill", accessibilityDescription: "Downloaded")
        static let add = NSImage(systemSymbolName: EpisodeSwipeLabel.add.symbol, accessibilityDescription: nil)
        static let play = NSImage(systemSymbolName: "play.fill", accessibilityDescription: nil)
        static let rewind = NSImage(systemSymbolName: "clock.arrow.circlepath", accessibilityDescription: nil)
        static let played = NSImage(systemSymbolName: EpisodePlaybackMark.played.symbol, accessibilityDescription: nil)
        static let inProgress = NSImage(systemSymbolName: EpisodePlaybackMark.inProgress.symbol, accessibilityDescription: nil)
    }

    private struct Live: Equatable, Sendable {
        var mark: EpisodePlaybackMark?
        var downloaded: Bool
    }

    private struct InkState: Equatable {
        var emphasized: Bool
        var selected: Bool
        var hovered: Bool
    }

    private let ordinal = NSTextField(labelWithString: "")
    let artwork = NativeEpisodeArtworkView()
    private let podcast = NSTextField(labelWithString: "")
    private var textContainer: NativeTitleTextContainer!
    private let playback = NSImageView()
    private let downloaded = NSImageView()
    private let add = NativeEpisodeActionButton()
    private let play = NativeEpisodeActionButton()
    private var live = Live(mark: nil, downloaded: false)
    private var liveBadge: EpisodeBadge?
    private var liveEpisodeID = ""
    private var liveIsDownloaded: ((String) -> Bool)?
    private var lastInk: InkState?
    private var lastPodcast = ""
    private var lastOrdinal: Int? = -1
    private var lastTitleForActions = ""
    private var lastInPlaylistForActions = false
    /// What Play in this row does, which its name says.
    var playlistPlay = PlaylistPlay.keep {
        didSet { if playlistPlay != oldValue, lastInPlaylistForActions, !isRewindAction { namePlay() } }
    }
    private var lastPodcastPageForActions = false
    private var isRewindAction = false
    private var lastDisplayedMark: EpisodePlaybackMark?
    var perform: ((NativeEpisodeTable.RowAction) -> Void)?
    var openPodcast: (() -> Void)? {
        didSet {
            updatePodcastButtonMode()
        }
    }
    private var podcastClickable = false
    var showsPlaybackMark = false {
        didSet {
            if oldValue != showsPlaybackMark {
                bindLiveObservation()
                updatePlaybackMark()
            }
        }
    }
    var rowSelected = false { didSet { if oldValue != rowSelected { updateInk() } } }
    var rowHovered = false {
        didSet {
            if oldValue != rowHovered {
                if rowHovered {
                    let tip = label.stringValue
                    if label.toolTip != tip { label.toolTip = tip }
                }
                updateInk()
            }
        }
    }

    init() {
        super.init(column: .episode)
        let container = NativeTitleTextContainer(titleLabel: label, podcastLabel: podcast)
        textContainer = container
        let caption = NSFont.systemFont(ofSize: NSFont.smallSystemFontSize)
        label.lineBreakMode = .byTruncatingMiddle
        podcast.font = caption
        podcast.lineBreakMode = .byTruncatingMiddle
        podcast.maximumNumberOfLines = 1
        downloaded.image = Symbols.downloaded
        downloaded.setAccessibilityLabel("Downloaded")
        downloaded.isHidden = true
        playback.setAccessibilityLabel("Playback State")
        playback.isHidden = true
        ordinal.font = .monospacedDigitSystemFont(ofSize: NSFont.systemFontSize, weight: .regular)
        ordinal.isHidden = true
        artwork.isHidden = true

        configure(add, image: Symbols.add, help: "Add to a playlist", action: #selector(addEpisode))
        configure(play, image: Symbols.play, help: "Play now", action: #selector(playEpisode))
        container.podcastButton.target = self
        container.podcastButton.action = #selector(openPodcastAction)
        for view in [ordinal, artwork, container, playback, downloaded, add, play] { addSubview(view) }
    }

    override func prepareForReuse() {
        super.prepareForReuse()
        artwork.reset()
    }

    // NSTableView provides the cell size. Lay out the fixed accessories once per
    // resize without building and solving a stack of constraints for every row.
    override func layout() {
        super.layout()
        let rtl = userInterfaceLayoutDirection == .rightToLeft
        var trailing = max(0, bounds.width - 4)
        func place(_ view: NSView, x: CGFloat, width: CGFloat, height: CGFloat) {
            view.frame = NSRect(x: rtl ? bounds.width - x - width : x,
                                y: floor((bounds.height - height) / 2), width: width, height: height)
        }
        func accessory(_ view: NSView, size: NSSize) {
            let width = min(trailing, ceil(size.width))
            trailing -= width
            place(view, x: trailing, width: width, height: ceil(size.height))
            trailing = max(0, trailing - 8)
        }
        let buttonSize = NSSize(width: 28, height: 28)
        if !play.isHidden { accessory(play, size: buttonSize) }
        if !add.isHidden { accessory(add, size: buttonSize) }
        if !downloaded.isHidden { accessory(downloaded, size: downloaded.intrinsicContentSize) }
        if !playback.isHidden { accessory(playback, size: playback.intrinsicContentSize) }
        var leading: CGFloat = 0
        if !ordinal.isHidden {
            let size = ordinal.intrinsicContentSize
            let width = min(trailing, ceil(size.width))
            place(ordinal, x: leading, width: width, height: ceil(size.height))
            leading = min(trailing, leading + width + 8)
        }
        if !artwork.isHidden {
            let size = NativeEpisodeArtworkView.size
            let width = min(max(0, trailing - leading), size)
            place(artwork, x: leading, width: width, height: size)
            leading = min(trailing, leading + width + 8)
        }
        place(textContainer, x: leading, width: max(0, trailing - leading), height: bounds.height)
    }

    required init?(coder: NSCoder) { nil }

    private func configure(_ button: NSButton, image: NSImage?, help: String, action: Selector) {
        button.image = image
        button.imagePosition = .imageOnly
        button.isBordered = false
        button.toolTip = help
        button.target = self
        button.action = action
    }

    private func namePlay() {
        let title = lastTitleForActions, keepsOrder = lastInPlaylistForActions && playlistPlay == .keep
        play.setAccessibilityLabel(keepsOrder ? "Play from Here: \(title)"
            : lastPodcastPageForActions ? "Play \(title) now" : "Play Now: \(title)")
        let tip = keepsOrder ? "Play from here" : "Play now"
        if play.toolTip != tip { play.toolTip = tip }
    }

    func present(_ row: any NativeEpisodeRow, podcast name: String, podcastPage: Bool, inPlaylist: Bool,
                 timeline: Bool = false, artworkTitle: String? = nil,
                 showsPlaybackMark: Bool, selected: Bool, isDownloaded: ((String) -> Bool)?) {
        let titleText = row.title
        present(titleText)
        if rowHovered && label.toolTip != titleText { label.toolTip = titleText }
        if lastPodcast != name {
            lastPodcast = name
            podcast.stringValue = name
            podcast.setAccessibilityIdentifier(name)
            textContainer.needsLayout = true
        }
        podcastClickable = !podcastPage && !timeline && !name.isEmpty
        updatePodcastButtonMode()
        let number = row.ordinal
        if lastOrdinal != number {
            needsLayout = true
            lastOrdinal = number
            if let number {
                ordinal.stringValue = Presentation.ordinal(number)
                if ordinal.isHidden { ordinal.isHidden = false }
            } else if !ordinal.isHidden {
                ordinal.isHidden = true
            }
        }
        let showArtwork = !podcastPage && !timeline
        if artwork.isHidden == showArtwork {
            artwork.isHidden = !showArtwork
            needsLayout = true
        }
        if showArtwork {
            artwork.present(url: row.artworkURL, title: artworkTitle ?? name)
        } else {
            artwork.reset()
        }
        textContainer.showsCurrentEntry = row.isCursor
        if isRewindAction || lastTitleForActions != titleText || lastInPlaylistForActions != inPlaylist || lastPodcastPageForActions != podcastPage {
            isRewindAction = false
            lastTitleForActions = titleText
            lastInPlaylistForActions = inPlaylist
            lastPodcastPageForActions = podcastPage
            add.setAccessibilityLabel("Add \(titleText) to a Playlist")
            if play.image !== Symbols.play { play.image = Symbols.play }
            play.setAccessibilityIdentifier(nil)
            namePlay()
        }
        liveEpisodeID = row.id
        liveBadge = row.badge
        liveIsDownloaded = isDownloaded
        if self.showsPlaybackMark != showsPlaybackMark {
            self.showsPlaybackMark = showsPlaybackMark
        } else {
            bindLiveObservation()
        }
        rowSelected = selected
        updateInk()
    }

    private func bindLiveObservation() {
        guard let badge = liveBadge else {
            stopObservation()
            return
        }
        let id = liveEpisodeID
        let isDownloaded = liveIsDownloaded
        let observeMark = showsPlaybackMark && badge.isLive
        let observeDownload = isDownloaded != nil
        if observeMark || observeDownload {
            let read: @MainActor () -> Live = { [showsPlaybackMark] in
                Live(mark: showsPlaybackMark ? badge.mark : nil, downloaded: isDownloaded?(id) == true)
            }
            observe(read) { cell, value in
                (cell as? NativeEpisodeTitleCell)?.presentLive(value)
            }
        } else {
            stopObservation()
            presentLive(Live(mark: showsPlaybackMark ? badge.mark : nil, downloaded: false))
        }
    }

    func presentRewind(_ title: String) {
        isRewindAction = true
        if play.image !== Symbols.rewind { play.image = Symbols.rewind }
        play.setAccessibilityIdentifier("timeline.rewind")
        play.setAccessibilityLabel(title)
        let tip = "Preview rewinding this playlist to this moment"
        if play.toolTip != tip { play.toolTip = tip }
    }

    func setActions(visible: Bool, enabled: Bool, showBorders: Bool, inPlaylist: Bool) {
        let hideAdd = !visible || inPlaylist
        if add.isHidden != hideAdd { add.isHidden = hideAdd; needsLayout = true }
        let hidePlay = !visible
        if play.isHidden != hidePlay { play.isHidden = hidePlay; needsLayout = true }
        if add.isEnabled != enabled { add.isEnabled = enabled }
        if play.isEnabled != enabled { play.isEnabled = enabled }
        textContainer.podcastButton.showBorder = showBorders
        if add.showBorder != showBorders { add.showBorder = showBorders }
        if play.showBorder != showBorders { play.showBorder = showBorders }
    }

    private func presentLive(_ value: Live) {
        let previous = live
        guard previous != value else { return }
        live = value
        if previous.downloaded != value.downloaded { downloaded.isHidden = !value.downloaded; needsLayout = true }
        if previous.mark != value.mark { updatePlaybackMark() }
    }

    private func updatePlaybackMark() {
        let mark = showsPlaybackMark ? live.mark : nil
        guard mark != lastDisplayedMark else { return }
        needsLayout = true
        lastDisplayedMark = mark
        let hide = mark == nil
        if playback.isHidden != hide { playback.isHidden = hide }
        playback.image = switch mark {
        case .played: Symbols.played
        case .inProgress: Symbols.inProgress
        case nil: nil
        }
        playback.setAccessibilityValue(mark?.rawValue)
        playback.toolTip = mark?.rawValue
    }

    override var backgroundStyle: NSView.BackgroundStyle { didSet { if oldValue != backgroundStyle { updateInk() } } }

    private func updatePodcastButtonMode() {
        let enabled = podcastClickable && openPodcast != nil
        textContainer.usesPodcastButton = enabled
        if enabled {
            let emphasized = lastInk?.emphasized == true
            let selected = lastInk?.selected == true
            let primary: NSColor = emphasized ? .alternateSelectedControlTextColor : .labelColor
            let secondary = selected || emphasized ? primary : Self.secondaryInk
            let accent = emphasized ? primary : Self.rowAccent
            textContainer.podcastButton.configure(
                text: lastPodcast,
                font: podcast.font ?? NSFont.systemFont(ofSize: NSFont.smallSystemFontSize),
                color: secondary,
                hoverColor: accent
            )
        }
    }

    private func updateInk() {
        let next = InkState(emphasized: backgroundStyle == .emphasized, selected: rowSelected, hovered: rowHovered)
        guard next != lastInk else { return }
        lastInk = next
        let emphasized = next.emphasized
        let primary: NSColor = emphasized ? .alternateSelectedControlTextColor : .labelColor
        let secondary = next.selected || emphasized ? primary : Self.secondaryInk
        let accent = emphasized ? primary : Self.rowAccent
        label.textColor = primary
        ordinal.textColor = secondary
        podcast.textColor = secondary
        if textContainer.usesPodcastButton {
            textContainer.podcastButton.configure(
                text: lastPodcast,
                font: podcast.font ?? NSFont.systemFont(ofSize: NSFont.smallSystemFontSize),
                color: secondary,
                hoverColor: accent
            )
        }
        playback.contentTintColor = secondary
        downloaded.contentTintColor = primary
        textContainer.setAccentColor(accent)
        let actionTint = next.selected || next.hovered ? accent : secondary
        add.contentTintColor = actionTint
        play.contentTintColor = actionTint
    }

    private static let secondaryInk = NSColor(.podListReadableSecondary)

    private struct RowAccentCacheKey: Equatable {
        let appearance: NSAppearance.Name?
        let accentRed: CGFloat
        let accentGreen: CGFloat
        let accentBlue: CGFloat
        let accentAlpha: CGFloat
        let hasCustomAppleAccent: Bool
    }

    private static let rowAccentCache = Mutex<[NSAppearance.Name: (key: RowAccentCacheKey, color: NSColor)]>([:])

    private static let rowAccent = NSColor(name: "PodList Row Accent") { appearance in
        var ink = NSColor.labelColor
        appearance.performAsCurrentDrawingAppearance {
            let name = appearance.bestMatch(from: [.accessibilityHighContrastDarkAqua, .accessibilityHighContrastAqua, .darkAqua, .aqua]) ?? .aqua
            let systemColor = NSColor.controlAccentColor.usingColorSpace(.sRGB) ?? .labelColor
            var r: CGFloat = 0, g: CGFloat = 0, b: CGFloat = 0, a: CGFloat = 0
            systemColor.getRed(&r, green: &g, blue: &b, alpha: &a)
            let hasCustomAppleAccent = UserDefaults.standard.object(forKey: "AppleAccentColor") != nil
            let key = RowAccentCacheKey(appearance: name, accentRed: r, accentGreen: g, accentBlue: b, accentAlpha: a, hasCustomAppleAccent: hasCustomAppleAccent)
            if let cached = rowAccentCache.withLock({ $0[name] }), cached.key == key {
                ink = cached.color
                return
            }
            let environment = EnvironmentValues()
            let systemAccent = Color(nsColor: systemColor).resolve(in: environment)
            let usesBrand = MacAccentContrast.isBrandSelection(systemAccent) && !hasCustomAppleAccent
            let accent = usesBrand ? MacBrandPalette.color(for: name) : systemColor
            let surfaces: [NSColor] = [.windowBackgroundColor, .underPageBackgroundColor, .unemphasizedSelectedContentBackgroundColor]
            if !MacAccentContrast.needsPrimary(Color(nsColor: accent).resolve(in: environment),
                    on: surfaces.compactMap { $0.usingColorSpace(.sRGB).map { Color(nsColor: $0).resolve(in: environment) } }) {
                ink = accent
            }
            rowAccentCache.withLock { $0[name] = (key, ink) }
        }
        return ink
    }

    @objc private func addEpisode() { perform?(.add) }
    @objc private func playEpisode() { perform?(.play) }
    @objc private func openPodcastAction() { openPodcast?() }
}

final class NativeEpisodeArtworkView: NSView {
    static let size: CGFloat = 28
    private static let cornerRadius: CGFloat = 4
    private static let brandColor = NSColor(.podListBrand)
    private static let initialsFont = NSFont.systemFont(ofSize: size * 0.34, weight: .medium)

    private(set) var image: NSImage?
    private(set) var requestedURL: URL?
    private var attemptedURL: URL?
    private(set) var initials = ""
    private var loadTask: Task<Void, Never>?

    init() {
        super.init(frame: NSRect(x: 0, y: 0, width: Self.size, height: Self.size))
        wantsLayer = true
        layer?.cornerRadius = Self.cornerRadius
        layer?.masksToBounds = true
        setAccessibilityElement(false)
    }

    required init?(coder: NSCoder) { nil }

    isolated deinit {
        loadTask?.cancel()
    }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        if window == nil {
            cancelLoad()
        } else {
            startLoadIfNeeded()
        }
    }

    func present(url: URL?, title: String) {
        let validURL = url.flatMap { ArtworkView.canLoad($0) ? $0 : nil }
        let nextInitials = Presentation.initials(title)
        let initialsChanged = initials != nextInitials
        if initialsChanged { initials = nextInitials }
        if requestedURL != validURL {
            cancelLoad()
            requestedURL = validURL
            attemptedURL = nil
            if let validURL, let cached = ArtworkImages.shared.cachedImage(validURL, size: .standard) {
                image = cached
                attemptedURL = validURL
                needsDisplay = true
            } else {
                if image != nil || initialsChanged {
                    image = nil
                    needsDisplay = true
                }
                startLoadIfNeeded()
            }
        } else if image == nil, let validURL, let cached = ArtworkImages.shared.cachedImage(validURL, size: .standard) {
            cancelLoad()
            image = cached
            attemptedURL = validURL
            needsDisplay = true
        } else {
            if image == nil && initialsChanged { needsDisplay = true }
            startLoadIfNeeded()
        }
    }

    func reset() {
        cancelLoad()
        requestedURL = nil
        attemptedURL = nil
        let hadContent = image != nil || !initials.isEmpty
        image = nil
        initials = ""
        if hadContent { needsDisplay = true }
    }

    private func cancelLoad() {
        loadTask?.cancel()
        loadTask = nil
    }

    private func startLoadIfNeeded() {
        guard !isHidden, window != nil, image == nil, loadTask == nil,
              let url = requestedURL, attemptedURL != url else { return }
        if let cached = ArtworkImages.shared.cachedImage(url, size: .standard) {
            image = cached
            attemptedURL = url
            needsDisplay = true
            return
        }
        loadTask = Task { [weak self] in
            let loaded = await ArtworkImages.shared.image(url, size: .standard)
            guard let self, !Task.isCancelled, self.requestedURL == url else { return }
            self.loadTask = nil
            self.attemptedURL = url
            if let loaded {
                self.image = loaded
                self.needsDisplay = true
            }
        }
    }

    override func draw(_ dirtyRect: NSRect) {
        let bounds = self.bounds
        guard bounds.width > 0, bounds.height > 0 else { return }
        NSGraphicsContext.saveGraphicsState()
        defer { NSGraphicsContext.restoreGraphicsState() }
        NSBezierPath(roundedRect: bounds, xRadius: Self.cornerRadius, yRadius: Self.cornerRadius).addClip()
        if let image {
            let size = image.size
            if size.width > 0, size.height > 0 {
                let scale = max(bounds.width / size.width, bounds.height / size.height)
                let drawSize = NSSize(width: size.width * scale, height: size.height * scale)
                let drawRect = NSRect(
                    x: (bounds.width - drawSize.width) / 2,
                    y: (bounds.height - drawSize.height) / 2,
                    width: drawSize.width,
                    height: drawSize.height
                )
                image.draw(in: drawRect, from: .zero, operation: .sourceOver, fraction: 1)
                return
            }
        }
        NSColor.windowBackgroundColor.setFill()
        bounds.fill()
        Self.brandColor.withAlphaComponent(0.12).setFill()
        bounds.fill()
        if !initials.isEmpty {
            let attributes: [NSAttributedString.Key: Any] = [
                .font: Self.initialsFont,
                .foregroundColor: Self.brandColor
            ]
            let text = initials as NSString
            let textSize = text.size(withAttributes: attributes)
            let point = NSPoint(
                x: floor((bounds.width - textSize.width) / 2),
                y: floor((bounds.height - textSize.height) / 2)
            )
            text.draw(at: point, withAttributes: attributes)
        }
    }
}

private final class NativeEpisodeActionButton: NSButton {
    var showBorder = false { didSet { if oldValue != showBorder { needsDisplay = true } } }

    override func menu(for event: NSEvent) -> NSMenu? {
        episodeTable?.menu(for: event)
    }

    override func rightMouseDown(with event: NSEvent) {
        if let episodeTable { episodeTable.rightMouseDown(with: event) }
        else { super.rightMouseDown(with: event) }
    }

    override func draw(_ dirtyRect: NSRect) {
        super.draw(dirtyRect)
        if showBorder {
            let outline = NSBezierPath(roundedRect: bounds.insetBy(dx: 0.5, dy: 0.5), xRadius: 6, yRadius: 6)
            outline.lineWidth = 1
            (contentTintColor ?? .labelColor).withAlphaComponent(0.55).setStroke()
            outline.stroke()
        }
    }
}

private extension NSView {
    var episodeTable: NativeEpisodeNSTableView? {
        enclosingScrollView?.documentView as? NativeEpisodeNSTableView
    }
}
#endif

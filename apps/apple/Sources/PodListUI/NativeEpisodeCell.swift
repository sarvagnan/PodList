#if os(macOS)
import AppKit
import Observation
import SwiftUI

/// AppKit owns the selection background and the cell's accessibility role.
final class NativeEpisodeRowView: NSTableRowView {
    private var hoverArea: NSTrackingArea?
    override var isSelected: Bool { didSet { titleCell?.rowSelected = isSelected } }

    private var titleCell: NativeEpisodeTitleCell? {
        numberOfColumns > 0 ? view(atColumn: 0) as? NativeEpisodeTitleCell : nil
    }

    override func updateTrackingAreas() {
        super.updateTrackingAreas()
        if let hoverArea { removeTrackingArea(hoverArea) }
        let area = NSTrackingArea(rect: .zero, options: [.mouseEnteredAndExited, .inVisibleRect, .activeInKeyWindow],
                                  owner: self, userInfo: nil)
        addTrackingArea(area)
        hoverArea = area
        titleCell?.rowHovered = window.map {
            $0.isKeyWindow && visibleRect.contains(convert($0.mouseLocationOutsideOfEventStream, from: nil))
        } ?? false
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
    private var startObservation: (() -> Task<Void, Never>)?
    private var observation: Task<Void, Never>?

    init(column: NativeEpisodeColumn, wraps: Bool = false) {
        super.init(frame: .zero)
        identifier = column.identifier
        textField = label
        label.lineBreakMode = wraps ? .byWordWrapping : .byTruncatingTail
        label.maximumNumberOfLines = wraps ? 2 : 1
        if column == .length {
            label.font = .monospacedDigitSystemFont(ofSize: NSFont.systemFontSize, weight: .regular)
        }
        if column != .episode {
            addSubview(label)
            label.translatesAutoresizingMaskIntoConstraints = false
            NSLayoutConstraint.activate([
                label.leadingAnchor.constraint(equalTo: leadingAnchor),
                label.trailingAnchor.constraint(equalTo: trailingAnchor),
                label.centerYAnchor.constraint(equalTo: centerYAnchor)
            ])
        }
    }

    required init?(coder: NSCoder) { nil }

    isolated deinit { observation?.cancel() }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        restartObservation()
    }

    func present(_ text: String) {
        if label.stringValue != text {
            label.stringValue = text
            label.setAccessibilityIdentifier(text)
        }
    }

    func observeBadge(_ badge: EpisodeBadge) {
        present(badge.text)
        let read: @MainActor () -> String = { badge.text }
        observe(badge.position == nil ? nil : read) { cell, text in cell.present(text) }
    }

    /// Only attached cells watch live values. Recycling a cell cancels its old
    /// observation even if that Episode's playback or download never changes.
    func observe<Value: Sendable>(_ read: (@MainActor () -> Value)?,
                                  update: @escaping @MainActor (NativeEpisodeCell, Value) -> Void) {
        startObservation = read.map { read in
            { [weak self] in
                Task { @MainActor [weak self] in
                    for await value in Observations(read) {
                        guard !Task.isCancelled else { break }
                        if let self { update(self, value) }
                    }
                }
            }
        }
        restartObservation()
    }

    private func restartObservation() {
        observation?.cancel()
        observation = window == nil ? nil : startObservation?()
    }

    // Static labels must allow normal row selection, drags, and double-click.
    override func hitTest(_ point: NSPoint) -> NSView? {
        super.hitTest(point) as? NSButton
    }
}

final class NativeEpisodeTitleCell: NativeEpisodeCell {
    private struct Live: Sendable {
        var mark: EpisodePlaybackMark?
        var downloaded: Bool
    }

    private let ordinal = NSTextField(labelWithString: "")
    private let podcast = NSTextField(labelWithString: "")
    private let currentEntry = NSTextField(labelWithString: "Current Entry")
    private let currentEntryIcon = NSImageView()
    private let currentEntryGroup = NSStackView()
    private let playback = NSImageView()
    private let downloaded = NSImageView()
    private let add = NativeEpisodeActionButton()
    private let play = NativeEpisodeActionButton()
    private var live = Live(mark: nil, downloaded: false)
    var perform: ((NativeEpisodeTable.RowAction) -> Void)?
    var showsPlaybackMark = false { didSet { if oldValue != showsPlaybackMark { updatePlaybackMark() } } }
    var rowSelected = false { didSet { if oldValue != rowSelected { updateInk() } } }
    var rowHovered = false { didSet { if oldValue != rowHovered { updateInk() } } }

    init() {
        super.init(column: .episode)
        let caption = NSFont.systemFont(ofSize: NSFont.smallSystemFontSize)
        podcast.font = caption
        podcast.lineBreakMode = .byTruncatingTail
        podcast.maximumNumberOfLines = 1
        currentEntry.font = caption
        currentEntryIcon.image = NSImage(systemSymbolName: "play.circle.fill", accessibilityDescription: nil)
        currentEntryIcon.setAccessibilityElement(false)
        downloaded.image = NSImage(systemSymbolName: "arrow.down.circle.fill", accessibilityDescription: "Downloaded")
        downloaded.setAccessibilityLabel("Downloaded")
        downloaded.isHidden = true
        playback.setAccessibilityLabel("Playback State")
        playback.isHidden = true
        ordinal.font = .monospacedDigitSystemFont(ofSize: NSFont.systemFontSize, weight: .regular)

        currentEntryGroup.addArrangedSubview(currentEntryIcon)
        currentEntryGroup.addArrangedSubview(currentEntry)
        currentEntryGroup.spacing = 4
        currentEntryGroup.setContentCompressionResistancePriority(.required, for: .horizontal)
        let subtitle = NSStackView(views: [podcast, currentEntryGroup])
        subtitle.spacing = 6
        subtitle.alignment = .centerY
        subtitle.distribution = .fill
        subtitle.setHuggingPriority(.defaultLow, for: .horizontal)

        let title = NSStackView(views: [label, subtitle])
        title.orientation = .vertical
        title.alignment = .leading
        title.spacing = 2
        label.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        podcast.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        title.setHuggingPriority(.defaultLow, for: .horizontal)
        NSLayoutConstraint.activate([
            label.trailingAnchor.constraint(lessThanOrEqualTo: title.trailingAnchor),
            subtitle.trailingAnchor.constraint(lessThanOrEqualTo: title.trailingAnchor)
        ])

        configure(add, symbol: "text.line.last.and.arrowtriangle.forward", help: "Add to a playlist", action: #selector(addEpisode))
        configure(play, symbol: "play.fill", help: "Play now", action: #selector(playEpisode))
        let row = NSStackView(views: [ordinal, title, playback, downloaded, add, play])
        row.spacing = 8
        row.alignment = .centerY
        row.distribution = .fill
        row.setHuggingPriority(.defaultLow, for: .horizontal)
        addSubview(row)
        row.translatesAutoresizingMaskIntoConstraints = false
        NSLayoutConstraint.activate([
            row.leadingAnchor.constraint(equalTo: leadingAnchor),
            // Keep the row buttons clear of the column edge and the next column.
            row.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -4),
            row.centerYAnchor.constraint(equalTo: centerYAnchor)
        ])
    }

    required init?(coder: NSCoder) { nil }

    private func configure(_ button: NSButton, symbol: String, help: String, action: Selector) {
        button.image = NSImage(systemSymbolName: symbol, accessibilityDescription: nil)
        button.imagePosition = .imageOnly
        button.isBordered = false
        button.toolTip = help
        button.target = self
        button.action = action
        button.widthAnchor.constraint(equalToConstant: 28).isActive = true
        button.heightAnchor.constraint(equalToConstant: 28).isActive = true
    }

    func present(_ row: any NativeEpisodeRow, podcast name: String, podcastPage: Bool, inPlaylist: Bool,
                 showsPlaybackMark: Bool, isDownloaded: ((String) -> Bool)?) {
        present(row.title)
        label.toolTip = row.title
        podcast.stringValue = name
        podcast.setAccessibilityIdentifier(name)
        if let number = row.ordinal { ordinal.stringValue = number.formatted() }
        ordinal.isHidden = row.ordinal == nil
        // Hide the arranged stack as a unit, so it takes no space in other rows.
        currentEntryGroup.isHidden = !row.isCursor
        add.setAccessibilityLabel("Add \(row.title) to a Playlist")
        let playLabel = inPlaylist ? "Play from Here: \(row.title)"
            : podcastPage ? "Play \(row.title) now" : "Play Now: \(row.title)"
        play.image = NSImage(systemSymbolName: "play.fill", accessibilityDescription: nil)
        play.setAccessibilityIdentifier(nil)
        play.setAccessibilityLabel(playLabel)
        play.toolTip = inPlaylist ? "Play from here" : "Play now"
        self.showsPlaybackMark = showsPlaybackMark

        let id = row.id
        let badge = row.badge
        let read: @MainActor () -> Live = { Live(mark: badge.mark, downloaded: isDownloaded?(id) == true) }
        presentLive(read())
        observe(badge.position != nil || isDownloaded != nil ? read : nil) { cell, value in
            (cell as? NativeEpisodeTitleCell)?.presentLive(value)
        }
        updateInk()
    }

    func presentRewind(_ title: String) {
        play.image = NSImage(systemSymbolName: "clock.arrow.circlepath", accessibilityDescription: nil)
        play.setAccessibilityIdentifier("timeline.rewind")
        play.setAccessibilityLabel(title)
        play.toolTip = "Preview rewinding this playlist to this moment"
    }

    func setActions(visible: Bool, enabled: Bool, showBorders: Bool, inPlaylist: Bool) {
        add.isHidden = !visible || inPlaylist
        play.isHidden = !visible
        add.isEnabled = enabled
        play.isEnabled = enabled
        add.showBorder = showBorders
        play.showBorder = showBorders
    }

    private func presentLive(_ value: Live) {
        let previous = live
        live = value
        if previous.downloaded != value.downloaded { downloaded.isHidden = !value.downloaded }
        if previous.mark != value.mark { updatePlaybackMark() }
    }

    private func updatePlaybackMark() {
        let mark = showsPlaybackMark ? live.mark : nil
        playback.isHidden = mark == nil
        playback.image = mark.flatMap { NSImage(systemSymbolName: $0.symbol, accessibilityDescription: nil) }
        playback.setAccessibilityValue(mark?.rawValue)
        playback.toolTip = mark?.rawValue
    }

    override var backgroundStyle: NSView.BackgroundStyle { didSet { updateInk() } }

    private func updateInk() {
        let emphasized = backgroundStyle == .emphasized
        let primary: NSColor = emphasized ? .alternateSelectedControlTextColor : .labelColor
        let secondary = rowSelected || emphasized ? primary : Self.secondaryInk
        let accent = emphasized ? primary : Self.rowAccent
        label.textColor = primary
        ordinal.textColor = secondary
        podcast.textColor = secondary
        playback.contentTintColor = secondary
        downloaded.contentTintColor = primary
        currentEntry.textColor = accent
        currentEntryIcon.contentTintColor = accent
        add.contentTintColor = rowSelected || rowHovered ? accent : secondary
        play.contentTintColor = add.contentTintColor
    }

    private static let secondaryInk = NSColor(.podListReadableSecondary)

    private static let rowAccent = NSColor(name: "PodList Row Accent") { appearance in
        var ink = NSColor.labelColor
        appearance.performAsCurrentDrawingAppearance {
            let systemColor = NSColor.controlAccentColor.usingColorSpace(.sRGB) ?? .labelColor
            let systemAccent = Color(nsColor: systemColor).resolve(in: EnvironmentValues())
            let usesBrand = MacAccentContrast.isBrandSelection(systemAccent)
                && UserDefaults.standard.object(forKey: "AppleAccentColor") == nil
            let name = appearance.bestMatch(from: [.accessibilityHighContrastDarkAqua, .accessibilityHighContrastAqua, .darkAqua, .aqua])
            let accent = usesBrand ? MacBrandPalette.color(for: name) : systemColor
            let surfaces: [NSColor] = [.windowBackgroundColor, .underPageBackgroundColor, .unemphasizedSelectedContentBackgroundColor]
            let environment = EnvironmentValues()
            if !MacAccentContrast.needsPrimary(Color(nsColor: accent).resolve(in: environment),
                    on: surfaces.compactMap { $0.usingColorSpace(.sRGB).map { Color(nsColor: $0).resolve(in: environment) } }) {
                ink = accent
            }
        }
        return ink
    }

    @objc private func addEpisode() { perform?(.add) }
    @objc private func playEpisode() { perform?(.play) }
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

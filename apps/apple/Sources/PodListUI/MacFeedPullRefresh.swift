#if os(macOS)
import AppKit

/// Observe the actual List/Table scroller without intercepting any of its input.
@MainActor final class MacFeedPullRefresh {
    private weak var scroll: NSScrollView?
    private weak var listViewport: NSView?
    private weak var app: ApplicationModel?
    private var originalElasticity: NSScrollView.Elasticity?
    private var monitor: Any?
    private var gesture = FeedPullGesture()
    private var restingY: CGFloat = 0
    private var indicatorOrigin: NSPoint = .zero
    private var shown: FeedPullGesture.Indicator?
    private var indicator: NSImageView?
    private static let topTolerance: CGFloat = 1
    private static let indicatorSize: CGFloat = 16
    private static let indicatorInset: CGFloat = 6

    func attach(to scroll: NSScrollView, app: ApplicationModel, listViewport: NSView?) {
        guard self.app !== app || self.scroll !== scroll || self.listViewport !== listViewport else { return }
        detach()
        self.app = app
        self.scroll = scroll
        self.listViewport = listViewport
        originalElasticity = scroll.verticalScrollElasticity
        // Keep native bounce available even when the list fits in its viewport.
        scroll.verticalScrollElasticity = .allowed
        monitor = NSEvent.addLocalMonitorForEvents(matching: .scrollWheel) { [weak self] event in
            self?.handle(event)
            return event
        }
    }

    func detach() {
        gesture.handle(.cancelled)
        show(nil)
        if let monitor { NSEvent.removeMonitor(monitor) }
        indicator?.removeFromSuperview()
        indicator = nil
        if let originalElasticity { scroll?.verticalScrollElasticity = originalElasticity }
        self.originalElasticity = nil
        monitor = nil
        scroll = nil
        listViewport = nil
        app = nil
    }

    isolated deinit { detach() }

    func boundsChanged() {
        guard gesture.isTracking, let scroll else { return }
        show(gesture.indicator(at: restingY - scroll.contentView.bounds.minY))
    }

    private func handle(_ event: NSEvent) {
        let phase = event.phase
        guard phase == .began || gesture.isTracking, let scroll, let app,
              let window = scroll.window, event.windowNumber == window.windowNumber else { return }
        if event.momentumPhase != [] {
            gesture.handle(.momentum)
        } else {
            switch phase {
            case .began:
                begin(event, in: scroll, window: window, app: app)
            case .changed:
                gesture.handle(.changed(x: event.scrollingDeltaX, y: event.scrollingDeltaY))
            case .ended:
                // Read before AppKit receives the release and starts the spring-back.
                let distance = restingY - scroll.contentView.bounds.minY
                if gesture.handle(.ended(distance: distance, available: app.canRefreshFeeds)) {
                    app.feedRefreshAction(.all)?()
                }
            case .cancelled:
                gesture.handle(.cancelled)
            case []:
                gesture.handle(.unphased)
            default:
                break
            }
        }
        if !gesture.isTracking { show(nil) }
    }

    private func begin(_ event: NSEvent, in scroll: NSScrollView, window: NSWindow, app: ApplicationModel) {
        gesture.handle(.cancelled)
        show(nil)
        let clip = scroll.contentView
        guard clip.isFlipped, let document = scroll.documentView, window.attachedSheet == nil else { return }
        // Ask AppKit where the scroll rests. It includes the effective toolbar
        // inset and the native table's separate floating header.
        var proposed = clip.bounds
        proposed.origin.y = clip.documentRect.minY - proposed.height - scroll.contentInsets.top - 1
        let top = clip.constrainBoundsRect(proposed).minY
        let location = event.locationInWindow
        guard abs(clip.bounds.minY - top) <= Self.topTolerance, app.canRefreshFeeds,
              window.contentLayoutRect.contains(location),
              let content = window.contentView,
              var hit = content.hitTest(content.superview?.convert(location, from: nil) ?? location)
        else { return }
        // SwiftUI Lists are found by a background probe. Keep the pull inside
        // that List's viewport even while its native view hierarchy is changing.
        if let listViewport, !listViewport.bounds.contains(listViewport.convert(location, from: nil)) { return }
        // The innermost scroller under the pointer owns this gesture.
        while !(hit is NSScrollView), let parent = hit.superview { hit = parent }
        guard hit === scroll else { return }
        restingY = top
        let leading = clip.convert(NSPoint(x: clip.bounds.midX, y: document.frame.minY), to: scroll)
        let size = Self.indicatorSize
        let inset = Self.indicatorInset
        indicatorOrigin = NSPoint(x: leading.x - size / 2, y: leading.y + (scroll.isFlipped ? inset : -inset - size))
        gesture.handle(.began(atTop: true, available: true))
        gesture.handle(.changed(x: event.scrollingDeltaX, y: event.scrollingDeltaY))
    }

    private func show(_ next: FeedPullGesture.Indicator?) {
        guard next != shown else { return }
        shown = next
        guard let next, let scroll else { indicator?.isHidden = true; return }
        let indicator = self.indicator ?? makeIndicator(in: scroll)
        if indicator.isHidden {
            let size = Self.indicatorSize
            indicator.frame = NSRect(origin: indicatorOrigin, size: NSSize(width: size, height: size))
        }
        indicator.image = next == .ready ? Self.readyImage : Self.pullImage
        indicator.contentTintColor = next == .ready ? .controlAccentColor : .secondaryLabelColor
        // The stationary symbol changes instantly for Reduce Motion.
        indicator.isHidden = false
    }

    private func makeIndicator(in scroll: NSScrollView) -> NSImageView {
        let view = IndicatorView(frame: .zero)
        view.setAccessibilityElement(false)
        view.imageScaling = .scaleProportionallyDown
        view.isHidden = true
        scroll.addSubview(view, positioned: .above, relativeTo: nil)
        indicator = view
        return view
    }

    private static let pullImage = NSImage(systemSymbolName: "arrow.down", accessibilityDescription: nil)
    private static let readyImage = NSImage(systemSymbolName: "arrow.clockwise", accessibilityDescription: nil)

    private final class IndicatorView: NSImageView {
        override func hitTest(_ point: NSPoint) -> NSView? { nil }
    }
}
#endif

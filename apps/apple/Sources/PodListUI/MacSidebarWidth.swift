#if os(macOS)
import AppKit
import SwiftUI

/// Configures the native sidebar from the Library detail background without
/// adding another sizing constraint to the split view.
/// Only a drag starting on the sidebar divider records a width; layout, window resizing
/// and showing/hiding panes must not overwrite the user's saved preference.
struct MacSidebarWidth: NSViewRepresentable {
    let changed: (Double) -> Void

    func makeNSView(context: Context) -> Probe { Probe() }
    func updateNSView(_ view: Probe, context: Context) {
        view.recorder.changed = changed
        view.scheduleAttachment()
    }
    static func dismantleNSView(_ view: Probe, coordinator: ()) { view.stopObserving() }

    final class Probe: NSView {
        let recorder = SidebarWidthRecorder()
        private weak var splitView: NSSplitView?
        private weak var sidebarItem: NSSplitViewItem?
        private var observation: NSObjectProtocol?
        private var eventMonitor: Any?
        private var trackingDivider = false
        private var scheduled = false

        override func hitTest(_ point: NSPoint) -> NSView? { nil }
        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            if window == nil { stopObserving() } else { scheduleAttachment() }
        }
        override func layout() { super.layout(); scheduleAttachment() }

        func scheduleAttachment() {
            guard !scheduled else { return }
            scheduled = true
            DispatchQueue.main.async { [weak self] in
                guard let self else { return }
                self.scheduled = false
                self.attach()
            }
        }

        private func attach() {
            guard window != nil else { return }
            var parent = superview
            while let view = parent {
                if let split = view as? NSSplitView, split.isVertical,
                   let sidebar = (split.delegate as? NSSplitViewController)?.splitViewItems.first,
                   sidebar.behavior == .sidebar {
                    if sidebar.collapseBehavior != .useConstraints {
                        // Make room inside the Library so revealing the sidebar preserves a system tile.
                        sidebar.collapseBehavior = .useConstraints
                    }
                    guard split !== splitView || sidebar !== sidebarItem else { return }
                    stopObserving()
                    splitView = split
                    sidebarItem = sidebar
                    observation = NotificationCenter.default.addObserver(
                        forName: NSSplitView.didResizeSubviewsNotification, object: split, queue: .main
                    ) { [weak self] _ in
                        MainActor.assumeIsolated {
                            guard let self, self.trackingDivider, NSEvent.pressedMouseButtons & 1 != 0 else { return }
                            self.capture()
                        }
                    }
                    eventMonitor = NSEvent.addLocalMonitorForEvents(matching: [.leftMouseDown, .leftMouseUp]) { [weak self] event in
                        MainActor.assumeIsolated { self?.handle(event) }
                        return event
                    }
                    return
                }
                parent = view.superview
            }
        }

        private func handle(_ event: NSEvent) {
            guard let splitView, event.window === window else { return }
            if event.type == .leftMouseDown {
                guard let leading = sidebarPane?.frame else { trackingDivider = false; return }
                let divider = NSRect(x: leading.maxX, y: splitView.bounds.minY,
                                     width: splitView.dividerThickness, height: splitView.bounds.height)
                trackingDivider = divider.insetBy(dx: -4, dy: 0).contains(splitView.convert(event.locationInWindow, from: nil))
            } else {
                trackingDivider = false
            }
        }

        private var sidebarPane: NSView? {
            guard let sidebarItem, !sidebarItem.isCollapsed, sidebarItem.viewController.isViewLoaded else { return nil }
            let sidebarView = sidebarItem.viewController.view
            return splitView?.arrangedSubviews.first { sidebarView.isDescendant(of: $0) }
        }

        private func capture() {
            guard let sidebarPane, window?.inLiveResize == false else { return }
            recorder.record(Double(sidebarPane.frame.width))
        }

        func stopObserving() {
            if let observation { NotificationCenter.default.removeObserver(observation) }
            if let eventMonitor { NSEvent.removeMonitor(eventMonitor) }
            observation = nil; eventMonitor = nil; splitView = nil; trackingDivider = false
            sidebarItem = nil
            recorder.flush()
        }
        isolated deinit {
            if let observation { NotificationCenter.default.removeObserver(observation) }
            if let eventMonitor { NSEvent.removeMonitor(eventMonitor) }
        }
    }
}
#endif

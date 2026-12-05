#if os(macOS)
import AppKit
import SwiftUI

/// External Library routes go to the most recently used Library window.
@MainActor
final class LibraryNavigation {
    enum Request {
        case link(PodListLink)
        case podcast(String)
    }
    private weak var window: WindowModel?
    private var activate: (() -> Bool)?
    private var pending: Request?
    private var openLink: ((PodListLink) -> Void)?
    private var openPodcast: ((String) -> Void)?

    func attach(window: WindowModel, activate: @escaping () -> Bool, openPodcast: ((String) -> Void)? = nil, openLink: ((PodListLink) -> Void)? = nil) {
        self.window = window; self.activate = activate; self.openPodcast = openPodcast; self.openLink = openLink
        if let pending {
            self.pending = nil
            _ = perform(pending)
        }
    }

    /// False asks the caller to reopen Library; the new window consumes the pending action.
    @discardableResult func perform(_ request: Request) -> Bool {
        guard window != nil, activate?() == true else {
            pending = request
            return false
        }
        switch request {
        case let .link(link): openLink?(link)
        case let .podcast(feed): openPodcast?(feed)
        }
        return true
    }
}

/// Track Library focus without retaining a closed NSWindow or its browsing state.
struct LibraryNavigationHost: NSViewRepresentable {
    let navigation: LibraryNavigation
    let model: WindowModel
    var openPodcast: ((String) -> Void)? = nil
    var openLink: ((PodListLink) -> Void)? = nil

    func makeNSView(context: Context) -> HostView { HostView(host: self) }
    func updateNSView(_ view: HostView, context: Context) { view.host = self }

    final class HostView: NSView {
        var host: LibraryNavigationHost
        private var observer: NSObjectProtocol?
        init(host: LibraryNavigationHost) { self.host = host; super.init(frame: .zero) }
        required init?(coder: NSCoder) { fatalError("init(coder:) has not been implemented") }
        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            if let observer { NotificationCenter.default.removeObserver(observer) }
            guard let window else { return }
            observer = NotificationCenter.default.addObserver(forName: NSWindow.didBecomeKeyNotification, object: window, queue: .main) { [weak self] _ in
                Task { @MainActor in self?.attach() }
            }
            // SwiftUI can attach the view before ordering the window on screen.
            Task { @MainActor [weak self] in self?.attach() }
        }
        private func attach() {
            guard let window, window.isVisible else { return }
            host.navigation.attach(window: host.model, activate: { [weak window] in
                guard let window, window.isVisible else { return false }
                window.makeKeyAndOrderFront(nil)
                return true
            }, openPodcast: host.openPodcast, openLink: host.openLink)
        }
        isolated deinit { if let observer { NotificationCenter.default.removeObserver(observer) } }
    }
}

extension ApplicationModel {
    public func openLibraryLink(_ link: PodListLink, reopen: () -> Void) {
        if !libraryNavigation.perform(.link(link)) { reopen() }
    }

    func activePlaylistLinkAction(reopen: @escaping () -> Void) -> (() -> Void)? {
        guard library != nil else { return nil }
        return { [weak self] in
            guard let self, let library else { return }
            openLibraryLink(.playlist(library.state.activePlaylistId), reopen: reopen)
        }
    }
}

#endif

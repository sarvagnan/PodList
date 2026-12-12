#if os(macOS)
import AppKit

@available(macOS 27, *)
@MainActor final class MacFeedPullRefresh: NSObject {
    private let controller = NSRefreshController()
    private weak var scroll: NSScrollView?
    private weak var app: ApplicationModel?
    private(set) var task: Task<Void, Never>?

    init?(scroll: NSScrollView, app: ApplicationModel) {
        guard scroll.refreshController == nil else { return nil }
        self.scroll = scroll
        self.app = app
        super.init()
        controller.target = self
        controller.action = #selector(refresh(_:))
        scroll.refreshController = controller
    }

    func matches(_ scroll: NSScrollView, app: ApplicationModel) -> Bool {
        self.scroll === scroll && self.app === app && scroll.refreshController === controller
    }

    func detach() {
        guard let scroll, scroll.refreshController === controller else { return }
        controller.target = nil
        controller.action = nil
        if controller.isRefreshing {
            // AppKit can refuse removal while retracting the refresh control.
            NSAnimationContext.runAnimationGroup { _ in
                controller.endRefreshing()
            } completionHandler: { [weak scroll, weak controller] in
                Task { @MainActor in
                    guard let controller, let scroll, scroll.refreshController === controller else { return }
                    scroll.refreshController = nil
                }
            }
        }
        scroll.refreshController = nil
    }

    @objc private func refresh(_ sender: Any?) {
        guard scroll?.refreshController === controller, task == nil else { return }
        task = Task { [weak self, app, controller] in
            await app?.refreshFeeds(.all)
            if controller.isRefreshing { controller.endRefreshing() }
            self?.task = nil
        }
    }
}
#endif

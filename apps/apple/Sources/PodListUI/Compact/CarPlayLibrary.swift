#if os(iOS)
import CarPlay
import Observation
import PodListData

/// CarPlay's audio browser: Playlists and Views as lists, each opening its Episodes, and playing
/// one opens Now Playing. Now Playing shows the system's 512 px artwork set by SystemPlayback.
@MainActor public final class CarPlayLibrary {
    private let app: ApplicationModel
    private let interface: CPInterfaceController
    private let root = CPListTemplate(title: "PodList", sections: [])
    private var connected = false
    private var shown: [BrowseSection]?

    public init(app: ApplicationModel, interface: CPInterfaceController) {
        self.app = app
        self.interface = interface
    }

    public func connect() {
        HttpTransport.scheduleLegacyCacheCleanup()
        connected = true
        interface.setRootTemplate(root, animated: false, completion: nil)
        observeLibrary()
        // The car can launch the app without its phone window; this opens the saved Library.
        app.setOnScreen(true, "car")
        Task { await app.start() }
    }

    public func disconnect() { connected = false; app.setOnScreen(false, "car") }

    /// Rebuilds the root lists once per Library change.
    private func observeLibrary() {
        guard connected else { return }
        let sections = withObservationTracking {
            app.browseSections([.playlists, .views])
        } onChange: { [weak self] in
            Task { @MainActor in self?.observeLibrary() }
        }
        root.emptyViewTitleVariants = [app.library == nil ? "Open PodList on iPhone to Connect" : "No Playlists or Views"]
        guard sections != shown else { return }
        shown = sections
        root.updateSections(LibraryBrowse.capped(sections, total: CPListTemplate.maximumItemCount).map(listSection))
    }

    private func listSection(_ section: BrowseSection) -> CPListSection {
        let items = section.items.map { item in
            let row = CPListItem(text: item.title, detailText: item.active ? "Active Playlist" : nil)
            row.accessoryType = .disclosureIndicator
            row.handler = { [weak self] _, completion in
                self?.open(item)
                completion()
            }
            return row
        }
        return CPListSection(items: items, header: section.title, sectionIndexTitle: nil)
    }

    private func open(_ item: BrowseItem) {
        let template = CPListTemplate(title: item.title, sections: [])
        template.emptyViewTitleVariants = ["Loading…"]
        interface.pushTemplate(template, animated: true, completion: nil)
        let list = BrowseEpisodeList()
        Task { [weak self, weak template] in
            guard let app = self?.app else { return }
            await list.load(item.destination, app: app)
            guard let self, let template else { return }
            template.emptyViewTitleVariants = [list.failed ? "Episodes Unavailable" : "No Episodes"]
            let rows = list.episodes.prefix(CPListTemplate.maximumItemCount).map(self.episodeItem)
            template.updateSections([CPListSection(items: Array(rows))])
        }
    }

    private func episodeItem(_ episode: BrowseEpisode) -> CPListItem {
        let row = CPListItem(text: episode.title, detailText: episode.detail)
        row.handler = { [weak self] _, completion in
            self?.play(episode)
            completion()
        }
        return row
    }

    private func play(_ episode: BrowseEpisode) {
        PlayPress.$canAsk.withValue(false) { app.play(episode) }
        let nowPlaying = CPNowPlayingTemplate.shared
        if interface.topTemplate !== nowPlaying { interface.pushTemplate(nowPlaying, animated: true, completion: nil) }
    }
}
#endif

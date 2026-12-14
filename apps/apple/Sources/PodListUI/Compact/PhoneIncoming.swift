#if os(iOS)
import PodListData
import SwiftUI

struct PhoneIncoming: Equatable {
    let id = UUID()
    let url: URL
    let device: String?

    enum Result {
        case destination(Destination)
        case preview(BrowseEpisode)
        case podcast(String)
        case failure(String)
    }

    func resolve(library: LibraryModel, store: EpisodeStore) async -> Result {
        let missing = Result.failure("This link isn’t available in the current Library.")
        if let device, device != library.deviceID { return missing }
        let link: PodListLink
        if let internalLink = PodListLink(url: url) {
            link = internalLink
        } else if let web = PodListLink.feedSelection(url.absoluteString) {
            if let show = library.subscriptionForFeed(web.absoluteString), show.unsubscribedAt == nil {
                return .destination(.subscription(show.id))
            }
            guard let matches = try? await store.sharedEpisodeIDs(url: web) else {
                return .failure("Couldn’t check the link against this Library. Try again.")
            }
            guard matches.count < 2 else {
                return .failure("Several Episodes use this link. Search by Episode title to choose one.")
            }
            guard let id = matches.first else { return .podcast(web.absoluteString) }
            link = .episode(id)
        } else {
            return .failure("Choose a PodList link or a web address without credentials.")
        }
        guard await link.exists(in: library, store: store) else { return missing }
        switch link {
        case .view(let id): return .destination(.view(id))
        case .playlist(let id): return .destination(.playlist(id))
        case .podcast(let feed):
            guard let show = library.subscriptionForFeed(feed) else { return missing }
            return .destination(.subscription(show.id))
        case .episode(let id):
            guard let rows = try? await store.summaries(ids: [id], generation: 0).value,
                  let row = LibraryBrowse.episodes(rows, playlistID: nil).first else { return missing }
            return .preview(row)
        }
    }
}

struct PhoneSharedEpisode: View {
    let app: ApplicationModel
    let episode: BrowseEpisode
    let playlists: [BrowseItem]
    @Environment(\.dismiss) private var dismiss
    @State private var adding = false

    var body: some View {
        NavigationStack {
            PhoneEpisodeDetails(app: app, episode: episode, add: { adding = true }) {
                app.play(episode)
            }
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Close") { dismiss() } }
            }
            .sheet(isPresented: $adding) {
                if let editing = app.editing {
                    PhoneAddToPlaylist(episode: episode, playlists: playlists, library: app.library, editing: editing)
                }
            }
        }
    }
}
#endif

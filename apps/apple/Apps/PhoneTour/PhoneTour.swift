import PodListUI
import SwiftUI

@main
struct PhoneTour: App {
    private let app: ApplicationModel
    @State private var link: URL?

    init() {
        // A previous aborted test can leave drafts and navigation in this host.
        if Bundle.main.bundleIdentifier == "app.podlist.ios.uitour" {
            UserDefaults.standard.removePersistentDomain(forName: "app.podlist.ios.uitour")
        }
        app = ApplicationModel(automaticSync: false)
        _link = State(initialValue: ProcessInfo.processInfo.environment["PODLIST_TOUR_LINK"].flatMap(URL.init(string:)))
    }
    var body: some Scene {
        WindowGroup {
            if ProcessInfo.processInfo.environment["PODLIST_TOUR_APPEARANCE"] == "accessible" {
                PodListPhoneRoot(app: app)
                    .dynamicTypeSize(.accessibility2)
                    .preferredColorScheme(.dark)
            } else {
                PodListPhoneRoot(app: app, sharedURL: $link)
                    .modifier(SharedLinksReview(ready: app.library?.snapshot.isReady == true, sharedURL: $link, links: {
                        guard let url = ProcessInfo.processInfo.environment["PODLIST_TOUR_SHARED"].flatMap(URL.init(string:)) else { return [] }
                        return [PhoneExchange.Link(id: UUID(), url: url, date: .now)]
                    }, remove: { _ in }))
            }
        }
    }
}

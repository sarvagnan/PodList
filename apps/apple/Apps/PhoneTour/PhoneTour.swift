import PodListUI
import SwiftUI

@main
struct PhoneTour: App {
    private let app: ApplicationModel

    init() {
        // A previous aborted test can leave drafts and navigation in this host.
        if Bundle.main.bundleIdentifier == "app.podlist.ios.uitour" {
            UserDefaults.standard.removePersistentDomain(forName: "app.podlist.ios.uitour")
        }
        app = ApplicationModel(automaticSync: false)
    }
    var body: some Scene {
        WindowGroup {
            if ProcessInfo.processInfo.environment["PODLIST_TOUR_APPEARANCE"] == "accessible" {
                PodListPhoneRoot(app: app)
                    .dynamicTypeSize(.accessibility2)
                    .preferredColorScheme(.dark)
            } else {
                PodListPhoneRoot(app: app)
            }
        }
    }
}

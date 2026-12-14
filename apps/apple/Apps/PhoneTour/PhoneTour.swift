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
        WindowGroup { PodListPhoneRoot(app: app) }
    }
}

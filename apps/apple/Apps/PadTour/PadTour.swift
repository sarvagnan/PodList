import PodListUI
import SwiftUI

/// The isolated iPad tour host. It shows the same Library as the app, with
/// the iPad menu bar and a second window group for Open in New Window.
@main
struct PadTour: App {
    private let app: ApplicationModel
    @State private var link: URL?

    init() {
        // The fixtures load only under the phone tour's identifier, which this
        // host shares on iPad simulators. A previous aborted test can leave
        // drafts and navigation behind, unless a test asks to keep them.
        let id = "app.podlist.ios.uitour"
        if Bundle.main.bundleIdentifier == id, ProcessInfo.processInfo.environment["PODLIST_TOUR_KEEP_DEFAULTS"] == nil {
            UserDefaults.standard.removePersistentDomain(forName: id)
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
            }
        }
        .commands { PadCommands() }
        WindowGroup(id: PadWindow.library, for: URL.self) { $value in
            PodListPhoneRoot(app: app).environment(\.padWindowLink, value)
        }
    }
}

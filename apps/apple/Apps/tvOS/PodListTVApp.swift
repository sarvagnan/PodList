import PodListUI
import SwiftUI

@main
struct PodListTVApp: App {
    @State private var app = ApplicationModel()
    @Environment(\.scenePhase) private var scenePhase

    init() { CompactAudioSession.configure() }

    var body: some Scene {
        WindowGroup {
            PodListTVRoot(app: app)
        }
        .onChange(of: scenePhase) { _, phase in
            // Keep the listening tail when the app leaves the screen.
            if phase == .background { app.playback?.flush() }
        }
    }
}

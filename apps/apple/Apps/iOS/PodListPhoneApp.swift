import PodListUI
import SwiftUI

/// One app-wide session, shared by the phone or iPad window and the CarPlay scene.
@MainActor enum PodListSession {
    static let app = ApplicationModel()
}

@main
struct PodListPhoneApp: App {
    @Environment(\.scenePhase) private var scenePhase

    init() { CompactAudioSession.configure() }

    var body: some Scene {
        WindowGroup {
            PodListPhoneRoot(app: PodListSession.app)
        }
        .onChange(of: scenePhase) { _, phase in
            // Keep the listening tail when the app leaves the screen.
            if phase == .background { PodListSession.app.playback?.flush() }
        }
    }
}

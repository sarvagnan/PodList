import PodListData
import PodListAutomation
import OSLog
import PodListUI
import SwiftUI

/// One app-wide session, shared by the phone or iPad window and the CarPlay scene.
@MainActor enum PodListSession {
    static let app = configure()

    private static func configure() -> ApplicationModel {
        ApplicationModel.useSharedLibraryByDefault()
        let model = ApplicationModel()
        AutomationRuntime.app = model
        model.libraryWillDisconnect = { PhoneWidgets.clear() }
        if SpotlightIndex.enabled, let directory = try? ApplicationStorage.directory() {
            let journal = SpotlightJournal(directory: directory)
            let spotlight = SpotlightIndex(journal: journal)
            model.libraryWillDisconnect = {
                PhoneWidgets.clear()
                do { try journal.enqueue(.deletion) }
                catch { Logger(subsystem: "app.podlist", category: "Spotlight").error("Could not record Library deletion") }
            }
            var request = 0
            model.libraryChanged = { database, ready in
                request += 1
                let current = request
                Task { await spotlight.update(database, ready: ready, request: current) }
            }
            Task { await spotlight.start() }
        }
        model.donations.handler = { [weak model] action in
            if let model { IntentDonations.donate(action, app: model) }
        }
        return model
    }
}

final class PhoneDelegate: NSObject, UIApplicationDelegate {
    func application(_ application: UIApplication, handleEventsForBackgroundURLSession identifier: String,
                     completionHandler: @escaping () -> Void) {
        AudioBackgroundEvents.shared.register(identifier, completion: completionHandler)
        Task {
            let app = PodListSession.app
            await app.prepareForIntent()
            if app.downloadSessionIdentifier != identifier { AudioBackgroundEvents.shared.abandon(identifier) }
        }
    }
}

@main
struct PodListPhoneApp: App {
    @UIApplicationDelegateAdaptor(PhoneDelegate.self) private var delegate
    @Environment(\.scenePhase) private var scenePhase

    init() {
        PhoneAlerts.shared.install()
        CompactAudioSession.configure()
        _ = PodListSession.app
    }

    var body: some Scene {
        WindowGroup {
            PhoneWindow()
        }
        .commands { PadCommands() }
        .onChange(of: scenePhase) { _, phase in
            // Read in the App, this is the phase of all windows together: the background only once none is seen.
            // Keep the listening tail when the app leaves the screen.
            PodListSession.app.setOnScreen(phase != .background)
            if phase == .active { Task { await LibraryFocus.refresh() } }
            if phase == .background { PodListSession.app.playback?.flush() }
        }
        // iPad windows opened on a View, Playlist or podcast. Each keeps its
        // own place; the Library and the one player stay app-wide.
        WindowGroup(id: PadWindow.library, for: URL.self) { $link in
            PhoneWindow().environment(\.padWindowLink, link)
        }
    }
}

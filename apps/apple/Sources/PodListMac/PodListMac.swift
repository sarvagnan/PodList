import SwiftUI
import PodListUI
import PodListAutomation
import PodListData
import AppIntents
import CoreSpotlight
import OSLog

private let shareLogger = Logger(subsystem: "app.podlist", category: "share")

@main
struct PodListMac: App {
    @NSApplicationDelegateAdaptor(MacApplicationDelegate.self) private var delegate
    @State private var model: ApplicationModel
    @State private var pendingLinks: [PodListLink] = []
    @State private var linkError = false
    @State private var pendingPodcastAddress: String?
    @State private var pendingOPMLFiles: [URL] = []
    @State private var textSize = MacTextSizePreference()

    init() {
        #if DEBUG || PODLIST_UI_TOUR
        if Bundle.main.bundleIdentifier?.hasPrefix("app.podlist.uitour.") == true {
            // Validate before any app service can touch its persistent files.
            do { SpotlightSystemCheck.start(in: try ApplicationStorage.directory()) }
            catch { fatalError("Invalid UI test storage: \(error)") }
        }
        #endif
        // Registered defaults come last, so `-useSharedLibrary NO` and a saved setting still turn it off.
        UserDefaults.standard.register(defaults: [ApplicationModel.sharingKey: true])
        let model = ApplicationModel()
        _model = State(initialValue: model)
        AutomationRuntime.app = model
        if SpotlightIndex.enabled, let directory = try? ApplicationStorage.directory() {
            let journal = SpotlightJournal(directory: directory)
            let spotlight = SpotlightIndex(journal: journal)
            model.libraryWillDisconnect = {
                do { try journal.enqueue(.deletion) }
                catch { Logger(subsystem: "app.podlist", category: "Spotlight").error("Could not save the pending Library deletion") }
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
            guard let model else { return }
            IntentDonations.donate(action, app: model)
        }
    }
    @Environment(\.openWindow) private var openWindow

    /// Retain cold-open files until the Library is ready. Opening a document only
    /// stages the same preview used by File > Import OPML; it never subscribes.
    private func stageOPMLFiles() {
        guard let editor = model.libraryEditing, !editor.busy, !pendingOPMLFiles.isEmpty else { return }
        let urls = pendingOPMLFiles
        pendingOPMLFiles = []
        Task { await editor.selectOPMLFiles(urls) }
    }

    private func routeLinks() {
        guard model.library?.snapshot.isReady == true else { return }
        let links = pendingLinks; pendingLinks = []
        for link in links { model.openLibraryLink(link, reopen: { openWindow(id: "library") }) }
    }

    private func stageSharedPodcast() {
        guard let address = pendingPodcastAddress else { return }
        guard let editor = model.libraryEditing else {
            shareLogger.notice("Deferring shared podcast staging until the Library editor is ready")
            return
        }
        pendingPodcastAddress = nil
        if editor.stagePodcastAddress(address) {
            shareLogger.notice("Staged shared URL in Add Podcasts: \(address, privacy: .private)")
        } else {
            shareLogger.error("Library editor rejected shared podcast address")
        }
    }

    private func routeSharedPodcast(_ url: URL) {
        shareLogger.notice("Received add-podcast URL: \(url.absoluteString, privacy: .private)")
        guard let parts = URLComponents(url: url, resolvingAgainstBaseURL: false),
              parts.path.isEmpty, parts.user == nil, parts.password == nil, parts.port == nil,
              parts.fragment == nil, let items = parts.queryItems, items.count == 1,
              let item = items.first, item.name == "url",
              let address = item.value, PodListLink.feedSelection(address) != nil else {
            shareLogger.error("Rejected invalid add-podcast URL")
            linkError = true
            return
        }
        pendingPodcastAddress = address
        stageSharedPodcast()
        shareLogger.notice("Requesting the Add Podcasts window for Share")
        // Use the window-scoped action, like Services; the App-level openWindow
        // did nothing for a URL event in the VM (19 Nov).
        if let show = delegate.showAddPodcasts { show() } else { openWindow(id: "add-podcasts") }
        // Add Podcasts is a utility window, which macOS hides while the app is
        // inactive; the share came from another app, so come forward (as Services does).
        NSApplication.shared.activate()
    }

    var body: some Scene {
        WindowGroup("PodList", id: "library", for: LibraryWindowTarget.self) { $target in
            PodListWindow(app: model, initialDestination: target?.destination).macTextSize(textSize)
                .onAppear {
                    delegate.model = model
                    delegate.showAddPodcasts = { openWindow(id: "add-podcasts") }
                }
                .alert("Cannot Open PodList Link", isPresented: $linkError) {
                    Button("OK", role: .cancel) {}
                } message: { Text("This PodList link is not valid. Use a link copied from an Episode, Playlist, View or Subscription.") }
                .onContinueUserActivity(CSSearchableItemActionType) { activity in
                    if let id = activity.userInfo?[CSSearchableItemActivityIdentifier] as? String,
                       let url = URL(string: id), let link = PodListLink(url: url) {
                        pendingLinks.append(link); routeLinks()
                    }
                }
                .onChange(of: model.library?.snapshot.isReady) { _, _ in routeLinks() }
                // Deliver podlist:// URLs to an open Library window instead of
                // opening a new one for each event.
                .handlesExternalEvents(preferring: ["*"], allowing: ["*"])
                .onOpenURL { url in
                    if url.scheme?.lowercased() == "podlist" {
                        if url.host?.lowercased() == "add-podcast" { routeSharedPodcast(url) }
                        else if let link = PodListLink(url: url) { pendingLinks.append(link); routeLinks() }
                        else { linkError = true }
                        return
                    }
                    guard url.isFileURL, url.pathExtension.lowercased() == "opml" else { return }
                    pendingOPMLFiles.append(url)
                    stageOPMLFiles()
                }
                .onChange(of: model.libraryEditing?.scope) { _, _ in
                    stageOPMLFiles()
                    stageSharedPodcast()
                }
                .onChange(of: model.libraryEditing?.busy) { _, _ in stageOPMLFiles() }
        }
        .defaultSize(width: 1180, height: 760)
        .commands {
            LibrarySidebarCommands()
            MacTextSizeCommands(preference: textSize)
            TextEditingCommands()
            PodListCommands()
            LibraryCommands(app: model)
            AdditionalMenuCommands(app: model)
            PlaylistEditingCommands(app: model)
            PlaybackCommands(app: model)
            // One Help group: a later replacing: .help removed items other groups added after it.
            CommandGroup(replacing: .help) {
                Button("PodList Help") { openWindow(id: "help") }
                Divider()
                Button("Getting Started") { openWindow(id: "getting-started") }.disabled(model.libraryEditing == nil)
            }
        }
        UtilityWindow("Add Podcasts", id: "add-podcasts") { AddPodcastsWindow(app: model).macTextSize(textSize) }
            .defaultSize(width: 650, height: 600)
            .windowResizability(.contentMinSize)
        Settings { PodListSettings(app: model).macTextSize(textSize) }
        Window("Listening Stats", id: "listening-stats") { ListeningStatsScreen(app: model).macTextSize(textSize) }
        Window("Getting Started", id: "getting-started") { GettingStartedWindow(app: model).macTextSize(textSize) }
            .windowResizability(.contentSize)
        Window("PodList Help", id: "help") { PodListHelp().macTextSize(textSize) }
            .windowResizability(.contentSize)
    }
}

/// App-scoped services outlive every window.
@MainActor
final class MacApplicationDelegate: NSObject, NSApplicationDelegate {
    weak var model: ApplicationModel?
    var showAddPodcasts: (() -> Void)?
    private var keyboard: PlaybackKeyboardGuard?
    private var appearance: MacAppearanceController?
    private var terminating = false
    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { false }
    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        guard !terminating else { return .terminateNow }
        terminating = true
        (model ?? AutomationRuntime.app)?.automation.stop()
        Task { await (model ?? AutomationRuntime.app)?.shutdownPlayback(); sender.reply(toApplicationShouldTerminate: true) }
        return .terminateLater
    }
    func applicationWillTerminate(_ notification: Notification) { (model ?? AutomationRuntime.app)?.automation.stop() }
    @objc func addToPodList(_ pasteboard: NSPasteboard, userData: String?, error: AutoreleasingUnsafeMutablePointer<NSString?>) {
        let selection = pasteboard.string(forType: .URL) ?? pasteboard.string(forType: .string) ?? ""
        guard let editor = model?.libraryEditing else {
            error.pointee = "Open a Library in PodList, then try Add to PodList again."; return
        }
        guard editor.stagePodcastAddress(selection) else {
            error.pointee = "Select a single HTTP or HTTPS podcast feed address without sign-in details."; return
        }
        showAddPodcasts?()
        NSApplication.shared.activate()
    }
    func applicationDidResignActive(_ notification: Notification) { model?.playback?.flush() }
    func applicationWillFinishLaunching(_ notification: Notification) {
        appearance = MacAppearanceController()
    }
    func applicationDidFinishLaunching(_ notification: Notification) {
        HttpTransport.scheduleLegacyCacheCleanup()
        #if PODLIST_UI_TOUR
        TourMainThreadWatchdog.start()
        #endif
        #if DEBUG || PODLIST_UI_TOUR
        TourResponseTiming.start()
        #endif
        model = AutomationRuntime.app
        NSApplication.shared.servicesProvider = self
        keyboard = PlaybackKeyboardGuard()
        model?.automation.start()
        // Runtime registration can refresh system suggestions; keep metadata extraction
        // unconditional, but only ask the system to refresh in eligible release builds.
        if model?.donations.isEnabled == true {
            PodListShortcuts.updateAppShortcutParameters()
        }
        NSApplication.shared.setActivationPolicy(.regular)
        NSApplication.shared.activate()
    }
}

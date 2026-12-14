#if os(iOS)
import PodListData
import SwiftUI
import UserNotifications

/// Local alerts react to new catalogue inserts during a running session.
/// A full reset is a new baseline, never a reason to notify for the archive.
@MainActor @Observable
package final class PhoneAlerts: NSObject, UNUserNotificationCenterDelegate {
    package static let shared = PhoneAlerts()
    var opened: PhoneIncoming?
    var failure: String?
    @ObservationIgnored private var inFlight: Set<String> = []

    package func install() { UNUserNotificationCenter.current().delegate = self }

    nonisolated package func userNotificationCenter(_ center: UNUserNotificationCenter,
        didReceive response: UNNotificationResponse) async {
        let info = response.notification.request.content.userInfo
        guard response.actionIdentifier == UNNotificationDefaultActionIdentifier,
              let id = info["episode"] as? String, !id.isEmpty,
              let device = info["device"] as? String else { return }
        await accept(PhoneIncoming(url: PodListLink.episode(id).url, device: device))
    }

    private func accept(_ value: PhoneIncoming) { opened = value }

    nonisolated package func userNotificationCenter(_ center: UNUserNotificationCenter,
        willPresent notification: UNNotification) async -> UNNotificationPresentationOptions {
        [.banner, .list]
    }

    func observe(_ database: LocalDatabase, library: LibraryModel, viewID: String) async {
        guard !viewID.isEmpty else { return }
        let updates = await database.subscribeToLibraryChanges()
        var revision = updates.revision
        let key = "PodList.notified." + library.deviceID
        let center = UNUserNotificationCenter.current()
        for await _ in updates.updates {
            guard !Task.isCancelled else { return }
            let batch = await database.libraryChanges(since: revision, publishedOnly: true)
            switch batch {
            case .reset(let through): revision = through
            case let .changes(through, changes):
                revision = through
                let ids = Set(changes.flatMap(\.insertedEpisodes))
                guard !ids.isEmpty, let view = library.savedView(viewID) else { continue }
                do {
                    let now = Int64(Date().timeIntervalSince1970 * 1000)
                    guard let row = try await database.episodeStore.newestAlert(in: view, inserted: ids, now: now),
                          !Task.isCancelled, library.savedView(viewID) == view else { continue }
                    let identifier = key + "." + row.id
                    let seen = UserDefaults.standard.stringArray(forKey: key) ?? []
                    guard !seen.contains(row.id), inFlight.insert(identifier).inserted else { continue }
                    defer { inFlight.remove(identifier) }
                    let content = UNMutableNotificationContent()
                    content.title = row.podcast
                    content.body = row.title
                    content.threadIdentifier = key
                    content.userInfo = ["device": library.deviceID, "episode": row.id]
                    content.interruptionLevel = .passive
                    try await center.add(UNNotificationRequest(identifier: identifier, content: content, trigger: nil))
                    UserDefaults.standard.set(Array((seen + [row.id]).suffix(512)), forKey: key)
                    failure = nil
                } catch {
                    if !Task.isCancelled { failure = "Couldn’t deliver a matching Episode. Check notification permissions." }
                }
            }
        }
    }
}

struct PhoneAlertSettings: View {
    let library: LibraryModel
    @Binding var selected: String
    @State private var requesting = false
    @State private var denied = false
    @Environment(\.openURL) private var openURL
    @Environment(\.scenePhase) private var phase

    var body: some View {
        Form {
            Section {
                Picker("Notify Me", selection: Binding(get: { selected }, set: choose)) {
                    Text("Off").tag("")
                    ForEach(library.state.views, id: \.id) { view in Text(view.name).tag(view.id) }
                }.disabled(requesting)
                if denied {
                    Text("Notifications are disabled for PodList.")
                    Button("Open Notification Settings") {
                        if let url = URL(string: UIApplication.openNotificationSettingsURLString) { openURL(url) }
                    }
                }
                if let failure = PhoneAlerts.shared.failure { Text(failure) }
            } footer: {
                Text("When PodList is running, get a quiet notification for the newest matching Episode in each update. Standalone checks feeds on refresh. Server Libraries check on sync. There are no push alerts while the app is closed.")
            }
        }
        .navigationTitle("New Episodes")
        .task(id: phase) {
            denied = await UNUserNotificationCenter.current().notificationSettings().authorizationStatus == .denied
        }
    }

    private func choose(_ id: String) {
        guard !id.isEmpty else { selected = ""; return }
        requesting = true
        Task {
            defer { requesting = false }
            do {
                denied = try await !UNUserNotificationCenter.current().requestAuthorization(options: [.alert])
                if !denied, library.savedView(id) != nil { selected = id }
            } catch { PhoneAlerts.shared.failure = "Couldn’t request notifications. Try again." }
        }
    }
}
#endif

import PodListUI
import SwiftUI

struct PhoneWindow: View {
    @Environment(\.scenePhase) private var phase
    @State private var selectedLink: URL?
    @State private var sharedURL: URL?
    @State private var pending: [PhoneExchange.Link] = []
    @State private var reviewing = false
    @State private var error: String?
    private let app = PodListSession.app

    var body: some View {
        PodListPhoneRoot(app: app, sharedURL: $sharedURL)
            .task(id: app.library?.snapshot.isReady == true ? app.library?.deviceID : nil) {
                await PhoneWidgets.follow(app)
            }
            .task(id: phase == .active && app.library?.snapshot.isReady == true) {
                guard phase == .active, app.library?.snapshot.isReady == true else { return }
                let links = await PhoneExchange.links()
                guard !Task.isCancelled else { return }
                pending = links
                reviewing = !links.isEmpty
            }
            .sheet(isPresented: $reviewing, onDismiss: {
                sharedURL = selectedLink
                selectedLink = nil
            }) {
                NavigationStack {
                    List {
                        if let error { Text(error).foregroundStyle(.red) }
                        ForEach(pending) { item in
                            Section {
                                Text(item.url.absoluteString).textSelection(.enabled)
                                Button("Review in This Library") { consume(item, open: true) }
                                Button("Discard", role: .destructive) { consume(item, open: false) }
                            }
                        }
                    }
                    .navigationTitle("Shared with PodList")
                    .toolbar { Button("Later") { reviewing = false } }
                }
            }
    }

    private func consume(_ item: PhoneExchange.Link, open: Bool) {
        do {
            try PhoneExchange.remove(item)
            pending.removeAll { $0.id == item.id }
            if pending.isEmpty || open { reviewing = false }
            if open { selectedLink = item.url }
        } catch { self.error = "Couldn’t open this saved link. Try sharing it again." }
    }
}

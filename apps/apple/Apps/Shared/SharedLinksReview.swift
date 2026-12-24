import SwiftUI

/// Offers what the Share extension staged once a Library is ready.
struct SharedLinksReview: ViewModifier {
    let ready: Bool
    @Binding var sharedURL: URL?
    var links: @Sendable () async -> [PhoneExchange.Link] = PhoneExchange.links
    var remove: (PhoneExchange.Link) throws -> Void = PhoneExchange.remove
    @Environment(\.scenePhase) private var phase
    @State private var selectedLink: URL?
    @State private var pending: [PhoneExchange.Link] = []
    @State private var reviewing = false
    @State private var error: String?

    func body(content: Content) -> some View {
        content
            .task(id: phase == .active && ready) {
                guard phase == .active, ready else { return }
                let links = await links()
                guard !Task.isCancelled else { return }
                pending = links
                reviewing = !links.isEmpty
            }
            .sheet(isPresented: $reviewing, onDismiss: {
                sharedURL = selectedLink
                selectedLink = nil
            }) { [pending, error] in
                // Captured, because a sheet doesn't follow State that only its own content reads.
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
            try remove(item)
            pending.removeAll { $0.id == item.id }
            if pending.isEmpty || open { reviewing = false }
            if open { selectedLink = item.url }
        } catch { self.error = "Couldn’t open this saved link. Try sharing it again." }
    }
}

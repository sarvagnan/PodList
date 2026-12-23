#if os(iOS)
import PodListData
import SwiftUI

struct PhoneIntroduction: View {
    let editor: LibraryEditingModel
    let subscribe: () -> Void
    var body: some View {
        Section {
            VStack(alignment: .leading, spacing: 12) {
                Text("Getting Started").font(.title2.bold())
                Label("Add podcasts to fill your Library with Episodes.", systemImage: "books.vertical")
                Label("Views find Episodes that match your conditions.", systemImage: "line.3.horizontal.decrease.circle")
                Label("Each Playlist remembers its own queue and listening positions.", systemImage: "music.note.list")
                HStack {
                    Button("Add Podcasts", action: subscribe).buttonStyle(.borderedProminent)
                    Spacer()
                    Button("Skip") { editor.showGettingStarted = false }.buttonStyle(.borderless)
                }
            }.padding(.vertical, 6)
        }
    }
}

struct PhoneConnection: View {
    @Bindable var app: ApplicationModel
    @State private var disconnect = false
    @State private var working = false
    @Environment(\.openURL) private var openURL

    var body: some View {
        Section("Library") {
            if app.isStandalone {
                Text("Standalone on this Device")
                TextField("Server Address", text: Binding(get: { app.serverInput }, set: { app.acceptAddress($0) }))
                    .keyboardType(.URL).textInputAutocapitalization(.never).autocorrectionDisabled()
                PhonePairingFields(app: app) {}
                Button("Connect to Server") { run { await app.connect() } }
                    .disabled(app.serverInput.isEmpty || app.connecting || working)
                Text("After connecting, review what to bring over before copying anything. You can keep your two Libraries separate.")
                    .font(.footnote).foregroundStyle(.secondary)
            } else {
                Text(app.origin ?? "Server").textSelection(.enabled)
                if let last = app.lastSync { Text("Last synced \(last, style: .relative) ago").foregroundStyle(.secondary) }
                Button(app.syncError == nil ? "Sync Now" : "Retry Sync") { run { await app.sync() } }.disabled(working || app.syncing)
                Button("Manage Devices") {
                    run { if let url = await app.deviceManagementURL() { openURL(url) } }
                }.disabled(working || app.connecting)
                if app.bringOverAvailable && app.bringOverPreview == nil {
                    Button("Review Standalone Library") { run { await app.offerBringOver() } }
                }
                if let preview = app.bringOverPreview { PhoneBringOver(app: app, preview: preview) }
                if let job = app.bringOverJob {
                    Text(job.complete ? "Library transfer complete." : "Transfer in progress. Sync to resume.")
                    ForEach(job.issues.indices, id: \.self) { Text(job.issues[$0]).foregroundStyle(.red) }
                }
            }
            if !app.isStandalone {
                // Re-pair after this Device was revoked or the server was recovered.
                PhonePairingFields(app: app) { run { await app.pairCurrentServer() } }
                Button(UIDevice.current.userInterfaceIdiom == .pad ? "Pair This iPad" : "Pair This iPhone") {
                    run { await app.pairCurrentServer() }
                }.disabled(app.pairingInput.isEmpty || working || app.connecting)
            }
            if working || app.connecting || app.syncing { ProgressView() }
            if let issue = app.connectionError ?? app.syncError ?? app.bringOverError {
                Text(issue).foregroundStyle(.red)
            }
            LibraryRecoveryOptions(app: app)
            Button("Switch Library", role: .destructive) { disconnect = true }
                .disabled(working || app.connecting || app.syncing || app.editing?.busy == true || app.libraryEditing?.busy == true)
                .confirmationDialog("Leave this Library?", isPresented: $disconnect, titleVisibility: .visible) {
                    Button("Disconnect", role: .destructive) { app.disconnect() }
                    Button("Cancel", role: .cancel) {}
                } message: {
                    Text("Playback stops. Your data, drafts and pending edits stay on this Device. Open this Library again to resume.")
                }
        }
    }

    private func run(_ action: @escaping @MainActor () async -> Void) {
        working = true
        Task { await action(); working = false }
    }
}

private struct PhoneBringOver: View {
    let app: ApplicationModel
    let preview: BringOverPreview
    @State private var saving = false
    var body: some View {
        Group {
            Text("Bring your Library to this server?").font(.headline)
            Text("\(preview.addedSubscriptions) new podcasts, \(preview.mergedSubscriptions) matching podcasts, \(preview.addedEpisodes) new Episodes and \(preview.mergedEpisodes) matching Episodes.")
            Text("\(preview.views) Views, \(preview.playlists) Playlists, \(preview.entries) Entries and \(preview.positions) positions.")
            Text("\(preview.played) Played, \(preview.starred) Starred, \(preview.downloads) downloads and \(Presentation.time(preview.listeningSeconds)) of listening.")
            Button("Bring Over Library") {
                saving = true
                Task { await app.acceptBringOver(); saving = false }
            }
            Button("Keep Separate") { app.declineBringOver() }
        }.disabled(saving || app.syncing)
    }
}
#endif

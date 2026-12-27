import Foundation
import PodListData
import SwiftUI
#if os(macOS)
import AppKit
#endif

/// A Library that can open again if the user gives up what only the shared engine's file had.
struct LibraryRecovery {
    let lost: SharedCopyLost
    /// Nil for the Standalone Library.
    let server: String?

    /// What went wrong, what can be lost, and what happens to the file.
    @MainActor var warning: String {
        let cause = switch lost.loss {
        case .missing: "The file with this Library’s latest changes is missing."
        case .damaged: "The file with this Library’s latest changes is damaged."
        case .mismatched: "This Library and the file with its latest changes don’t match."
        }
        let copies = lost.standalone
            ? "There may be no other copy of those changes."
            : "Changes that reached your server come back when you sync. Others may be lost for good."
        let file = lost.loss == .missing
            ? "If you have a backup with both files, restore it instead."
            : "PodList keeps the file on this \(ThisDevice.kind). Once the Library is open, find it in \(Self.place)."
        return """
            \(cause) Without it, you can lose listening positions, Played and Starred marks, and changes to Playlists, Views, podcasts and settings made since PodList last saved them here. \(copies)

            \(file)
            """
    }

    #if os(macOS)
    static let place = "Settings → Server"
    #else
    static let place = "Settings → Server"
    #endif
}

#if os(macOS) || os(iOS)
/// Goes below the connection error, and says where the files are afterwards. Empty for a Library that is well.
struct LibraryRecoveryOptions: SwiftUI.View {
    let app: ApplicationModel
    @State private var confirming = false

    var body: some SwiftUI.View {
        if let recovery = app.libraryRecovery {
            Button("Open Without Latest Changes…") { confirming = true }
                .disabled(app.connecting)
                .accessibilityIdentifier("connect.openWithoutLatestChanges")
                #if os(macOS)
                .focusedSceneValue(\.podListRecoveryActions, MenuActionContext(actions: app.connecting || confirming ? [:] : [
                    .openWithoutLatestChanges: {
                        if app.libraryRecovery != nil && !app.connecting { confirming = true }
                    }
                ]))
                #endif
                .alert("Open this Library without its latest changes?", isPresented: $confirming) {
                    Button("Open Without Them", role: .destructive) { Task { await app.openWithoutLatestChanges() } }
                    Button("Cancel", role: .cancel) {}
                } message: { Text(recovery.warning) }
        }
        if !app.keptLibraryFiles.isEmpty { KeptLibraryFiles(files: app.keptLibraryFiles) }
    }
}

private struct KeptLibraryFiles: SwiftUI.View {
    let files: [URL]

    var body: some SwiftUI.View {
        #if os(macOS)
        VStack(alignment: .leading, spacing: 5) {
            Button(MenuAction.showKeptFiles.rawValue) { SettingsLinks.reveal(files) }
            Text("PodList opened this Library without the changes in these files, and kept them:")
                .fixedSize(horizontal: false, vertical: true)
            ForEach(files, id: \.self) { file in
                Text(file.path).textSelection(.enabled).fixedSize(horizontal: false, vertical: true)
            }
        }
        .macContentFont(.caption).foregroundStyle(MacReadableSecondaryStyle())
        #else
        ShareLink(items: files) { Text("Save Kept Files…") }
        Text("PodList opened this Library without the changes in \(files.map(\.lastPathComponent).formatted()), and kept what was left. The Files app can’t show PodList’s own storage, so save a copy to Files to keep it or send it.")
            .font(.footnote).foregroundStyle(.secondary).textSelection(.enabled)
        #endif
    }
}
#endif

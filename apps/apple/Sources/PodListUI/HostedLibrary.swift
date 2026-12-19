#if os(macOS)
import AppKit
import SwiftUI

// A non-SwiftUI application has no WindowGroup for openWindow or dismissWindow.
// Give hosted utility views explicit navigation and use the Library's existing
// artwork pipeline, including its server proxy and publisher failure backoff.
@MainActor package final class HostedWindowAction {
    private let open: (String) -> Void
    package init(_ open: @escaping (String) -> Void) { self.open = open }
    package func callAsFunction(_ id: String) { open(id) }
}

extension EnvironmentValues {
    @Entry package var hostedOpenWindow: HostedWindowAction?
}

extension ApplicationModel {
    @ViewBuilder package func hostedDiscovery(open: @escaping (String) -> Void, close: @escaping () -> Void) -> some SwiftUI.View {
        if let editor = libraryEditing, let library {
            AddPodcastsScreen(editor: editor, library: library, state: editor.podcastDiscovery, open: open, close: close)
                .id(editor.scope).frame(minWidth: 560, minHeight: 440)
        }
    }

    package func hostedGuide(add: @escaping () -> Void, close: @escaping () -> Void) -> some SwiftUI.View {
        GettingStartedScreen(add: add, close: close)
    }

    package func coverPNG(_ url: URL) async -> Data? {
        guard let image = await ArtworkImages.shared.image(url, size: .standard),
              let raster = image.cgImage(forProposedRect: nil, context: nil, hints: nil) else { return nil }
        return NSBitmapImageRep(cgImage: raster).representation(using: .png, properties: [:])
    }
}
#endif

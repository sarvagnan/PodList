#if os(macOS)
import AppKit
@testable import PodListUI
import SwiftUI
import Testing

/// Draws the Mac bar in every state to PNG files, without a window on screen:
/// `PODLIST_PLAYING_PICTURES=<folder> swift test --filter PlayingPictures`.
@MainActor @Suite("Playing pictures", .enabled(if: ProcessInfo.processInfo.environment["PODLIST_PLAYING_PICTURES"] != nil))
struct PlayingPictures {
    @Test func bar() async throws {
        let folder = URL(filePath: try #require(ProcessInfo.processInfo.environment["PODLIST_PLAYING_PICTURES"]))
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let states: [(String, (PlayingBench) async -> Void)] = [
            ("1-playing-on", { $0.hub.pixelPlays("a", at: 40) }),
            ("2-controlling", { $0.hub.pixelPlays("a", at: 40); await $0.settle(); $0.playing.choose(.control) }),
            ("3-waiting", { $0.hub.pixelPlays("a", at: 40); await $0.settle(); $0.playing.choose(.control); await $0.settle(); $0.hub.pixelIsSilent(); $0.player.pause() }),
            ("4-lost", { $0.hub.pixelPlays("a", at: 40); $0.hub.pixelIsLost(for: 90) }),
            ("5-offer", { $0.player.play(); await $0.settle(); $0.hub.offers("a", at: 90) }),
            ("6-recent", { $0.hub.olderAppPlayed("b", at: 50, secondsAgo: 120) }),
            ("7-alone", { _ in }),
            ("8-long-name", { $0.hub.rename("Living Room Mac with a Long Name"); $0.hub.pixelPlays("a", at: 40) })
        ]
        for (name, arrange) in states {
            let bench = try await PlayingBench(now: Int64(Date().timeIntervalSince1970 * 1000))
            await arrange(bench); await bench.settle(); await bench.settle()
            for (look, appearance, width, scale) in [("light", NSAppearance.Name.aqua, 1100.0, 1.0), ("dark", .darkAqua, 1100, 1),
                                                     ("narrow", .aqua, 700, 1), ("large", .darkAqua, 1100, 1.5)] {
                let bar = PlayerBar(controller: bench.player, queue: nil, toggleNowPlaying: {}, openNowPlaying: {}, openChapters: {}, openQueue: {})
                    .environment(\.macTextScale, scale).frame(width: width).background(Color(nsColor: .windowBackgroundColor))
                let view = NSHostingView(rootView: bar)
                let window = NSWindow(contentRect: .init(x: 0, y: 0, width: width, height: 10), styleMask: [.borderless], backing: .buffered, defer: true)
                window.isReleasedWhenClosed = false
                window.appearance = NSAppearance(named: appearance)
                window.contentView = view
                view.setFrameSize(view.fittingSize); view.layoutSubtreeIfNeeded()
                await bench.settle()
                let image = try #require(view.bitmapImageRepForCachingDisplay(in: view.bounds))
                view.cacheDisplay(in: view.bounds, to: image)
                try #require(image.representation(using: .png, properties: [:])).write(to: folder.appending(path: "mac-\(look)-\(name).png"))
                window.close()
            }
            await bench.player.shutdown()
        }
    }
}
#endif

import SwiftUI

/// The speeds in a menu: for all podcasts, and below them for this one. While this Device controls
/// another, that one saves the speed as it would there.
struct PlaybackSpeedItems: View {
    static let speeds = [0.5, 0.75, 1, 1.25, 1.5, 1.75, 2, 2.5, 3]
    let controller: PlaybackController

    var body: some View {
        if controller.playing?.controlling == true {
            Picker("Speed", selection: Binding(get: { controller.displaySpeed }, set: { controller.setSpeed($0) })) { choices }
                .pickerStyle(.inline).labelsHidden()
        } else {
            let speeds = controller.speeds
            // Checked items instead of a picker, which hides the heading on iPhone and iPad.
            Section("All Podcasts") {
                ForEach(Self.speeds, id: \.self) { speed in
                    Toggle("\(speed.formatted())×", isOn: Binding(get: { speeds.all == speed }, set: { _ in controller.setSpeed(speed, for: .allPodcasts) }))
                }
            }
            if speeds.podcast != nil {
                let title = speeds.own.map { "This Podcast (\($0.formatted())×)" } ?? "This Podcast"
                let podcastPicker = Picker("This Podcast", selection: Binding(get: { speeds.own }, set: { speed in
                    if let speed { controller.setSpeed(speed, for: .thisPodcast) } else { controller.clearPodcastSpeed() }
                })) {
                    Text("Same as All Podcasts").tag(Double?.none)
                    ForEach(Self.speeds, id: \.self) { Text("\($0.formatted())×").tag(Double?.some($0)) }
                }
                .pickerStyle(.inline).labelsHidden()
                #if os(macOS)
                // Playback Speed is already a submenu of Controls.
                Section(title) { podcastPicker }
                #else
                Menu(title) { podcastPicker }
                #endif
            }
        }
    }

    private var choices: some View {
        ForEach(Self.speeds, id: \.self) { Text("\($0.formatted())×").tag($0) }
    }
}

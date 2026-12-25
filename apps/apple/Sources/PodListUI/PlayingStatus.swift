import Foundation
import PodListCore

/// What the player says about other Devices, and the buttons next to it.
struct PlayingStatus: Equatable {
    struct Action: Equatable, Identifiable {
        let title: String
        let choice: CorePlayingChoice
        /// For VoiceOver and Voice Control, where the text beside the button isn't known.
        var spoken: String?
        var main = false
        var enabled = true
        var id: String { title }
    }
    var symbol: String?
    let title: String
    /// The Device alone, beside its symbol, where the title doesn't fit.
    var brief: String?
    var detail: String?
    /// Something was asked for and hasn't happened yet.
    var busy = false
    let actions: [Action]
    var dismiss: CorePlayingChoice?
}

extension PlayingDevice {
    /// Nil while this Device plays alone.
    var status: PlayingStatus? {
        if view.moving {
            return PlayingStatus(title: "Moving playback here…", busy: true, actions: [.init(title: "Cancel", choice: .cancel, spoken: "Cancel Moving")])
        }
        if let there {
            let name = there.device.name, symbol = there.device.symbol
            let move = PlayingStatus.Action(title: "Move Here", choice: .moveHere, spoken: "Move Playback Here", main: !there.controlling)
            if there.controlling {
                return PlayingStatus(symbol: symbol, title: "Controlling \(name)", brief: name, busy: there.waiting,
                                     actions: [.init(title: "Stop Controlling", choice: .releaseControl, spoken: "Stop Controlling \(name)"), move])
            }
            return PlayingStatus(symbol: symbol, title: "Playing on \(name)", brief: name,
                                 actions: [.init(title: "Control", choice: .control, spoken: "Control \(name)", enabled: there.canControl), move])
        }
        if let lost {
            let heard = Date(timeIntervalSince1970: Double(lost.heardAt) / 1000).formatted(date: .omitted, time: .shortened)
            return PlayingStatus(symbol: lost.symbol, title: "\(lost.name) stopped answering", detail: "Last heard at \(heard)",
                                 actions: [.init(title: "Continue Here", choice: .continueHere, spoken: "Continue Playback Here", main: true)])
        }
        if let offer = view.offer {
            let place = Presentation.time(offer.position)
            return PlayingStatus(title: "\(offer.name) was at \(place)", actions: [.init(title: "Jump to \(place)", choice: .jump)], dismiss: .dismissJump)
        }
        return nil
    }
}

extension PlaybackController {
    /// "Played on Pixel 2 minutes ago", for a Device that said no more than that, or has paused.
    /// It stands beside the Episode of the player, so it is only said about that one.
    func playedElsewhere(now: Date) -> String? {
        guard case let .recentlyPlayed(name, episodeID, _, at) = playing?.view.bar, episodeID == displayedEpisodeID else { return nil }
        let date = Date(timeIntervalSince1970: Double(at) / 1000)
        guard now.timeIntervalSince(date) >= 60 else { return "Played on \(name) just now" }
        let format = Date.RelativeFormatStyle(presentation: .numeric, unitsStyle: .wide)
        return "Played on \(name) \(format.format(date))"
    }
}

extension CorePlayingOther {
    /// The protocol has no kind for an iPhone, but its name says it.
    var symbol: String {
        if name.localizedCaseInsensitiveContains("iPhone") { return "iphone" }
        if name.localizedCaseInsensitiveContains("iPad") { return "ipad" }
        return switch kind {
        case .android: "smartphone"
        case .desktop: "laptopcomputer"
        case .pwa, .web: "globe"
        }
    }
}

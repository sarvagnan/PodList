import Observation
import PodListDomain
import SwiftUI

extension PlayPlacement {
    static let preference = "playPlacement"
    static let setting = "Play puts an Episode"
    static let help = "When you play outside a Playlist."
    static var preferred: Self { preferred(in: .standard) }

    /// What a person chose on this Device before the choice was shared.
    static func preferred(in defaults: UserDefaults) -> Self {
        defaults.string(forKey: preference).flatMap(Self.init) ?? .beforeCurrent
    }

    var title: String {
        switch self {
        case .beforeCurrent: "Before the current Episode"
        case .top: "At the top of the Playlist"
        }
    }
}

extension PlaylistPlay {
    static let preference = "playlistPlay"
    static let setting = "Playing from a Playlist"
    static let help = "Play from Here and Up Next always keep the order."
    static var preferred: Self { preferred(in: .standard) }

    static func preferred(in defaults: UserDefaults) -> Self {
        defaults.string(forKey: preference).flatMap(Self.init) ?? .keep
    }

    var title: String {
        switch self {
        case .keep: "Keeps the order"
        case .beforeCurrent: "Moves it before the current Episode"
        case .top: "Moves it to the top"
        }
    }
}

/// "Play puts an Episode", "Playing from a Playlist" and "Resume with context": from the shared State,
/// or this Device's own while the server is older than version 13. A choice made before they were
/// shared is carried over once. See docs/protocol/client-duties.md.
@MainActor @Observable
public final class PlayChoicesModel {
    static let firstVersion = 13
    enum Scope { case none, thisDevice, allDevices, standalone }

    private(set) var placement = PlayPlacement.beforeCurrent
    private(set) var playlistPlay = PlaylistPlay.keep
    private(set) var resumeContext = false
    /// Who goes by a change made now.
    private(set) var scope = Scope.none
    @ObservationIgnored private let defaults: UserDefaults
    @ObservationIgnored private var shared: PlayChoices?

    init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
        settle()
    }

    /// Only what a person changed here, never a default that nobody touched.
    var own: PlayChoices {
        PlayChoices(playPlacement: defaults.string(forKey: PlayPlacement.preference).flatMap(PlayPlacement.init),
                    playlistPlay: defaults.string(forKey: PlaylistPlay.preference).flatMap(PlaylistPlay.init),
                    resumeContext: defaults.object(forKey: ContextReplay.preference) == nil ? nil : defaults.bool(forKey: ContextReplay.preference))
    }

    func forget(_ choices: PlayChoices) {
        if choices.playPlacement != nil { defaults.removeObject(forKey: PlayPlacement.preference) }
        if choices.playlistPlay != nil { defaults.removeObject(forKey: PlaylistPlay.preference) }
        if choices.resumeContext != nil { defaults.removeObject(forKey: ContextReplay.preference) }
        settle()
    }

    func keepHere(_ choices: PlayChoices) {
        if let value = choices.playPlacement { defaults.set(value.rawValue, forKey: PlayPlacement.preference) }
        if let value = choices.playlistPlay { defaults.set(value.rawValue, forKey: PlaylistPlay.preference) }
        if let value = choices.resumeContext { defaults.set(value, forKey: ContextReplay.preference) }
        settle()
    }

    func update(_ shared: PlayChoices?, scope: Scope) {
        self.shared = shared
        if self.scope != scope { self.scope = scope }
        settle()
    }

    private func settle() {
        guard let now = try? PlayChoices.settle(shared: shared, own: own).now else { return }
        if let value = now.playPlacement, value != placement { placement = value }
        if let value = now.playlistPlay, value != playlistPlay { playlistPlay = value }
        if let value = now.resumeContext {
            if value != resumeContext { resumeContext = value }
            ContextReplay.enabled = value
        }
    }

    func help(_ text: String) -> String {
        switch scope {
        case .allDevices: text + " The same on all your devices."
        case .thisDevice: text + " On this Device, until the server is updated."
        case .standalone, .none: text
        }
    }

    /// What a carried choice lost to one from another Device.
    static func notice(_ replaced: [PlayChoices.Replaced]) -> String? {
        let said = replaced.map { choice in
            switch choice {
            case let .playPlacement(_, to): "\(PlayPlacement.setting) is now “\(to.title)”"
            case let .playlistPlay(_, to): "\(PlaylistPlay.setting) is now “\(to.title)”"
            case let .resumeContext(_, to): "Resume with context is now \(to ? "on" : "off")"
            }
        }
        return said.isEmpty ? nil : said.formatted(.list(type: .and)) + ", as on your other devices."
    }
}

struct PlayPlacementPicker: SwiftUI.View {
    let app: ApplicationModel

    var body: some SwiftUI.View {
        Picker(PlayPlacement.setting, selection: Binding(get: { app.playChoices.placement }, set: { app.choose(PlayChoices(playPlacement: $0)) })) {
            ForEach(PlayPlacement.allCases, id: \.self) { Text($0.title).tag($0) }
        }
    }
}

/// What playing from a Playlist row does to the order.
struct PlaylistPlayPicker: SwiftUI.View {
    let app: ApplicationModel

    var body: some SwiftUI.View {
        Picker(PlaylistPlay.setting, selection: Binding(get: { app.playChoices.playlistPlay }, set: { app.choose(PlayChoices(playlistPlay: $0)) })) {
            ForEach(PlaylistPlay.allCases, id: \.self) { Text($0.title).tag($0) }
        }
    }
}

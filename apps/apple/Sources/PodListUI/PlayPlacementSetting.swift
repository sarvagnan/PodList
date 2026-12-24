import SwiftUI
import PodListDomain

extension PlayPlacement {
    static let preference = "playPlacement"
    static let setting = "Play puts an Episode"
    static let help = "When you play outside a Playlist. On this Device."
    static var preferred: Self { preferred(in: .standard) }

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

/// This Device's choice of where Play puts an Episode.
struct PlayPlacementPicker: SwiftUI.View {
    @AppStorage(PlayPlacement.preference) private var place = PlayPlacement.beforeCurrent

    var body: some SwiftUI.View {
        Picker(PlayPlacement.setting, selection: $place) {
            ForEach(PlayPlacement.allCases, id: \.self) { Text($0.title).tag($0) }
        }
    }
}

extension PlaylistPlay {
    static let preference = "playlistPlay"
    static let setting = "Playing from a Playlist"
    static let help = "Play from Here and Up Next always keep the order. On this Device."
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

/// This Device's choice of what playing from a Playlist row does to the order.
struct PlaylistPlayPicker: SwiftUI.View {
    @AppStorage(PlaylistPlay.preference) private var play = PlaylistPlay.keep

    var body: some SwiftUI.View {
        Picker(PlaylistPlay.setting, selection: $play) {
            ForEach(PlaylistPlay.allCases, id: \.self) { Text($0.title).tag($0) }
        }
    }
}

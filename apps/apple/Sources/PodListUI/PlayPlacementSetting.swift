import SwiftUI
import PodListDomain

extension PlayPlacement {
    static let preference = "playPlacement"
    static let setting = "Play puts an Episode"
    static let help = "Playing from the Playlist itself keeps its order. On this Device."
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

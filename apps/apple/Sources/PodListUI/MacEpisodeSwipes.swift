#if os(macOS)
import Observation
import SwiftUI

extension EnvironmentValues {
    @Entry var episodeSwipeSettings = EpisodeSwipeSettings()
}

@MainActor struct EpisodeSwipeCommand {
    let label: EpisodeSwipeLabel
    let perform: () -> Void
}

extension EpisodeDownloadAction {
    var swipeLabel: EpisodeSwipeLabel {
        let symbol: String
        switch self {
        case .download: symbol = "arrow.down.circle"
        case .retry: symbol = "arrow.clockwise.circle"
        case .cancel: symbol = "xmark.circle"
        case .remove: symbol = "minus.circle"
        }
        return .init(title: title, symbol: symbol)
    }
}

/// The variable-height reading layout uses SwiftUI's native List row actions.
/// Resolve the two labels outside body and update only when the row or its actions change.
struct ReadingEpisodeSwipes<Row: Equatable>: ViewModifier {
    @Environment(\.layoutDirection) private var layout
    let row: Row
    let settings: EpisodeSwipeSettings
    let resolve: (@MainActor (EpisodeSwipeAction) -> EpisodeSwipeCommand?)?

    private struct Input: Equatable {
        let row: Row
        let settings: EpisodeSwipeSettings
        let enabled: Bool
    }
    private struct Labels: Equatable {
        let right: EpisodeSwipeLabel?
        let left: EpisodeSwipeLabel?
    }
    @State private var resolved: (Input, Labels)?

    func body(content: Content) -> some View {
        let input = Input(row: row, settings: settings, enabled: resolve != nil)
        let labels = resolved?.0 == input ? resolved?.1 : nil
        content
            .swipeActions(edge: .leading) { button(for: .leading, labels: labels) }
            .swipeActions(edge: .trailing) { button(for: .trailing, labels: labels) }
            .task(id: input) {
                guard let resolve, input.settings.right != .none || input.settings.left != .none else { return }
                let settings = input.settings
                let changes = Observations {
                    let right = settings.right
                    let left = settings.left
                    return Labels(right: right == .none ? nil : resolve(right)?.label,
                                  left: left == .none ? nil : resolve(left)?.label)
                }
                for await labels in changes {
                    guard !Task.isCancelled else { break }
                    if resolved?.0 != input || resolved?.1 != labels { resolved = (input, labels) }
                }
            }
    }

    @ViewBuilder private func button(for edge: HorizontalEdge, labels: Labels?) -> some View {
        let right = (edge == .leading) == (layout == .leftToRight)
        if let label = right ? labels?.right : labels?.left {
            let choice = settings.action(on: edge, layout: layout)
            EpisodeSwipeButton(label: label) {
                guard let command = resolve?(choice), command.label == label else { return }
                command.perform()
            }
        }
    }
}
#endif

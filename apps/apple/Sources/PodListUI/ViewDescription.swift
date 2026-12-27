import Foundation
import PodListDomain

public enum ViewDescription {
    struct Input: Equatable, Sendable {
        let view: PodListDomain.View
        let podcastNames: [String]
        var displaySort: ViewSort?

        init(view: PodListDomain.View, subscriptionTitle: (String) -> String?) {
            self.view = view
            podcastNames = view.filter.podcasts?.subscriptionIds.map {
                subscriptionTitle($0) ?? "Subscription pending sync"
            } ?? []
        }
    }

    public static func text(_ view: PodListDomain.View, library: LibraryModel) -> String {
        text(Input(view: view, subscriptionTitle: { library.subscription($0)?.title }))
    }

    @concurrent static func prepare(_ input: Input) async -> String { text(input) }

    static func text(_ input: Input) -> String {
        let view = input.view
        var parts: [String] = []
        let filter = view.filter
        switch filter.published {
        case let .lastDays(days): parts.append("Published in the last \(CountText.format(days, .day))")
        case let .between(from, to):
            if let from { parts.append("Published from \(Presentation.shortDate(from))") }
            if let to { parts.append("Published through \(Presentation.shortDate(to))") }
        case nil: break
        }
        if let podcasts = filter.podcasts {
            let names = input.podcastNames
            parts.append("\(podcasts.mode == .include ? "Podcasts" : "Excluding"): \(names.isEmpty ? "None" : names.joined(separator: ", "))")
        }
        if let text = filter.text, !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty { parts.append("Mentions “\(text)”") }
        if let played = filter.played {
            parts.append(played == .inProgress ? "In progress" : played == .played ? "Played" : "Unplayed")
        }
        if let starred = filter.starred { parts.append(starred ? "Starred" : "Not Starred") }
        if filter.notInAnyPlaylist == true { parts.append("Not in any Playlist") }
        if let min = filter.minDuration { parts.append("At least \(Presentation.time(min))") }
        if let max = filter.maxDuration { parts.append("At most \(Presentation.time(max))") }
        if parts.isEmpty { parts.append("All Episodes") }
        func ordering(_ sort: ViewSort) -> String {
            switch sort {
            case .publishedDesc: "Newest Published first"
            case .publishedAsc: "Oldest Published first"
            case .durationAsc: "Shortest first"
            case .durationDesc: "Longest first"
            }
        }
        parts.append(ordering(view.sort))
        if let limit = view.limit { parts.append("Show \(limit)") }
        if let displaySort = input.displaySort, displaySort != view.sort {
            parts.append("This window: \(ordering(displaySort))")
        }
        return parts.joined(separator: " · ")
    }
}

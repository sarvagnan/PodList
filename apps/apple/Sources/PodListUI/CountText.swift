import Foundation
import Synchronization

/// Counted UI phrases use locale plural rules rather than appending an English “s”.
enum CountText {
    enum Kind: String, CaseIterable, Hashable, Sendable {
        case episode, matchingEpisode, entry, playlist, view, subscription
        case day, second, result, podcast, download, position
    }

    private final class TemplateCache: @unchecked Sendable {
        static let shared = TemplateCache()
        private let state = Mutex<(templates: [Kind: String], fractionalSecond: String?)>(([:], nil))
        private var observer: NSObjectProtocol?

        init() {
            observer = NotificationCenter.default.addObserver(forName: NSLocale.currentLocaleDidChangeNotification, object: nil, queue: nil) { [weak self] _ in
                self?.state.withLock { $0 = ([:], nil) }
            }
        }

        func template(for kind: Kind) -> String {
            state.withLock { state in
                if let cached = state.templates[kind] { return cached }
                let loaded = NSLocalizedString("count.\(kind.rawValue)", bundle: .module, comment: "Counted library item or duration")
                state.templates[kind] = loaded
                return loaded
            }
        }

        func fractionalSecondTemplate() -> String {
            state.withLock { state in
                if let cached = state.fractionalSecond { return cached }
                let loaded = NSLocalizedString("count.fractionalSecond", bundle: .module, comment: "Seconds, including fractional durations")
                state.fractionalSecond = loaded
                return loaded
            }
        }
    }

    static func seconds(_ count: Double) -> String {
        String.localizedStringWithFormat(TemplateCache.shared.fractionalSecondTemplate(), count)
    }

    static func format(_ count: some BinaryInteger, _ kind: Kind) -> String {
        String.localizedStringWithFormat(TemplateCache.shared.template(for: kind), Int64(count))
    }
}

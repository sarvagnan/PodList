import Foundation

/// iOS may launch the app solely to deliver a background session's events.
/// Keep each completion paired with its session and return it on the main actor.
@MainActor package final class AudioBackgroundEvents {
    package static let shared = AudioBackgroundEvents()
    private var handlers: [String: [() -> Void]] = [:]
    private var finished: Set<String> = []

    package func register(_ identifier: String, completion: @escaping () -> Void) {
        if finished.remove(identifier) != nil { completion(); return }
        handlers[identifier, default: []].append(completion)
    }

    func finish(_ identifier: String) {
        guard let waiting = handlers.removeValue(forKey: identifier) else {
            finished.insert(identifier)
            return
        }
        for completion in waiting { completion() }
    }

    /// An older Library may already have disconnected before the wake arrived.
    package func abandon(_ identifier: String) {
        finished.remove(identifier)
        for completion in handlers.removeValue(forKey: identifier) ?? [] { completion() }
    }
}

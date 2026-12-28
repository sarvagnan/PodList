import PodListCore
#if os(macOS)
import AppKit

/// The Add sheet stays open until its own Play Now succeeds. Carry its window
/// with that pick, even if another window becomes key before the rules answer.
@MainActor final class PlayingQuestionSheet {
    @TaskLocal static var current: PlayingQuestionSheet?
    private(set) weak var window: NSWindow?
    weak var playing: PlayingDevice?

    init(window: NSWindow?) { self.window = window }

    func cancel() {
        window = nil
        if let playing, playing.questionSheet === self { playing.choose(.cancel) }
        playing = nil
    }
}
#elseif os(iOS)
import UIKit
#endif

/// Shows the question on Play in front of whatever is open: a sheet can be, and any window.
@MainActor final class PlayingQuestionPanel {
    private weak var playing: PlayingDevice?

    init(for playing: PlayingDevice) {
        self.playing = playing
        playing.canShowQuestion = { [weak self] in self?.front != nil }
        playing.showQuestion = { [weak self] in self?.show($0) }
    }

    private func show(_ question: PlayingDevice.Question?) {
        close()
        guard let question else { return }
        guard let front else { playing?.choose(.cancel); return }
        open(question, in: front)
    }

    #if os(macOS)
    private var alert: NSAlert?
    private weak var owner: NSWindow?

    private var front: NSWindow? {
        guard !NSApp.isHidden else { return nil }
        if let sheet = playing?.questionSheet {
            guard let window = sheet.window, window.isVisible else { return nil }
            return window
        }
        let window = NSApp.keyWindow ?? NSApp.mainWindow ?? NSApp.orderedWindows.first { $0.isVisible && $0.canBecomeMain }
        guard let window, window.isVisible, !window.isMiniaturized else { return nil }
        return Self.sheetOwner(of: window)
    }

    /// Queue behind unrelated dialogs. Only a sheet waiting on this pick
    /// presents its own playback question.
    static func sheetOwner(of window: NSWindow) -> NSWindow {
        var owner = window
        while let parent = owner.sheetParent { owner = parent }
        return owner
    }

    private func open(_ question: PlayingDevice.Question, in window: NSWindow) {
        let alert = NSAlert()
        alert.messageText = question.title
        alert.informativeText = question.message
        for answer in question.answers {
            let button = alert.addButton(withTitle: answer.title)
            if answer.choice == .cancel { button.keyEquivalent = "\u{1b}" }
        }
        self.alert = alert
        owner = window
        alert.beginSheetModal(for: window) { [weak self] response in
            guard let self, self.alert === alert else { return }
            self.alert = nil
            let index = response.rawValue - NSApplication.ModalResponse.alertFirstButtonReturn.rawValue
            self.playing?.choose(question.answers.indices.contains(index) ? question.answers[index].choice : .cancel)
        }
    }

    private func close() {
        guard let alert else { return }
        self.alert = nil
        // The question can expire while it is still queued.
        owner?.endSheet(alert.window)
        owner = nil
    }
    #elseif os(iOS)
    private weak var alert: UIAlertController?

    private var front: UIViewController? {
        let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.filter { $0.activationState == .foregroundActive }
        let windows = scenes.flatMap(\.windows)
        guard var top = (windows.first(where: \.isKeyWindow) ?? windows.first)?.rootViewController else { return nil }
        while let next = top.presentedViewController, !next.isBeingDismissed { top = next }
        return top
    }

    private func open(_ question: PlayingDevice.Question, in front: UIViewController) {
        let alert = UIAlertController(title: question.title, message: question.message, preferredStyle: .alert)
        for answer in question.answers {
            let action = UIAlertAction(title: answer.title, style: answer.choice == .cancel ? .cancel : .default) { [weak self] _ in
                self?.alert = nil
                self?.playing?.choose(answer.choice)
            }
            alert.addAction(action)
            if alert.preferredAction == nil { alert.preferredAction = action }
        }
        self.alert = alert
        front.present(alert, animated: true)
    }

    private func close() {
        alert?.presentingViewController?.dismiss(animated: true)
        alert = nil
    }
    #else
    private var front: AnyObject? { nil }
    private func open(_ question: PlayingDevice.Question, in front: AnyObject) {}
    private func close() {}
    #endif
}

#if os(macOS)
import AppKit
import Testing
import PodListData
import PodListDomain
@testable import PodListUI

@MainActor
private final class DraftFieldEditor: NSTextView {
    private let manager = UndoManager()
    override var undoManager: UndoManager? { manager }

    func replaceDraft(with text: String) {
        let previous = string
        manager.registerUndo(withTarget: self) { editor in
            MainActor.assumeIsolated { editor.replaceDraft(with: previous) }
        }
        string = text
    }
}

@MainActor @Test func textUndoMenuTracksTypingAndReleasesTheCommandWhenEditingEnds() async throws {
    let field = DraftFieldEditor()
    let manager = try #require(field.undoManager)
    manager.groupsByEvent = false
    @MainActor final class EditorBox { var editor: NSTextView? }
    let box = EditorBox()
    let menu = MacTextUndo(editor: { box.editor })
    func settleMenu() async {
        await withCheckedContinuation { continuation in
            DispatchQueue.main.async { continuation.resume() }
        }
    }

    #expect(menu.state == nil)
    box.editor = field
    NotificationCenter.default.post(name: NSControl.textDidBeginEditingNotification, object: nil)
    await settleMenu()
    #expect(menu.state?.canUndo == false)
    #expect(menu.perform())

    manager.beginUndoGrouping()
    field.replaceDraft(with: "Tour draft")
    NotificationCenter.default.post(name: NSControl.textDidChangeNotification, object: nil)
    manager.endUndoGrouping()
    await settleMenu()
    #expect(menu.state?.canUndo == true)
    #expect(menu.perform())
    #expect(field.string.isEmpty)
    #expect(menu.state?.canRedo == true)
    #expect(menu.perform(redo: true))
    #expect(field.string == "Tour draft")

    box.editor = nil
    NotificationCenter.default.post(name: NSControl.textDidEndEditingNotification, object: nil)
    await settleMenu()
    #expect(menu.state == nil)
    #expect(!menu.perform())
}

@MainActor @Test func historyMenuDisablesRedoUntilThePreviousReversalFinishes() async throws {
    let db = try await fixtureDatabase()
    weak var current: PlaylistEditingModel?
    var checked = false
    let editing = PlaylistEditingModel(database: db, drafts: PlaylistDrafts(scope: UUID().uuidString), changed: {
        guard let current, current.history.redo != nil else { return }
        let redo = EditHistoryMenuAction(redo: true, text: nil, editing: current)
        #expect(current.busy)
        #expect(!redo.isEnabled)
        checked = true
    })
    current = editing
    try #require(await editing.setStar(["a"], starred: true))
    await editing.reverse()
    #expect(checked)
    let redo = EditHistoryMenuAction(redo: true, text: nil, editing: editing)
    #expect(redo.isEnabled)
    editing.endSession()
    #expect(!redo.isEnabled)
}
#endif

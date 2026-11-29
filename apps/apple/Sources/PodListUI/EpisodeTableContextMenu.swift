#if os(macOS)
import AppKit
import SwiftUI

struct EpisodeTableContextMenu: ViewModifier {
    let list: EpisodeListProjection
    let library: LibraryModel
    let app: ApplicationModel
    let presentation: PlaylistPresentation
    let activate: (Set<String>) -> Void

    func body(content: Content) -> some SwiftUI.View {
        content.contextMenu(forSelectionType: String.self) { targets in
            if let editing = app.editing {
                EpisodeActionItems(ids: list.selectedRows(targets).map(\.id), library: library,
                                   editing: editing, presentation: presentation, app: app)
                    .disabled(targets.isEmpty || editing.busy)
            }
        } primaryAction: { activate($0) }
    }

    func nativeItems(for targets: Set<String>, origin: EditOrigin?) -> Presentation? {
        guard let editing = app.editing else { return nil }
        let commands = EpisodeMenuActions(ids: list.selectedRows(targets).map(\.id), library: library,
                                          editing: editing, presentation: presentation, app: app, origin: origin)
        return Presentation(items: commands.items,
                            enabled: !targets.isEmpty && !editing.busy)
    }

    @MainActor struct Presentation {
        let items: [EpisodeMenuItem]
        var enabled = true

        func nativeMenu(anchor: NSView) -> NSMenu? {
            guard !items.isEmpty else { return nil }
            return Self.makeMenu(items, enabled: enabled, anchor: anchor)
        }

        private static func makeMenu(_ actions: [EpisodeMenuItem], enabled: Bool, anchor: NSView) -> NSMenu {
            let menu = NSMenu()
            menu.autoenablesItems = false
            for action in actions {
                switch action {
                case let .button(title, available, _, perform):
                    menu.addItem(ActionItem(title, enabled: enabled && available, perform: perform))
                case let .submenu(title, available, children):
                    let item = NSMenuItem(title: title, action: nil, keyEquivalent: "")
                    item.submenu = makeMenu(children, enabled: enabled && available, anchor: anchor)
                    item.isEnabled = enabled && available
                    menu.addItem(item)
                case let .share(url):
                    menu.addItem(ActionItem("Share Episode…", enabled: enabled && url != nil) { [weak anchor] in
                        guard let anchor, let url else { return }
                        NSSharingServicePicker(items: [url]).show(relativeTo: anchor.bounds, of: anchor, preferredEdge: .minY)
                    })
                case .divider:
                    menu.addItem(.separator())
                }
            }
            return menu
        }
    }

    @MainActor private final class ActionItem: NSMenuItem {
        let perform: () -> Void

        init(_ title: String, enabled: Bool, perform: @escaping () -> Void) {
            self.perform = perform
            super.init(title: title, action: #selector(invoke), keyEquivalent: "")
            target = self
            isEnabled = enabled
        }

        required init(coder: NSCoder) { fatalError("init(coder:) has not been implemented") }

        @objc private func invoke() { perform() }
    }
}
#endif

import AppKit

/// Every command has an explicit target. GPUI 0.3's application delegate
/// validates nil-target commands against its own action table. With a native
/// menu that table is empty, and validation can take the same lock twice.
@MainActor final class ClientMenu: NSObject {
    private var performCommand: ((String) -> Void)?

    @objc private func run(_ item: NSMenuItem) {
        guard let action = item.representedObject as? String else { return }
        switch action {
        case "hide": NSApp.hide(nil)
        case "close": NSApp.keyWindow?.performClose(nil)
        case "undo:", "redo:":
            if let editor = NSApp.keyWindow?.firstResponder as? NSTextView {
                if action == "undo:" { editor.undoManager?.undo() } else { editor.undoManager?.redo() }
            } else {
                performCommand?(String(action.dropLast()))
            }
        case "cut:", "copy:", "paste:", "selectAll:":
            if action == "selectAll:", NSApp.keyWindow?.title == "PodList",
               !(NSApp.keyWindow?.firstResponder is NSText) {
                performCommand?("selectAll")
                return
            }
            // Resolve the native responder only when the command is invoked.
            let selector = NSSelectorFromString(action)
            if let target = NSApp.target(forAction: selector), (target as AnyObject) !== NSApp.delegate {
                NSApp.sendAction(selector, to: target, from: item)
            }
        default: performCommand?(action)
        }
    }

    func install(_ perform: @escaping (String) -> Void) {
        performCommand = perform
        let bar = NSMenu()
        bar.autoenablesItems = false
        func menu(_ title: String) -> NSMenu {
            let sub = NSMenu(title: title)
            // AppKit also inserts system commands when it installs the menu.
            sub.autoenablesItems = false
            bar.addItem(withTitle: title, action: nil, keyEquivalent: "").submenu = sub
            return sub
        }
        func item(_ menu: NSMenu, _ title: String, _ key: String, _ action: String) {
            let entry = menu.addItem(withTitle: title, action: #selector(run(_:)), keyEquivalent: key)
            entry.target = self
            entry.representedObject = action
        }
        let app = menu("PodList")
        item(app, "Settings…", ",", "settings")
        app.addItem(.separator())
        item(app, "Hide PodList", "h", "hide")
        item(app, "Quit PodList", "q", "quit")
        let library = menu("Library")
        item(library, "New Playlist…", "n", "new")
        item(library, "Add Podcasts…", "d", "subscribe")
        item(library, "Find…", "f", "find")
        item(library, "Search All Episodes…", "F", "globalSearch")
        item(library, "Import OPML…", "", "import")
        item(library, "Export OPML…", "", "export")
        item(library, "Refresh", "r", "sync")
        item(library, "Listening Stats", "", "stats")
        library.addItem(.separator())
        item(library, "Close Window", "w", "close")
        let edit = menu("Edit")
        item(edit, "Undo Library Edit", "", "undo")
        item(edit, "Redo Library Edit", "", "redo")
        edit.addItem(.separator())
        for (label, key, selector) in [("Undo", "z", "undo:"), ("Redo", "Z", "redo:"), ("Cut","x","cut:"),
                                       ("Copy","c","copy:"), ("Paste","v","paste:"), ("Select All","a","selectAll:")] {
            item(edit, label, key, selector)
        }
        let view = menu("View")
        item(view, "Toggle Sidebar", "s", "sidebar")
        view.items.last?.keyEquivalentModifierMask = [.control, .command]
        item(view, "Toggle Inspector", "i", "inspector")
        view.items.last?.keyEquivalentModifierMask = [.option, .command]
        item(view, "Back", "[", "back")
        item(view, "Forward", "]", "forward")
        let playback = menu("Controls")
        item(playback, "Play or Pause", "", "toggle")
        item(playback, "Stop", ".", "stop")
        item(menu("Help"), "Getting Started", "", "guide")
        NSApp.mainMenu = bar
        #if DEBUG || PODLIST_UI_TOUR
        if Bundle.main.bundleIdentifier?.hasPrefix("app.podlist.uitour.gpui.") == true {
            for menu in bar.items.compactMap(\.submenu) {
                precondition(menu.items.filter { $0.action == #selector(run(_:)) }.allSatisfy { $0.target === self })
                menu.update()
            }
            print("Validated native menus")
        }
        #endif
    }
}

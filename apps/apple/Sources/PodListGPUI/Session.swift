import AppKit
import Foundation
import Observation
import PodListAutomation
import PodListData
import PodListDomain
import PodListUI
import SwiftUI

public typealias Receive = @convention(c) (UnsafePointer<CChar>) -> Void

@MainActor private var current: ClientSession?
// Launch Services can deliver URLs before GPUI enters the app.run callback.
@MainActor private var launchURLs = [Request]()

@_cdecl("podlist_open")
@MainActor public func openClient(_ receive: @escaping Receive) {
    let id = Bundle.main.bundleIdentifier ?? ""
    #if DEBUG || PODLIST_UI_TOUR
    let testing = (try? ApplicationStorage.directory()) != nil
    #else
    let testing = false
    #endif
    guard id == "app.podlist.gpui" || (id.hasPrefix("app.podlist.uitour.gpui.") && testing) else {
        receive(#"{"kind":"error","message":"Launch PodList GPUI from its application bundle."}"#)
        return
    }
    let session = ClientSession(receive)
    current = session
    for url in launchURLs { session.submit(url) }
    launchURLs.removeAll()
}

@_cdecl("podlist_send")
@MainActor public func sendCommand(_ bytes: UnsafePointer<CChar>) {
    guard let command = try? JSONDecoder().decode(Request.self, from: Data(String(cString: bytes).utf8)) else { return }
    if let current { current.submit(command) }
    else if command.action == "open" { launchURLs.append(command) }
}

struct Request: Decodable {
    let action: String
    let id: String
    let value: String
    let number: Double
}

@MainActor final class ClientSession {
    let app = ApplicationModel()
    private let menu = ClientMenu()
    private let textSize = MacTextSizePreference()
    private var covers: [String: Task<Void, Never>] = [:]
    let receive: Receive
    init(_ receive: @escaping Receive) { self.receive = receive }
    private var pending: Task<Void, Never>?
    private var closed = false
    private var incoming: [String] = []
    private var scope = "all", key = "", query = "", selected = ""
    private var selectedIndex = 0
    private var generation: UInt64 = 0
    private var order: EpisodeOrder?
    private var reads: [Int: Task<Void, Never>] = [:]
    private var notesTask: Task<Void, Never>?
    private var panels: [String: NSWindow] = [:]
    private var lastLibrary: LibraryModel?
    private var reload: Task<Void, Never>?

    func emit(_ fields: [String: Any]) {
        guard !closed, let data = try? JSONSerialization.data(withJSONObject: fields) else { return }
        String(decoding: data, as: UTF8.self).withCString { receive($0) }
    }

    // Keep edits ordered across actor suspension points. A network refresh must
    // never delay Pause, seeking or local navigation.
    func submit(_ command: Request) {
        // A fast drag supersedes reads while the edits queue is suspended.
        if command.action == "range" || command.action == "cancelRange" {
            guard let order, order.generation == UInt64(command.id), !closed else { return }
            let start = Int(command.number)
            guard start >= 0 && start < order.count else { return }
            reads.removeValue(forKey: start)?.cancel()
            if command.action == "range" { requestRows(order, start: start) }
            return
        }
        let previous = pending
        pending = Task {
            await previous?.value
            guard !closed else { return }
            await run(command)
        }
    }

    private func run(_ c: Request) async {
        let id = c.id, value = c.value, player = app.playback, edit = app.editing
        switch c.action {
        case "start":
            menu.install { [weak self] action in
                self?.submit(Request(action: action, id: "", value: "", number: 0))
            }
            app.automation.start()
            observe()
            observePlayer()
            Task { await app.start() }
            return
        case "find":
            prompt(["view", "playlist", "podcast"].contains(scope) ? "filter" : "search", query)
            return
        case "globalSearch": prompt("search", query); return
        case "selectAll": emit(["kind": "selectall"]); return
        case "sidebar", "inspector": emit(["kind":c.action]); return
        case "back", "forward":
            let back = c.action == "back"
            guard let destination = back ? prior.popLast() : later.popLast() else { return }
            if back { later.append(location) } else { prior.append(location) }
            navigate(destination.scope, destination.key, text: destination.query, remember: false)
            selected = destination.selected
        case "new": prompt("create", ""); return
        case "guide":
            let content = app.hostedGuide(add: { [weak self] in self?.showDiscovery() },
                                          close: { [weak self] in self?.panels["Getting Started"]?.close() })
            show("Getting Started", content, 500, 520)
            return
        case "cover":
            guard let url = URL(string: id), ["http","https"].contains(url.scheme?.lowercased() ?? ""),
                  covers[id] == nil else { return }
            covers[id] = Task {
                let image = await app.coverPNG(url)
                guard !Task.isCancelled else { return }
                covers[id] = nil
                emit(["kind":"artwork", "url":id, "png":image?.base64EncodedString() ?? ""])
            }
            return
        case "standalone": await app.startStandalone()
        case "connect":
            app.acceptAddress(value)
            Task { await app.connect() }
            return
        case "sync": Task { await app.sync(forceRefresh: true) }; return
        case "quit":
            reload?.cancel(); invalidateOrder(); notesTask?.cancel()
            app.automation.stop()
            await app.shutdownPlayback()
            emit(["kind": "closed"])
            closed = true
            return
        case "browse":
            let previous = selected
            navigate(id, value)
            // A saved View may include the inspected Episode anywhere in its order.
            if id == "view" { selected = previous }
            if id == "playlist", let playlist = app.library?.state.playlists.first(where: { $0.id == value }),
               let index = playlist.entries.firstIndex(where: { $0.episodeId == playlist.cursor }) {
                selectedIndex = index
            }
        case "activate":
            _ = await edit?.edit([.setActivePlaylist(playlistId: id)], name: "Switch Playlist", reload: true)
        case "file":
            guard !value.isEmpty else { return }
            let address = URL(fileURLWithPath: value).absoluteString
            if app.library == nil { incoming.append(address); return }
            await openDestination(address)
        case "open":
            if app.library == nil { incoming.append(value); return }
            await openDestination(value)
        case "copy":
            NSPasteboard.general.clearContents()
            NSPasteboard.general.setString(PodListLink.episode(id).url.absoluteString, forType: .string)
            return
        case "import":
            UserDefaults.standard.set("playlists", forKey: "PodList.settingsPane")
            show("Settings", PodListSettings(app: app), 640, 640)
            LibraryFileActions.importOPML(app); return
        case "export": LibraryFileActions.exportOPML(app); return
        case "stop": player?.stop(); return
        case "filter": navigate(scope, key, text: value)
        case "batch":
            guard let order, let edit, let batch = try? JSONDecoder().decode(Batch.self, from: Data(value.utf8)),
                  let ids = try? await order.resolve(batch), !ids.isEmpty,
                  self.order?.generation == order.generation, edit === app.editing else {
                emit(["kind":"error", "message":"The list changed. Select the episodes again."]); return
            }
            switch id {
            case "star": _ = await edit.setStar(ids, starred: true)
            case "unstar": _ = await edit.setStar(ids, starred: false)
            case "played": _ = await edit.markPlayed(ids, played: true)
            case "unplayed": _ = await edit.markPlayed(ids, played: false)
            case "add", "next":
                _ = await edit.add(ids, to: batch.target.isEmpty ? nil : batch.target,
                                   placement: id == "next" ? .next : .last, preserveActiveCursor: true)
            case "remove" where scope == "playlist": await edit.remove(ids, playlistID: key)
            case "move" where scope == "playlist" && query.isEmpty:
                if let boundary = batch.boundary, (0...order.count).contains(boundary) {
                    await edit.move(Set(ids), playlistID: key, to: boundary)
                }
            case "up", "down":
                if scope == "playlist" && query.isEmpty { await edit.move(Set(ids), playlistID: key, down: id == "down") }
            default: return
            }
        case "search": navigate("all", "", text: value)
        case "select":
            guard order?.generation == UInt64(value) else { return }
            selected = id
            selectedIndex = Int(c.number)
            notesTask?.cancel()
            notesTask = Task { await loadNotes() }
            return
        case "play":
            if player?.display?.episodeID == id && (value.isEmpty || player?.display?.playlistID == value) {
                player?.toggle()
            } else if !value.isEmpty {
                _ = await edit?.playFromHere(playlistID: value, episodeID: id)
            } else { player?.playNow(id) }
        case "toggle": player?.toggle(); return
        case "skip": player?.skip(c.number); return
        case "seek": player?.seek(c.number); return
        case "speed": player?.setSpeed(c.number); return
        case "chapter": player?.chapter(Int(c.number)); return
        case "sleep":
            if c.number == 0 { player?.setSleep(nil) }
            else if c.number < 0 { player?.setSleep(.episodeEnd) }
            else { player?.sleepAfter(minutes: c.number) }
            return
        case "star": _ = await edit?.setStar([id], starred: c.number == 1)
        case "played": _ = await edit?.markPlayed([id], played: c.number == 1)
        case "create":
            if let created = await edit?.create(name: value) { navigate("playlist", created) }
        case "rename": _ = await edit?.rename(id, name: value)
        case "add":
            _ = await edit?.add([id], to: value.isEmpty ? nil : value,
                                placement: c.number == 1 ? .next : .last, preserveActiveCursor: true)
        case "remove": await edit?.remove([id], playlistID: value)
        case "move": await edit?.move([id], playlistID: value, down: c.number == 1)
        case "undo": await app.libraryEditing?.undo()
        case "redo": await app.libraryEditing?.redo()
        case "download": app.download(id)
        case "removeDownload": app.removeDownload(id)
        case "link":
            if let url = URL(string: value), ["https", "http"].contains(url.scheme?.lowercased() ?? "") {
                NSWorkspace.shared.open(url)
            }
            return
        case "prompt": prompt(id, value); return
        case "settings": show("Settings", PodListSettings(app: app), 640, 640); return
        case "stats": show("Listening", ListeningStatsScreen(app: app), 760, 660); return
        case "subscribe": showDiscovery(); return
        case "tools":
            let destination: Destination = switch id {
            case "playlist": .playlist(value)
            case "podcast": .subscription(value)
            case "view": .view(value)
            case "trash": .trash
            default: .views
            }
            show("Library", PodListWindow(app: app, initialDestination: destination), 1120, 740)
            return
        default: return
        }
        schedule()
    }

    private struct Location {
        let scope, key, query, selected: String
    }
    private var prior = [Location](), later = [Location]()
    private var location: Location { Location(scope: scope, key: key, query: query, selected: selected) }

    private func navigate(_ next: String, _ target: String, text: String = "", remember: Bool = true) {
        if remember, (scope,key,query) != (next,target,text) {
            if prior.count >= 100 { prior.removeFirst() }
            prior.append(location)
            later.removeAll()
        }
        invalidateOrder()
        notesTask?.cancel()
        scope = next; key = target; query = text; selectedIndex = 0; selected = ""
    }

    private func showDiscovery() {
        let content = app.hostedDiscovery(open: { [weak self] id in
            self?.panels["Add Podcasts"]?.close()
            self?.navigate("podcast", id)
            self?.schedule()
        }, close: { [weak self] in self?.panels["Add Podcasts"]?.close() })
        show("Add Podcasts", content, 740, 620)
    }

    private func openDestination(_ raw: String) async {
        guard let url = URL(string: raw), let library = app.library else { return }
        if url.isFileURL && url.pathExtension.lowercased() == "opml" {
            await app.libraryEditing?.selectOPMLFile(url)
            UserDefaults.standard.set("playlists", forKey: "PodList.settingsPane")
            show("Settings", PodListSettings(app: app), 640, 640)
            return
        }
        guard let link = PodListLink(url: url) else { return }
        switch link {
        case .episode(let id) where (try? await app.database?.episodeStore.containsInLibrary(id)) == true:
            guard app.library === library else { return }
            navigate("all", ""); selected = id
        case .view(let id) where library.state.views.contains(where: { $0.id == id }): navigate("view", id)
        case .playlist(let id) where library.state.playlists.contains(where: { $0.id == id }): navigate("playlist", id)
        case .podcast(let feed):
            if let item = library.subscriptions.first(where: { $0.feedUrl == feed }) { navigate("podcast", item.id); return }
            fallthrough
        default: emit(["kind":"error", "message":"This item is unavailable in the current Library."])
        }
    }

    private func openWindow(_ id: String) {
        switch id {
        case "library":
            if let active = app.library?.state.activePlaylistId {
                navigate("playlist", active)
                schedule()
                NSApp.windows.first { $0.title == "PodList" }?.makeKeyAndOrderFront(nil)
            }
        case "add-podcasts": showDiscovery()
        case "getting-started", "listening-stats":
            submit(Request(action: id == "getting-started" ? "guide" : "stats", id: "", value: "", number: 0))
        default: break
        }
    }

    private func show(_ name: String, _ content: some SwiftUI.View, _ width: CGFloat, _ height: CGFloat) {
        if let window = panels[name], window.isVisible {
            window.makeKeyAndOrderFront(nil)
            return
        }
        let hosted = content.macTextSize(textSize).environment(\.hostedOpenWindow, HostedWindowAction { [weak self] id in self?.openWindow(id) })
        let window = NSWindow(contentViewController: NSHostingController(rootView: hosted))
        window.title = name
        window.isReleasedWhenClosed = false
        window.setContentSize(NSSize(width: width, height: height))
        window.center()
        panels[name] = window
        #if DEBUG
        if Bundle.main.bundleIdentifier?.hasPrefix("app.podlist.uitour.gpui.") == true {
            window.contentView?.layoutSubtreeIfNeeded()
            print("Hosted " + name)
            return
        }
        #endif
        window.makeKeyAndOrderFront(nil)
    }

    private func prompt(_ action: String, _ initial: String) {
        guard let window = NSApp.keyWindow else { return }
        let alert = NSAlert()
        let labels = ["filter":"Find in this list", "search": "Search Episodes", "connect": "Connect to PodList", "create": "New Playlist", "rename": "Rename Playlist"]
        alert.messageText = labels[action] ?? action
        let input = NSTextField(frame: NSRect(x: 0, y: 0, width: 350, height: 26))
        input.placeholderString = action == "connect" ? "https://…" : alert.messageText
        input.stringValue = initial
        let pairing = NSSecureTextField(frame: input.frame)
        pairing.placeholderString = "Pairing code (or paste link above)"
        if action == "connect" {
            input.placeholderString = "Server or pairing link"
            let stack = NSStackView(views: [input, pairing])
            stack.orientation = .vertical
            stack.frame = NSRect(x: 0, y: 0, width: 350, height: 62)
            input.widthAnchor.constraint(equalToConstant: 350).isActive = true
            pairing.widthAnchor.constraint(equalToConstant: 350).isActive = true
            alert.accessoryView = stack
        } else { alert.accessoryView = input }
        alert.addButton(withTitle: ["filter":"Find", "search":"Search", "create":"Create", "rename":"Rename"][action] ?? "Connect")
        alert.addButton(withTitle: "Cancel")
        alert.window.initialFirstResponder = input
        let target = key
        alert.beginSheetModal(for: window) { [weak self] result in
            guard result == .alertFirstButtonReturn else { return }
            if action == "connect" { self?.app.pairingInput = pairing.stringValue }
            self?.submit(Request(action: action, id: target, value: input.stringValue.trimmingCharacters(in: .whitespacesAndNewlines), number: 0))
        }
    }

    private func observePlayer() {
        guard !closed else { return }
        withObservationTracking {
            let p = app.playback?.display
            let chapterList: [[String: Any]] = (p?.chapters ?? []).map { ["start": $0.start, "title": $0.title] }
            emit(["chapter_list": chapterList, "kind": "player", "title": p?.title ?? "", "podcast": p?.podcast ?? "",
                  "id": p?.episodeID ?? "", "key": p?.playlistID ?? "", "playing": p?.playing ?? false,
                  "buffering": p?.buffering ?? false, "position": p?.position ?? 0, "duration": p?.duration ?? 0,
                  "art": p?.artwork?.absoluteString ?? "", "speed": p?.speed ?? 1, "sleep": p?.sleep != nil, "chapters": p?.chapters.count ?? 0,
                  "error": app.playback?.error ?? ""])
        } onChange: { [weak self] in Task { @MainActor in self?.observePlayer() } }
    }

    private func observe() {
        guard !closed else { return }
        withObservationTracking {
            _ = app.library?.snapshot
            _ = app.downloadStatuses
            _ = app.syncError; _ = app.syncing; _ = app.lastSync
            _ = app.starting; _ = app.connecting; _ = app.connectionError
            _ = app.libraryEditing?.error; _ = app.editing?.error; _ = app.downloadError
        } onChange: { [weak self] in Task { @MainActor in self?.observe() } }
        schedule()
    }

    private func schedule() {
        reload?.cancel()
        reload = Task {
            do {
                try await Task.sleep(for: .milliseconds(30))
                try await refresh()
            } catch {
                if !Task.isCancelled { emit(["kind": "error", "message": error.localizedDescription]) }
            }
        }
    }

    private func loadNotes() async {
        let id = selected
        guard !id.isEmpty, let db = app.database else { return }
        do {
            let detail = try await db.episodeStore.detail(id).value
            guard !Task.isCancelled, selected == id, db === app.database else { return }
            emit(["kind": "notes", "id": id, "notes": Presentation.plainShowNotes(detail?.episode.description ?? "")])
        } catch { if !Task.isCancelled { emit(["kind":"error", "message":error.localizedDescription]) } }
    }

    private func refresh() async throws {
        if app.library !== lastLibrary {
            prior.removeAll(); later.removeAll()
            navigate("all", "", remember: false)
            lastLibrary = app.library
            covers.values.forEach { $0.cancel() }
            covers.removeAll()
            for name in ["Library", "Listening", "Add Podcasts"] { panels.removeValue(forKey: name)?.close() }
        }
        var result: [String:Any] = ["kind":"library", "busy":app.starting || app.connecting || app.syncing,
            "source":app.origin ?? (app.isStandalone ? "On this Mac" : ""),
            "error":app.connectionError ?? app.editing?.error ?? app.libraryEditing?.error ?? app.downloadError ?? app.syncError ?? ""]
        guard let library = app.library, let database = app.database else { emit(result); return }
        if !incoming.isEmpty {
            let urls = incoming; incoming.removeAll()
            for url in urls { submit(Request(action: "open", id: "", value: url, number: 0)) }
        }
        let state = library.state
        var items: [[String:Any]] = []
        for view in state.views { items.append(["scope":"view","key":view.id,"name":view.name]) }
        for list in state.playlists {
            items.append(["scope":"playlist","key":list.id,"name":list.name,"count":list.entries.count,"active":list.id == state.activePlaylistId])
        }
        for podcast in library.subscriptions {
            items.append(["scope":"podcast","key":podcast.id,"name":podcast.title])
        }
        let list: EpisodeListQuery?
        let match = items.first { ($0["key"] as? String) == key && ($0["scope"] as? String) == (scope == "history" ? "playlist" : scope) }
        switch scope {
        case "view" where match != nil:
            guard let view = state.views.first(where: { $0.id == key }) else { return }
            list = .view(view, now: Int64(Date().timeIntervalSince1970 * 1000), search: query.isEmpty ? nil : query)
        case "playlist" where match != nil: list = .playlist(key, search: query.isEmpty ? nil : query)
        case "downloads": list = nil
        case "history" where match != nil: list = .history(key)
        case "podcast" where match != nil: list = .podcast(key, search: query)
        default:
            if scope != "all" { navigate("all", "") }
            list = .search(query)
        }
        generation &+= 1
        let next = try await EpisodeOrder(store: database.episodeStore, list: list,
            downloads: list == nil ? app.downloadStatuses.keys.sorted() : [], generation: generation)
        try Task.checkCancellation()
        let previous = selected
        let index = try await next.index(of: previous, near: selectedIndex)
        let start = index / EpisodeOrder.block * EpisodeOrder.block
        let rows = try await next.rows(at: start)
        try Task.checkCancellation()
        guard let rows, previous == selected else { schedule(); return }
        invalidateOrder()
        order = next
        selectedIndex = index
        result["revision"] = next.revision ?? Int64(clamping: next.generation)
        result["generation"] = next.generation
        result["selection"] = index
        result["block"] = EpisodeOrder.block
        result["items"] = items
        result["scope"] = scope
        result["key"] = key
        result["query"] = query
        result["title"] = scope == "downloads" ? "Downloads" : match?["name"] ?? (query.isEmpty ? "All Episodes" : "Search · " + query)
        result["total"] = next.count
        result["offset"] = start
        result["rows"] = encode(rows)
        emit(result)
    }

    private func invalidateOrder() {
        for read in reads.values { read.cancel() }
        reads.removeAll()
        order = nil
    }

    private func requestRows(_ snapshot: EpisodeOrder, start: Int) {
        reads[start] = Task {
            defer { if !Task.isCancelled { reads[start] = nil } }
            do {
                let rows = try await snapshot.rows(at: start)
                try Task.checkCancellation()
                guard order?.generation == snapshot.generation else { return }
                guard let rows else { schedule(); return }
                emit(["kind":"rows", "generation":snapshot.generation, "offset":start, "rows":encode(rows)])
            } catch {
                if !Task.isCancelled {
                    emit(["kind":"rows", "generation":snapshot.generation, "offset":start,
                          "rows":[], "error":error.localizedDescription])
                }
            }
        }
    }

    private func encode(_ rows: [EpisodeSummary]) -> [[String:Any]] {
        rows.map { row in
            let download = app.downloadStatuses[row.id]
            return ["id":row.id, "title":row.title, "podcast":row.podcast,
                    "date":row.published.map { Date(timeIntervalSince1970: Double($0)/1000).formatted(date:.abbreviated,time:.omitted) } ?? "",
                    "duration":row.duration ?? 0, "position":row.entryPosition ?? 0,
                    "played":row.played, "starred":row.starred, "cursor":row.isCursor,
                    "art":row.artworkURL ?? "", "url":row.shareURL ?? "", "download":download?.phase.rawValue ?? ""]
        }
    }
}

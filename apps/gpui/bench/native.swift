// Compiled into the isolated release build only. Observe the actual SwiftUI
// inspector heading after layout, independently of loading the show notes.
import AppKit
import PodListDomain
import SwiftUI

@MainActor enum DesktopTrial {
    static var title = ""
    static var stamp = 0.0
    static let scale = ProcessInfo.processInfo.environment["PODLIST_SCALE"].flatMap(Int.init)
    static var expectedCount: Int { scale ?? 500 }
    static var started = false
    static func heading(_ value: String) {
        if title != value { title = value; stamp = ProcessInfo.processInfo.systemUptime }
    }
    static func log(_ text: String) {
        FileHandle.standardOutput.write(Data((text + "\n").utf8))
    }
    static func pause(_ ms: Int) async {
        try? await Task.sleep(for: .milliseconds(ms))
    }
    static func expect(_ name: String, _ ready: () -> Bool) async {
        for _ in 0..<(scale == nil ? 1000 : 180000) {
            if ready() { return }
            await pause(10)
        }
        log("FAIL " + name + " inspector=" + title)
        exit(2)
    }
    static func findTable(_ view: NSView?) -> NSTableView? {
        if let table = view as? NSTableView, table.numberOfRows == expectedCount { return table }
        for child in view?.subviews ?? [] {
            if let table = findTable(child) { return table }
        }
        return nil
    }
    static var table: NSTableView? {
        for window in NSApp.windows {
            if let table = findTable(window.contentView) { return table }
        }
        return nil
    }
    static func measureScroll(_ table: NSTableView, _ count: Int) async {
        func ready(_ index: Int) -> Bool {
            guard table.rows(in: table.visibleRect).contains(index),
                  let cell = table.view(atColumn: 0, row: index, makeIfNecessary: false) as? NativeEpisodeTitleCell else { return false }
            return cell.label.stringValue.hasSuffix("— Episode \(index + 1)") && cell.bounds.width > 0
        }
        await expect("first title") { ready(0) }
        log("READY")
        await pause(1200)
        log("IDLE")
        await pause(300)
        var ms = [Double](), jumps = [Double]()
        let clock = ProcessInfo.processInfo
        for index in (1...24).map({ $0 * 8 }) + [200, count / 2, count - 200] {
            await pause(80)
            let start = clock.systemUptime
            table.scroll(NSPoint(x: 0, y: table.rect(ofRow: index).minY))
            table.layoutSubtreeIfNeeded()
            while !ready(index) || !ready(index + 7) {
                if clock.systemUptime - start > 10 {
                    log("FAIL scroll \(index) visible=\(table.rows(in: table.visibleRect))")
                    exit(10)
                }
                await pause(1)
            }
            let elapsed = 1000 * (clock.systemUptime - start)
            if index >= 200 { jumps.append(elapsed) }
            else if index > 32 { ms.append(elapsed) }
        }
        log("IDLE_END")
        log("RESULT " + String(decoding: try! JSONEncoder().encode(["ms": ms, "jumps": jumps]), as: UTF8.self))
        await pause(300)
    }
    static func run(_ app: ApplicationModel, _ window: WindowModel) async {
        guard !started else { return }
        started = true
        let env = ProcessInfo.processInfo.environment
        guard Bundle.main.bundleIdentifier == "app.podlist.uitour.desktopnative",
              let base = env["PODLIST_URL"], base.hasPrefix("http://127.0.0.1:") else { exit(3) }
        UserDefaults.standard.set(true, forKey: "PodList.inspectorVisible")
        await app.start()
        guard app.origin == nil || app.origin == base else { exit(4) }
        if env["PODLIST_MODE"] == "first" {
            // The fixture holds page two until this driver exits. Waiting for
            // connect() here would measure the entire catalogue.
            app.serverInput = base
            Task { await app.connect() }
            await expect("first View") {
                app.library?.state.views.contains { $0.id == "bench-catalogue" } == true
            }
            window.navigate(to: .view("bench-catalogue"))
            await expect("first page") { table != nil }
            guard let table, let playback = app.playback else { exit(11) }
            func populated(_ i: Int) -> NativeEpisodeTitleCell? {
                guard table.rows(in: table.visibleRect).contains(i),
                      let cell = table.view(atColumn: 0, row: i, makeIfNecessary: false) as? NativeEpisodeTitleCell,
                      !cell.liveEpisodeID.isEmpty, cell.label.stringValue.contains("— Episode "),
                      cell.bounds.width > 0 else { return nil }
                return cell
            }
            await expect("first title") { populated(0) != nil }
            table.scroll(NSPoint(x: 0, y: table.rect(ofRow: 8).minY))
            table.layoutSubtreeIfNeeded()
            await expect("first scroll") { populated(8) != nil && populated(15) != nil }
            guard let id = populated(8)?.liveEpisodeID, app.syncing else { exit(12) }
            log("USABLE \(table.numberOfRows)")
            playback.playNow(id)
            await expect("first playback") {
                playback.display?.episodeID == id && playback.display?.playing == true &&
                    (playback.display?.position ?? 0) > 0.1
            }
            log("STREAMING")
            exit(0)
        }
        if app.library == nil { app.serverInput = base; await app.connect() }
        if let count = scale {
            await expect("full catalogue") {
                app.library?.state.views.contains { $0.id == "bench-catalogue" } == true && !app.syncing
            }
            window.navigate(to: .view("bench-catalogue"))
            await expect("catalogue table") { table != nil }
            await measureScroll(table!, count)
            await app.shutdownPlayback()
            exit(0)
        }
        await expect("load " + (app.connectionError ?? "")) {
            app.library?.state.playlists.contains { $0.id == "large" && $0.entries.count == 500 } == true
        }
        guard let library = app.library, let playback = app.playback, let edits = app.editing else { exit(5) }
        if env["PODLIST_MODE"] == "handoff" {
            guard let queue = library.state.playlists.first(where: { $0.name == "From GPUI" }),
                  let first = queue.entries.first, queue.entries.count == 1, (22...26).contains(first.position),
                  queue.cursor == first.episodeId, library.state.activePlaylistId == queue.id else {
                log("FAIL Mac did not receive GPUI cursor"); exit(6)
            }
            playback.play()
            await expect("Mac resume") { playback.display?.episodeID == first.episodeId && playback.display?.playing == true && (22...28).contains(playback.display?.position ?? 0) }
            log("RESUMED \(playback.display!.position)")
            playback.seek(42); playback.pause()
            await playback.settle()
            guard await edits.rename(queue.id, name: "Via Mac") else { exit(7) }
            await app.sync()
            log("HANDOFF \(playback.display!.position)")
        } else {
            let list = library.state.playlists.first { $0.id == "large" }!
            window.navigate(to: .playlist("large"))
            await expect("500-entry table") { Self.table != nil }
            let table = Self.table!
            table.window?.makeFirstResponder(table)
            table.selectRowIndexes(IndexSet(integer: 0), byExtendingSelection: false)
            await expect("first inspector") { title == "Long Episode 001" }
            log("READY")
            await pause(1200)
            log("IDLE")
            await pause(2600)
            log("IDLE_END")
            playback.playEntry(playlist: list.id, episode: list.entries[0].episodeId)
            await expect("play") { playback.display?.playing == true && (playback.display?.position ?? 0) > 0.1 }
            await pause(700)
            log("PLAY")
            await pause(3400)
            log("PLAY_END")
            var times = [Double]()
            for i in 0..<24 {
                await pause(100)
                let down = i % 2 == 0
                let expected = down ? "Long Episode 002" : "Long Episode 001"
                let symbol = String(UnicodeScalar(down ? NSDownArrowFunctionKey : NSUpArrowFunctionKey)!)
                let key = NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: [], timestamp: 0,
                    windowNumber: table.window!.windowNumber, context: nil, characters: symbol, charactersIgnoringModifiers: symbol,
                    isARepeat: false, keyCode: down ? 125 : 126)!
                let start = ProcessInfo.processInfo.systemUptime
                table.keyDown(with: key)
                await expect("arrow \(i) index \(table.selectedRow)") { title == expected && stamp >= start }
                if i >= 4 { times.append(1000 * (stamp - start)) }
            }
            log("RESULT " + String(decoding: try! JSONEncoder().encode(["ms":times, "seconds":[playback.display?.position ?? 0]]), as: UTF8.self))
        }
        await app.shutdownPlayback()
        exit(0)
    }
}

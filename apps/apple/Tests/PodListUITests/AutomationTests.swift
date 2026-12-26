import Foundation
import Testing
import Darwin
import PodListData
import PodListDomain
import PodListAutomation
@testable import PodListUI

@MainActor private func automationFixture() async throws -> (LocalDatabase, ApplicationModel) {
    let db = try await fixtureDatabase()
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false, databaseFactory: { _ in db })
    // The fixture's addresses don't exist, so the real player reports a failure at any moment.
    app.makeAudio = { FakeAudio() }
    await app.startStandalone()
    return (db, app)
}

@MainActor @Test func automationDefaultsToActivePlaylistAndSharesUndoHistory() async throws {
    let (db, app) = try await automationFixture()
    defer { app.disconnect() }
    let id = try #require(await app.editing?.create(name: "Walk"))
    try await db.record(.setActivePlaylist(playlistId: id), at: 100)
    let value = try await app.actions.perform("add_episodes", arguments: ["episode_ids": ["a", "b"]])
    #expect(value["playlist_id"]?.string == id)
    #expect(value["undo"] == "Undo Play Last")
    #expect(try await db.loadState().playlists.first { $0.id == id }?.entries.map(\.episodeId) == ["a", "b"])
    await app.editing?.reverse()
    #expect(try await db.loadState().playlists.first { $0.id == id }?.entries.isEmpty == true)
    #expect(app.editing?.redoTitle == "Redo Play Last")
    _ = try await app.actions.perform("set_starred", arguments: ["episode_ids": ["a"], "starred": true])
    #expect(app.editing?.undoTitle == "Undo Star")
    await app.editing?.reverse()
    #expect(try await db.loadState().episodeStates["a"]?.starred != true)
}

@MainActor @Test func automationSearchUsesLibraryMatchingAndPaginates() async throws {
    let (_, app) = try await automationFixture()
    defer { app.disconnect() }
    let found = try await app.actions.perform("search_episodes", arguments: ["text": "bÉta science"])
    #expect(found["episodes"]?.array?.map { $0["id"]?.string } == ["b"])
    let notes = try await app.actions.perform("search_episodes", arguments: ["text": "notes", "limit": 1])
    #expect(notes["total"] == 3 && notes["has_more"] == true)
    let entries = try await app.actions.perform("list_episodes", arguments: ["playlist_id": "default"])
    #expect(entries["episodes"]?.array?.map { $0["id"]?.string } == ["b", "a", "pending"])
    let views = try await app.actions.perform("list_views")
    #expect(views["views"]?.array?.first?["count"] == 3)
    let now = try await app.actions.perform("now_playing")
    #expect(now["episode_id"] == "a" && now["position"] == 65)
    #expect(now["active_playlist"]?["id"] == "default")
}

@MainActor @Test func automationRejectsUnknownIDsArgumentsAndExcludedActions() async throws {
    let (db, app) = try await automationFixture()
    defer { app.disconnect() }
    let before = try await db.loadState()
    for (name, args): (String, JSONValue) in [
        ("add_episodes", ["episode_ids": ["missing"]]),
        ("add_episodes", ["episode_ids": ["a"], "playlist_id": "missing"]),
        ("add_episodes", ["episode_ids": ["a"], "placement": "now"]),
        ("set_starred", ["episode_ids": ["a"], "starred": "true"]),
        ("search_episodes", ["text": "a", "limit": -1]),
        ("list_episodes", ["playlist_id": "default", "view_id": "all"]),
        ("empty_trash", [:]), ("delete_playlist", [:]), ("unsubscribe", [:]), ("connect", [:])
    ] {
        await #expect(throws: AutomationFailure.self) { try await app.actions.perform(name, arguments: args) }
    }
    #expect(try await db.loadState() == before)
}

private func rpc(_ handler: MCPHandler, _ text: String) async throws -> JSONValue {
    let data = try #require(await handler.handle(Data(text.utf8)))
    return try JSONDecoder().decode(JSONValue.self, from: data)
}
private func modernRPC(_ handler: MCPHandler, _ method: String, params: [String: JSONValue] = [:],
                       version: String = MCPHandler.protocolVersion, capabilities: JSONValue = [:]) async throws -> JSONValue {
    var params = params
    params["_meta"] = ["io.modelcontextprotocol/protocolVersion": .string(version),
                       "io.modelcontextprotocol/clientCapabilities": capabilities]
    let request: JSONValue = ["jsonrpc": "2.0", "id": "request", "method": .string(method), "params": .object(params)]
    return try await rpc(handler, request.text())
}

private func expectModernResult(_ response: JSONValue) {
    #expect(response["result"]?["resultType"] == "complete")
    #expect(response["result"]?["_meta"]?["io.modelcontextprotocol/serverInfo"] == ["name": "PodList", "version": "0.1.0"])
}

private let discoveryLine = Data(#"{"jsonrpc":"2.0","id":1,"method":"server/discover","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}}}"#.utf8) + Data([10])

@MainActor @Test func mcpModernToolsWithoutInitializeAndToolErrors() async throws {
    let (_, app) = try await automationFixture()
    defer { app.disconnect() }
    let handler = MCPHandler(tools: AutomationActions.tools.reversed()) { name, args in try await app.actions.perform(name, arguments: args) }
    let list = try await modernRPC(handler, "tools/list")
    expectModernResult(list)
    let tools = try #require(list["result"]?["tools"]?.array)
    #expect(tools.count == 16 && list["id"] == "request")
    let names = tools.compactMap { $0["name"]?.string }
    #expect(names == names.sorted())
    #expect(list["result"]?["ttlMs"] == 300000 && list["result"]?["cacheScope"] == "private")
    for tool in tools {
        #expect(tool["name"]?.string != nil && tool["description"]?.string != nil)
        #expect(tool["inputSchema"]?["type"] == "object")
        #expect(tool["inputSchema"]?["properties"]?.object != nil)
        #expect(tool["inputSchema"]?["additionalProperties"] == false)
    }
    // A fresh handler can call a tool as its first request, without discovery or initialization.
    let fresh = MCPHandler(tools: AutomationActions.tools) { name, args in try await app.actions.perform(name, arguments: args) }
    let call = try await modernRPC(fresh, "tools/call", params: ["name": "set_starred", "arguments": ["episode_ids": ["a"], "starred": true]])
    expectModernResult(call)
    #expect(call["result"]?["isError"] == false)
    #expect(call["result"]?["structuredContent"]?["undo"] == "Undo Star")
    #expect(app.editing?.undoTitle == "Undo Star")
    let failure = try await modernRPC(handler, "tools/call", params: ["name": "add_episodes", "arguments": ["episode_ids": ["missing"]]])
    expectModernResult(failure)
    #expect(failure["result"]?["isError"] == true && failure["error"] == nil)
    #expect(try await modernRPC(handler, "tools/list") == list)
}

@Test func mcpDiscoveryAndUnsupportedVersions() async throws {
    let handler = MCPHandler(tools: []) { _, _ in [:] }
    let discovery = try await modernRPC(handler, "server/discover")
    expectModernResult(discovery)
    #expect(discovery["result"]?["supportedVersions"] == ["2026-07-28"])
    #expect(discovery["result"]?["capabilities"] == ["tools": ["listChanged": false]])
    #expect(discovery["result"]?["ttlMs"] == 300000 && discovery["result"]?["cacheScope"] == "private")
    for version in ["1900-01-01", "2025-11-25"] {
        let unsupported = try await modernRPC(handler, "tools/list", version: version)
        #expect(unsupported["error"] == ["code": -32022, "message": "Unsupported protocol version",
                                        "data": ["supported": ["2026-07-28"], "requested": .string(version)]])
    }
    // Neither a failed request nor earlier capabilities affect a later request.
    #expect(try await modernRPC(handler, "server/discover", capabilities: ["elicitation": [:]]) == discovery)
}

@Test func mcpRejectsLegacyInitializeAndMissingPerRequestMetadata() async throws {
    let handler = MCPHandler(tools: []) { _, _ in [:] }
    let response = try await rpc(handler, #"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"Example client","version":"1"}}}"#)
    #expect(response["error"]?["code"] == -32022)
    #expect(response["error"]?["data"] == ["supported": ["2026-07-28"], "requested": "2025-11-25"])
    #expect(response["error"]?["message"]?.string?.contains("PodList requires MCP 2026-07-28") == true)
    #expect(await handler.handle(Data(#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#.utf8)) == nil)
    for method in ["tools/list", "tools/call", "server/discover", "ping"] {
        let request: JSONValue = ["jsonrpc": "2.0", "id": 2, "method": .string(method)]
        #expect(try await rpc(handler, request.text())["error"]?["code"] == -32602)
    }
    expectModernResult(try await modernRPC(handler, "tools/list"))
    // Modern success never grants subsequent requests an implicit protocol version.
    #expect(try await rpc(handler, #"{"jsonrpc":"2.0","id":3,"method":"tools/list","params":{"_meta":{"io.modelcontextprotocol/clientCapabilities":{}}}}"#)["error"]?["code"] == -32602)
    for method in ["ping", "notifications/initialized", "missing"] {
        #expect(try await modernRPC(handler, method)["error"]?["code"] == -32601)
    }
}

@Test func mcpMalformedJSONEnvelopesMetadataAndArguments() async throws {
    let handler = MCPHandler(tools: AutomationActions.tools) { _, _ in [:] }
    #expect(try await rpc(handler, "{")["error"]?["code"] == -32700)
    for value in ["[]", "null", #"{"jsonrpc":"1.0","id":1,"method":"tools/list"}"#, #"{"jsonrpc":"2.0","id":true,"method":"tools/list"}"#] {
        #expect(try await rpc(handler, value)["error"]?["code"] == -32600)
    }
    for params in ["[]", #"{"_meta":[]}"#, #"{"_meta":{"io.modelcontextprotocol/protocolVersion":12}}"#,
                   #"{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28"}}"#,
                   #"{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":[]}}"#,
                   #"{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{},"io.modelcontextprotocol/clientInfo":{}}}"#] {
        #expect(try await rpc(handler, "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/list\",\"params\":\(params)}")["error"]?["code"] == -32602)
    }
    for params: [String: JSONValue] in [[:], ["name": "unknown"], ["name": "search_episodes", "arguments": []]] {
        #expect(try await modernRPC(handler, "tools/call", params: params)["error"]?["code"] == -32602)
    }
    #expect(try await modernRPC(handler, "tools/list", params: ["cursor": 12])["error"]?["code"] == -32602)
    #expect(try await modernRPC(handler, "missing")["error"]?["code"] == -32601)
    #expect(await handler.handle(Data(#"{"jsonrpc":"2.0","method":"missing"}"#.utf8)) == nil)
}

@Test func localSocketPermissionsLifecycleAndExclusiveOwnership() async throws {
    // /tmp stays below Darwin's 104-byte Unix socket path limit.
    let directory = URL(fileURLWithPath: "/tmp/podlist-" + UUID().uuidString)
    let url = directory.appendingPathComponent("mcp.sock")
    let server = LocalMCPServer(url: url) { MCPHandler(tools: []) { _, _ in [:] } }
    defer { server.stop(); try? FileManager.default.removeItem(at: directory) }
    try server.start()
    let attributes = try FileManager.default.attributesOfItem(atPath: url.path)
    #expect((attributes[.posixPermissions] as? NSNumber)?.intValue == 0o600)
    #expect((try FileManager.default.attributesOfItem(atPath: directory.path)[.posixPermissions] as? NSNumber)?.intValue == 0o700)
    let second = LocalMCPServer(url: url) { MCPHandler(tools: []) { _, _ in [:] } }
    #expect(throws: AutomationFailure.self) { try second.start() }
    try LocalSocket.removeStaleSocket(at: url) // A live owner must keep its socket.
    let fd = try LocalSocket.connect(to: url)
    defer { close(fd) }
    try LocalSocket.write(discoveryLine, to: fd)
    var timeout = timeval(tv_sec: 30, tv_usec: 0) // Only a hang needs it. The other tests can hold up an answer for seconds.
    _ = setsockopt(fd, SOL_SOCKET, SO_RCVTIMEO, &timeout, socklen_t(MemoryLayout<timeval>.size))
    var bytes = [UInt8](repeating: 0, count: 4096)
    let count = read(fd, &bytes, bytes.count)
    #expect(count > 0)
    if count > 0 {
        let reply = try JSONDecoder().decode(JSONValue.self, from: Data(bytes.prefix(count)))
        expectModernResult(reply)
        #expect(reply["result"]?["supportedVersions"] == ["2026-07-28"])
    }
    server.stop()
    #expect(!FileManager.default.fileExists(atPath: url.path))
    #expect(throws: AutomationFailure.self) { _ = try LocalSocket.connect(to: url) }
    try server.start() // lock and socket can be acquired again after quit
}

@MainActor @Test func mcpSettingsDefaultOffToggleClosesConnectionsAndPersistsPerMac() throws {
    let suite = "PodList.AutomationTests." + UUID().uuidString
    let defaults = try #require(UserDefaults(suiteName: suite))
    let directory = URL(fileURLWithPath: "/tmp/podlist-" + UUID().uuidString)
    let url = directory.appendingPathComponent("mcp.sock")
    let settings = AutomationSettings(defaults: defaults, socketURL: url) { _, _ in [:] }
    defer { settings.stop(); defaults.removePersistentDomain(forName: suite); try? FileManager.default.removeItem(at: directory) }
    #expect(!settings.isEnabled)
    settings.start()
    #expect(!FileManager.default.fileExists(atPath: url.path))
    #expect(throws: AutomationFailure.self) { _ = try LocalSocket.connect(to: url) }
    settings.setEnabled(true)
    #expect(settings.isEnabled && settings.error == nil)
    #expect(FileManager.default.fileExists(atPath: url.path))
    let fd = try LocalSocket.connect(to: url)
    defer { close(fd) }
    // A round trip ensures the connection has been accepted before disabling.
    try LocalSocket.write(discoveryLine, to: fd)
    var timeout = timeval(tv_sec: 30, tv_usec: 0) // Only a hang needs it. The other tests can hold up an answer for seconds.
    _ = setsockopt(fd, SOL_SOCKET, SO_RCVTIMEO, &timeout, socklen_t(MemoryLayout<timeval>.size))
    var bytes = [UInt8](repeating: 0, count: 4096)
    #expect(read(fd, &bytes, bytes.count) > 0)
    settings.setEnabled(false)
    #expect(!settings.isEnabled && settings.error == nil)
    #expect(!FileManager.default.fileExists(atPath: url.path))
    #expect(read(fd, &bytes, bytes.count) == 0)
    do {
        _ = try LocalSocket.connect(to: url)
        Issue.record("Disabled MCP accepted a connection")
    } catch {
        #expect(error.localizedDescription.contains("MCP is turned off in PodList Settings"))
        #expect(error.localizedDescription.contains("app is not running"))
    }
    settings.setEnabled(true)
    settings.stop() // Quit preserves the enabled preference.
    #expect(!FileManager.default.fileExists(atPath: url.path))
    let relaunched = AutomationSettings(defaults: defaults, socketURL: url) { _, _ in [:] }
    defer { relaunched.stop() }
    #expect(relaunched.isEnabled)
    relaunched.start()
    #expect(FileManager.default.fileExists(atPath: url.path))
    relaunched.setEnabled(false)
    let disabled = AutomationSettings(defaults: defaults, socketURL: url) { _, _ in [:] }
    #expect(!disabled.isEnabled)
    let config = try JSONDecoder().decode(JSONValue.self, from: Data(settings.clientConfiguration.utf8))
    #expect(config["mcpServers"]?["podlist"]?["command"] == .string(settings.bridgePath))
    #expect(config["mcpServers"]?["podlist"]?["args"] == nil)
}

@MainActor @Test func disabledMCPRemovesStaleSocketsWithoutRemovingOtherFiles() throws {
    let suite = "PodList.AutomationTests." + UUID().uuidString
    let defaults = try #require(UserDefaults(suiteName: suite))
    let directory = URL(fileURLWithPath: "/tmp/podlist-" + UUID().uuidString)
    let url = directory.appendingPathComponent("mcp.sock")
    try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
    defer { defaults.removePersistentDomain(forName: suite); try? FileManager.default.removeItem(at: directory) }
    var address = sockaddr_un()
    address.sun_family = sa_family_t(AF_UNIX)
    address.sun_len = UInt8(MemoryLayout<sockaddr_un>.size)
    let path = Array(url.path.utf8) + [UInt8(0)]
    withUnsafeMutableBytes(of: &address.sun_path) { $0.copyBytes(from: path) }
    let fd = socket(AF_UNIX, SOCK_STREAM, 0)
    #expect(fd >= 0)
    let bound = withUnsafePointer(to: &address) { pointer in
        pointer.withMemoryRebound(to: sockaddr.self, capacity: 1) { bind(fd, $0, socklen_t(MemoryLayout<sockaddr_un>.size)) }
    }
    close(fd) // Closing a listener without unlinking after a crash leaves its socket path behind.
    #expect(bound == 0 && FileManager.default.fileExists(atPath: url.path))
    let settings = AutomationSettings(defaults: defaults, socketURL: url) { _, _ in [:] }
    settings.start()
    #expect(!settings.isEnabled && settings.error == nil)
    #expect(!FileManager.default.fileExists(atPath: url.path))
    try Data("Keep this file".utf8).write(to: url)
    settings.start()
    #expect(settings.error != nil)
    #expect(try String(contentsOf: url, encoding: .utf8) == "Keep this file")
}

@MainActor @Test func intentUndoManagerUsesNamedLibraryHistoryAndSupportsRedo() async throws {
    let cases: [(String, JSONValue, String)] = [
        ("add_episodes", ["episode_ids": ["b"], "placement": "next"], "Play Next"),
        ("add_current", [:], "Play Last"),
        ("play_episode", ["episode_id": "b"], "Play Now"),
        ("play_in_playlist", ["episode_id": "b", "playlist_id": "default"], "Play from Here"),
        ("set_starred", ["episode_ids": ["a"], "starred": true], "Star"),
        ("set_starred", ["episode_ids": ["b"], "starred": false], "Unstar"),
        ("set_played", ["episode_ids": ["a"], "played": true], "Mark Played"),
        ("set_played", ["episode_ids": ["b"], "played": false], "Mark Unplayed")
    ]
    for (action, arguments, name) in cases {
        let (db, app) = try await automationFixture()
        let manager = UndoManager(); manager.groupsByEvent = false
        let editor = try #require(app.editing)
        let before = try await db.loadState()
        manager.beginUndoGrouping()
        _ = try await app.actions.performUndoable(action, arguments: arguments, undoManager: manager)
        manager.endUndoGrouping()
        let edited = try await db.loadState(), id = try #require(editor.history.undo?.id)
        #expect(editor.undoTitle == "Undo \(name)" && manager.undoActionName == name)
        manager.undo(); await editor.settleIntentUndo()
        let undone = try await db.loadState()
        expectSameUserEdits(undone, before)
        #expect(editor.history.redo?.id == id && manager.redoActionName == name)
        manager.redo(); await editor.settleIntentUndo()
        let redone = try await db.loadState()
        expectSameUserEdits(redone, edited)
        #expect(editor.history.undo?.id == id)
        // The app menu can undo the very same system-redone step.
        await editor.reverse()
        #expect(editor.redoTitle == "Redo \(name)")
        app.disconnect()
    }
}

@MainActor @Test func staleIntentUndoCannotReverseLaterMenuEditsOrRegisterFailedActions() async throws {
    let (db, app) = try await automationFixture()
    defer { app.disconnect() }
    let manager = UndoManager(); manager.groupsByEvent = false
    let editor = try #require(app.editing)
    manager.beginUndoGrouping()
    _ = try await app.actions.performUndoable("set_starred", arguments: ["episode_ids": ["a"], "starred": true], undoManager: manager)
    manager.endUndoGrouping()
    _ = await editor.create(name: "Later menu edit")
    let before = try await db.loadState(), id = editor.history.undo?.id
    manager.undo(); await editor.settleIntentUndo()
    #expect(try await db.loadState() == before && editor.history.undo?.id == id)
    #expect(!manager.canRedo)
    let failed = UndoManager(); failed.groupsByEvent = false
    await #expect(throws: AutomationFailure.self) {
        try await app.actions.performUndoable("set_starred", arguments: ["episode_ids": ["missing"], "starred": true], undoManager: failed)
    }
    #expect(!failed.canUndo && editor.history.undo?.id == id)
}

private func expectSameUserEdits(_ actual: State, _ expected: State) {
    #expect(actual.activePlaylistId == expected.activePlaylistId)
    #expect(actual.playlists.map(\.id) == expected.playlists.map(\.id))
    for (a, b) in zip(actual.playlists, expected.playlists) {
        #expect(a.cursor == b.cursor)
        #expect(a.entries.map(\.episodeId) == b.entries.map(\.episodeId))
        #expect(a.entries.map(\.position) == b.entries.map(\.position))
    }
    // Undo is a new protocol Operation, so its timestamps and audit Timeline advance.
    for id in Set(actual.episodeStates.keys).union(expected.episodeStates.keys) {
        #expect((actual.episodeStates[id]?.starred == true) == (expected.episodeStates[id]?.starred == true))
        #expect(actual.episodeStates[id]?.played?.source == expected.episodeStates[id]?.played?.source)
    }
}

@MainActor @Test func failedSystemUndoRetainsLibraryHistoryAndEndedSessionsRejectSystemUndo() async throws {
    let db = try await fixtureDatabase()
    let editor = PlaylistEditingModel(database: db, drafts: PlaylistDrafts(scope: UUID().uuidString))
    let manager = UndoManager(); manager.groupsByEvent = false
    try await editor.performExternal {
        NamedEdit(name: "Failed inverse", changes: [], reload: false,
                  action: { throw AutomationFailure("Offline") }, inverseAction: {})
    }
    let id = editor.history.undo?.id
    manager.beginUndoGrouping()
    editor.registerIntentUndo(manager, since: nil)
    manager.endUndoGrouping()
    manager.undo(); await editor.settleIntentUndo()
    #expect(editor.history.undo?.id == id && editor.history.redo == nil)
    #expect(editor.error == "Could not undo the change. Try again.")
    #expect(!manager.canRedo)
    manager.beginUndoGrouping()
    editor.registerIntentUndo(manager, since: nil)
    manager.endUndoGrouping()
    editor.endSession()
    manager.undo(); await editor.settleIntentUndo()
    #expect(editor.history.undo == nil && editor.history.redo == nil)
    #expect(!manager.canRedo)
}

@Test func mcpToolFailureHidesUnexpectedDiagnosticsAndPreservesAuthoredRecovery() async throws {
    let tool: JSONValue = ["name": "test", "description": "test", "inputSchema": ["type": "object"]]
    let unexpected = MCPHandler(tools: [tool]) { _, _ in throw DatabaseFailure(description: "private_sqlite_details") }
    let response = try await modernRPC(unexpected, "tools/call", params: ["name": "test"])
    let text = response["result"]?["content"]?.array?.first?["text"]?.string
    #expect(text == "Could not complete the PodList action. Try again. If it keeps failing, reopen PodList.")
    let authored = MCPHandler(tools: [tool]) { _, _ in throw AutomationFailure("Open a Library in PodList first.") }
    let recovery = try await modernRPC(authored, "tools/call", params: ["name": "test"])
    #expect(recovery["result"]?["content"]?.array?.first?["text"] == "Open a Library in PodList first.")
}

@MainActor @Test func cliToolsExtendMCPWithoutChangingItAndMCPRejectsThem() async throws {
    let (db, app) = try await automationFixture()
    defer { app.disconnect() }
    let mcp = AutomationActions.tools.compactMap { $0["name"]?.string }
    let cli = AutomationActions.cliTools.compactMap { $0["name"]?.string }
    #expect(mcp.count == 16)
    #expect(cli == (mcp + ["redo", "seek", "set_speed", "undo"]).sorted())
    for tool in AutomationActions.tools { #expect(AutomationActions.cliTools.contains(tool)) }
    let before = try await db.loadState()
    let handler = MCPHandler(tools: AutomationActions.tools) { name, args in try await app.actions.perform(name, arguments: args) }
    for name in ["undo", "redo", "seek", "set_speed"] {
        let reply = try await modernRPC(handler, "tools/call", params: ["name": .string(name), "arguments": [:]])
        #expect(reply["error"]?["code"] == -32602, "\(name)")
        // The action layer refuses them too unless the CLI listener asks.
        await #expect(throws: AutomationFailure.self) { try await app.actions.perform(name, arguments: ["speed": .number(1.5)]) }
    }
    for (name, args): (String, JSONValue) in [
        ("set_speed", ["speed": .number(0.25)]), ("set_speed", ["speed": "2"]), ("seek", ["position": -1]),
        ("seek", ["offset": 2_000_000]), ("undo", ["steps": 1])
    ] {
        await #expect(throws: AutomationFailure.self) { try await app.actions.perform(name, arguments: args, cli: true) }
    }
    #expect(try await db.loadState() == before)
}

@MainActor @Test func cliUndoAndRedoShareLibraryHistoryOffline() async throws {
    let (db, app) = try await automationFixture()
    defer { app.disconnect() }
    await #expect(throws: AutomationFailure.self) { try await app.actions.perform("redo", cli: true) }
    _ = try await app.actions.perform("set_starred", arguments: ["episode_ids": ["a"], "starred": true], cli: true)
    #expect(try await db.loadState().episodeStates["a"]?.starred == true)
    let undo = try await app.actions.perform("undo", cli: true)
    #expect(undo == ["reversed": "undo", "title": "Star"])
    #expect(try await db.loadState().episodeStates["a"]?.starred != true)
    let redo = try await app.actions.perform("redo", cli: true)
    #expect(redo == ["reversed": "redo", "title": "Star"])
    #expect(try await db.loadState().episodeStates["a"]?.starred == true)
    #expect(app.editing?.undoTitle == "Undo Star")
}

@MainActor @Test func cliSetsSpeedAndSeeksTheCurrentEpisode() async throws {
    let (_, app) = try await automationFixture()
    defer { app.disconnect() }
    let speed = try await app.actions.perform("set_speed", arguments: ["speed": .number(1.5)], cli: true)
    #expect(speed["speed"] == .number(1.5) && speed["episode_id"] == "a")
    let seek = try await app.actions.perform("seek", arguments: ["position": 30], cli: true)
    #expect(seek["position"] == 30)
    let back = try await app.actions.perform("seek", arguments: ["offset": -10], cli: true)
    #expect(back["position"] == 20)
    await #expect(throws: AutomationFailure.self) {
        try await app.actions.perform("seek", arguments: ["position": 1, "offset": 1], cli: true)
    }
}

@MainActor @Test func cliListenerIsOffByDefaultAndIndependentOfMCP() throws {
    let suite = "PodList.AutomationTests." + UUID().uuidString
    let defaults = try #require(UserDefaults(suiteName: suite))
    let directory = URL(fileURLWithPath: "/tmp/podlist-" + UUID().uuidString)
    let mcp = directory.appendingPathComponent("mcp.sock"), cli = directory.appendingPathComponent("cli.sock")
    let settings = AutomationSettings(defaults: defaults, socketURL: mcp, cli: { _, _ in ["cli": true] }) { _, _ in [:] }
    defer { settings.stop(); defaults.removePersistentDomain(forName: suite); try? FileManager.default.removeItem(at: directory) }
    settings.start()
    #expect(!settings.isCLIEnabled && !FileManager.default.fileExists(atPath: cli.path))
    settings.setCLIEnabled(true)
    #expect(settings.cliError == nil && FileManager.default.fileExists(atPath: cli.path))
    #expect(!FileManager.default.fileExists(atPath: mcp.path))
    // Both listeners can run together, each with its own lock.
    settings.setEnabled(true)
    #expect(settings.error == nil && FileManager.default.fileExists(atPath: mcp.path))
    let fd = try LocalSocket.connect(to: cli)
    close(fd)
    settings.setEnabled(false)
    #expect(FileManager.default.fileExists(atPath: cli.path))
    settings.setCLIEnabled(false)
    #expect(!FileManager.default.fileExists(atPath: cli.path))
    #expect(throws: LocalSocket.Unavailable.self) { _ = try LocalSocket.connect(to: cli, unavailable: "off") }
    settings.setCLIEnabled(true)
    settings.stop() // Quit keeps the preference.
    let relaunched = AutomationSettings(defaults: defaults, socketURL: mcp) { _, _ in [:] }
    #expect(relaunched.isCLIEnabled && !relaunched.isEnabled)
}

@Test func linkingTheCommandNeverReplacesAnotherFile() throws {
    let directory = URL(fileURLWithPath: "/tmp/podlist-link-" + UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: directory) }
    let bin = directory.appendingPathComponent("bin")
    #expect(AutomationSettings.link(command: "/nonexistent/podlist-cli", in: bin).contains("lacks"))
    let command = "/bin/echo"
    #expect(AutomationSettings.link(command: command, in: bin).hasPrefix("Linked"))
    #expect(try FileManager.default.destinationOfSymbolicLink(atPath: bin.appendingPathComponent("podlist").path) == command)
    #expect(AutomationSettings.link(command: command, in: bin).contains("already runs"))
    #expect(AutomationSettings.link(command: "/bin/cat", in: bin).contains("another command"))
    try FileManager.default.removeItem(at: bin.appendingPathComponent("podlist"))
    try Data("mine".utf8).write(to: bin.appendingPathComponent("podlist"))
    #expect(AutomationSettings.link(command: command, in: bin).contains("already exists"))
    #expect(try String(contentsOf: bin.appendingPathComponent("podlist"), encoding: .utf8) == "mine")
}

import Foundation
import PodListAutomation
import PodListData
import PodListDomain

/// The sole automation boundary. Domain edits use the same history as Episode menu actions.
@MainActor
public final class AutomationActions {
    private weak var app: ApplicationModel?
    public init(app: ApplicationModel) { self.app = app }

    nonisolated public static let tools: [JSONValue] = {
        let text: JSONValue = ["type": "string", "minLength": 1]
        let ids: JSONValue = ["type": "array", "items": text, "minItems": 1, "maxItems": 200]
        let page: [String: JSONValue] = ["offset": ["type": "integer", "minimum": 0, "maximum": 1000000],
                                        "limit": ["type": "integer", "minimum": 1, "maximum": 200]]
        func tool(_ name: String, _ description: String, _ properties: [String: JSONValue] = [:], _ required: [String] = []) -> JSONValue {
            ["name": .string(name), "description": .string(description),
             "inputSchema": ["type": "object", "properties": .object(properties),
                             "required": .array(required.map(JSONValue.string)), "additionalProperties": false]]
        }
        return [
            tool("play", "Resume the Active Playlist."), tool("pause", "Pause playback."),
            tool("toggle", "Toggle playback."), tool("skip_back", "Skip back 15 seconds."),
            tool("skip_forward", "Skip forward 30 seconds."), tool("now_playing", "Episode, podcast, Position in seconds and Active Playlist."),
            tool("play_episode", "Play an Episode now in the Active Playlist. Offers Undo.", ["episode_id": text, "playlist_id": text], ["episode_id"]),
            tool("play_in_playlist", "Play an existing Entry in a Playlist. Offers Undo.", ["episode_id": text, "playlist_id": text], ["episode_id", "playlist_id"]),
            tool("add_episodes", "Add or move Episodes to a Playlist, Active by default. Offers Undo.",
                 ["episode_ids": ids, "playlist_id": text, "placement": ["type": "string", "enum": ["next", "last"]]], ["episode_ids"]),
            tool("add_current", "Add the current Episode to a Playlist, Active by default. Offers Undo.", ["playlist_id": text]),
            tool("list_views", "List Views with Episode counts.", page),
            tool("list_playlists", "List Playlists with Entry counts and Active status.", page),
            tool("list_episodes", "List a View’s Episodes or a Playlist’s ordered Entries. Supply exactly one id.",
                 page.merging(["view_id": text, "playlist_id": text]) { _, new in new }),
            tool("search_episodes", "Search Library titles, podcasts and show notes using the app’s text matching.",
                 page.merging(["text": text]) { _, new in new }, ["text"]),
            tool("set_starred", "Star or Unstar Episodes. Offers Undo.", ["episode_ids": ids, "starred": ["type": "boolean"]], ["episode_ids", "starred"]),
            tool("set_played", "Mark Episodes Played or Unplayed. Offers Undo.", ["episode_ids": ids, "played": ["type": "boolean"]], ["episode_ids", "played"])
        ]
    }()

    /// The MCP tools plus actions served only to the podlist command on its own listener.
    nonisolated public static let cliTools: [JSONValue] = {
        func tool(_ name: String, _ description: String, _ properties: [String: JSONValue] = [:], _ required: [String] = []) -> JSONValue {
            ["name": .string(name), "description": .string(description),
             "inputSchema": ["type": "object", "properties": .object(properties),
                             "required": .array(required.map(JSONValue.string)), "additionalProperties": false]]
        }
        return (tools + [
            tool("set_speed", "Set the playback speed.", ["speed": ["type": "number", "minimum": .number(0.5), "maximum": 3]], ["speed"]),
            tool("seek", "Seek to a Position in seconds, or by a signed offset. Supply exactly one.",
                 ["position": ["type": "number", "minimum": 0, "maximum": 1000000],
                  "offset": ["type": "number", "minimum": -1000000, "maximum": 1000000]]),
            tool("undo", "Undo the most recent edit."),
            tool("redo", "Redo the most recently undone edit.")
        ]).sorted { ($0["name"]?.string ?? "") < ($1["name"]?.string ?? "") }
    }()

    public func resolveEpisodes(_ identifiers: [String]) async throws -> [AutomationEpisode] {
        guard let app else { throw AutomationFailure("PodList is not running.") }
        await app.prepareForIntent()
        guard let database = app.database else { throw AutomationFailure("Open a Library in PodList first.") }
        return try await database.episodeStore.automationEpisodes(identifiers)
    }

    public func performUndoable(_ name: String, arguments: JSONValue = [:], undoManager: UndoManager?) async throws -> JSONValue {
        try await perform(name, arguments: arguments, undoManager: undoManager)
    }

    /// `cli` admits the podlist command's private actions. Only its own listener passes it.
    public func perform(_ name: String, arguments: JSONValue = [:], undoManager: UndoManager? = nil, cli: Bool = false) async throws -> JSONValue {
        // Nobody may be looking, so a press here never asks: it means this Device.
        try await PlayPress.$canAsk.withValue(false) { try await run(name, arguments: arguments, undoManager: undoManager, cli: cli) }
    }

    private func run(_ name: String, arguments: JSONValue, undoManager: UndoManager?, cli: Bool) async throws -> JSONValue {
        try Self.validate(name, arguments, tools: cli ? Self.cliTools : Self.tools)
        guard let app else { throw AutomationFailure("PodList is not running.") }
        await app.prepareForIntent()
        guard let database = app.database else {
            throw AutomationFailure("Open PodList and choose a Library first.")
        }
        let editing = app.editing
        let player = app.playback
        func requireEditor() throws -> PlaylistEditingModel {
            guard let editing, !editing.busy else { throw AutomationFailure("An edit is in progress. Retry when it finishes.") }
            return editing
        }
        func checkEpisodes(_ ids: [String]) async throws {
            guard try await database.episodeStore.automationEpisodes(ids).count == ids.count else {
                throw AutomationFailure("An Episode is unavailable. Search or list Episodes again.")
            }
        }
        func checkPlaylist(_ id: String) async throws {
            guard try await database.episodeStore.automationPlaylistName(id) != nil else {
                throw AutomationFailure("Playlist unavailable. List Playlists again.")
            }
        }
        let offset = Int(arguments["offset"]?.number ?? 0), limit = Int(arguments["limit"]?.number ?? 100)
        let now = Int64(Date().timeIntervalSince1970 * 1000)
        switch name {
        case "list_views":
            let page = try await database.episodeStore.automationViewList(offset: offset, limit: limit, now: now)
            let values: [JSONValue] = zip(page.views, page.counts).map { view, count in
                ["id": .string(view.id), "name": .string(view.name), "count": .number(Double(count))]
            }
            return Self.page(values, total: page.total, offset: offset, limit: limit, key: "views")
        case "list_playlists":
            let page = try await database.episodeStore.automationPlaylistList(offset: offset, limit: limit)
            let values: [JSONValue] = page.playlists.map {
                ["id": .string($0.id), "name": .string($0.name), "count": .number(Double($0.count)), "active": .bool($0.active)]
            }
            return Self.page(values, total: page.total, offset: offset, limit: limit, key: "playlists")
        case "list_episodes", "search_episodes":
            let page: AutomationPage
            if name == "search_episodes" {
                page = try await database.episodeStore.automationPage(filter: .init(text: arguments["text"]!.string!), sort: .publishedDesc,
                                                         viewLimit: nil, now: now, offset: offset, limit: limit)
            } else if let id = arguments["view_id"]?.string, arguments["playlist_id"] == nil {
                guard let result = try await database.episodeStore.automationPage(viewID: id, now: now, offset: offset, limit: limit) else {
                    throw AutomationFailure("View unavailable. List Views again.")
                }
                page = result
            } else if let id = arguments["playlist_id"]?.string, arguments["view_id"] == nil {
                try await checkPlaylist(id)
                page = try await database.episodeStore.automationPage(playlistID: id, offset: offset, limit: limit)
            } else { throw AutomationFailure("Supply exactly one of view_id or playlist_id.") }
            return Self.page(page.episodes.map(Self.episode), total: page.total, offset: offset, limit: limit, key: "episodes")
        case "now_playing":
            await player?.settle()
            return try await Self.nowPlaying(player, database: database)
        case "play", "pause", "toggle", "skip_back", "skip_forward":
            guard let player else { throw AutomationFailure("The player is unavailable.") }
            await player.settle()
            if name != "pause", player.display == nil { throw AutomationFailure("The Active Playlist has no current Episode.") }
            try await player.carriedOut {
                switch name {
                case "play": player.play()
                case "pause": player.pause()
                case "toggle": player.toggle()
                case "skip_back": player.skip(-15)
                default: player.skip(30)
                }
            }
            if let error = player.error { throw AutomationFailure(error) }
            return try await Self.nowPlaying(player, database: database)
        case "play_in_playlist":
            let editor = try requireEditor(), id = arguments["episode_id"]!.string!
            guard let target = arguments["playlist_id"]?.string else {
                throw AutomationFailure("The Episode is not in that Playlist.")
            }
            try await checkPlaylist(target)
            guard try await database.episodeStore.automationPlaylistContains(target, episodeID: id) else {
                throw AutomationFailure("The Episode is not in that Playlist.")
            }
            guard await editor.playFromHere(playlistID: target, episodeID: id, undoManager: undoManager) else { throw AutomationFailure(editor.error ?? "Could not play the Entry. Retry.") }
            return ["playlist_id": .string(target), "episode_ids": [.string(id)], "undo": .string(editor.undoTitle)]
        case "play_episode", "add_episodes", "add_current":
            let editor = try requireEditor()
            let ids: [String]
            if name == "play_episode" { ids = [arguments["episode_id"]!.string!] }
            else if name == "add_current" {
                await player?.settle()
                guard let id = player?.display?.episodeID else { throw AutomationFailure("There is no current Episode.") }
                ids = [id]
            } else { ids = arguments["episode_ids"]!.array!.map { $0.string! } }
            try await checkEpisodes(ids)
            let target = arguments["playlist_id"]?.string
            if let target { try await checkPlaylist(target) }
            let placement: Placement = name == "play_episode" ? .now : arguments["placement"]?.string == "next" ? .next : .last
            guard let result = await editor.add(ids, to: target, placement: placement, undoManager: undoManager) else { throw AutomationFailure(editor.error ?? "Could not add Episodes. Retry.") }
            await player?.settle()
            if name == "play_episode", let error = player?.error { throw AutomationFailure(error) }
            return ["playlist_id": .string(result), "episode_ids": .array(ids.map(JSONValue.string)), "undo": .string(editor.undoTitle)]
        case "set_starred", "set_played":
            let editor = try requireEditor(), ids = arguments["episode_ids"]!.array!.map { $0.string! }
            try await checkEpisodes(ids)
            let succeeded = name == "set_starred" ? await editor.setStar(ids, starred: arguments["starred"]!.bool!, undoManager: undoManager) : await editor.markPlayed(ids, played: arguments["played"]!.bool!, undoManager: undoManager)
            guard succeeded else { throw AutomationFailure(editor.error ?? "Could not edit Episodes. Retry.") }
            return ["episode_ids": .array(ids.map(JSONValue.string)), "undo": .string(editor.undoTitle)]
        case "set_speed", "seek":
            guard let player else { throw AutomationFailure("The player is unavailable.") }
            await player.settle()
            if name == "seek" {
                guard player.display != nil else { throw AutomationFailure("The Active Playlist has no current Episode.") }
                let position = arguments["position"]?.number, offset = arguments["offset"]?.number
                guard (position == nil) != (offset == nil) else { throw AutomationFailure("Supply exactly one of position or offset.") }
                try await player.carriedOut { if let position { player.seek(position) } else { player.skip(offset!) } }
            } else { try await player.carriedOut { player.setSpeed(arguments["speed"]!.number!) } }
            if let error = player.error { throw AutomationFailure(error) }
            var value = try await Self.nowPlaying(player, database: database)
            if case var .object(fields) = value {
                fields["speed"] = .number(player.display?.speed ?? arguments["speed"]?.number ?? 1)
                value = .object(fields)
            }
            return value
        case "undo", "redo":
            let redo = name == "redo"
            guard let editing, let library = app.libraryEditing else { throw AutomationFailure("Open PodList and choose a Library first.") }
            guard let step = redo ? editing.history.redo : editing.history.undo else { throw AutomationFailure("Nothing to \(name).") }
            guard editing.canReverse(redo: redo) else { throw AutomationFailure("An edit is in progress. Retry when it finishes.") }
            await library.reverse(redo: redo, restored: nil)
            if let error = library.error { throw AutomationFailure(error) }
            guard (redo ? editing.history.undo : editing.history.redo)?.id == step.id else {
                throw AutomationFailure("Could not \(name) \(step.name). Check PodList.")
            }
            return ["reversed": .string(name), "title": .string(step.name)]
        default: throw AutomationFailure("Unknown action.")
        }
    }
    private static func episode(_ row: AutomationEpisode) -> JSONValue {
        ["id": .string(row.id), "title": .string(row.title), "podcast": .string(row.podcast),
         "position": row.position.map(JSONValue.number) ?? .null, "starred": .bool(row.starred), "played": .bool(row.played)]
    }

    private static func nowPlaying(_ player: PlaybackController?, database: LocalDatabase) async throws -> JSONValue {
        let id = try await database.activePlaylistID()
        let name = try await database.episodeStore.automationPlaylistName(id)
        let display = player?.display
        return ["episode_id": display.map { .string($0.episodeID) } ?? .null,
                "title": display.map { .string($0.title) } ?? .null, "podcast": display.map { .string($0.podcast) } ?? .null,
                "position": display.map { .number($0.position) } ?? .null, "playing": .bool(display?.playing == true),
                "active_playlist": ["id": .string(id), "name": name.map(JSONValue.string) ?? .null]]
    }

    private static func page(_ values: [JSONValue], total: Int, offset: Int, limit: Int, key: String) -> JSONValue {
        .object([key: .array(values), "total": .number(Double(total)),
                 "offset": .number(Double(offset)), "has_more": .bool(offset + limit < total)])
    }

    nonisolated private static func validate(_ name: String, _ arguments: JSONValue, tools: [JSONValue]) throws {
        guard let schema = tools.first(where: { $0["name"]?.string == name })?["inputSchema"],
              let properties = schema["properties"]?.object else { throw AutomationFailure("Unknown action: \(name).") }
        guard let args = arguments.object else { throw AutomationFailure("Arguments must be an object.") }
        for key in schema["required"]?.array?.compactMap(\.string) ?? [] where args[key] == nil { throw AutomationFailure("Missing argument: \(key).") }
        for (key, value) in args {
            guard let rule = properties[key] else { throw AutomationFailure("Unknown argument: \(key).") }
            let valid: Bool
            switch rule["type"]?.string {
            case "string": valid = value.string.map { !$0.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && $0.utf8.count <= 8192 && (rule["enum"]?.array?.contains(value) ?? true) } ?? false
            case "boolean": valid = value.bool != nil
            case "array": valid = value.array.map { !$0.isEmpty && $0.count <= 200 && $0.allSatisfy { $0.string.map { !$0.isEmpty && $0.utf8.count <= 8192 } ?? false } } ?? false
            case "integer", "number":
                let whole = rule["type"]?.string == "integer"
                valid = value.number.map { $0.isFinite && (!whole || $0.rounded() == $0) && $0 >= (rule["minimum"]?.number ?? 0) && $0 <= (rule["maximum"]?.number ?? 200) } ?? false
            default: valid = false
            }
            if !valid { throw AutomationFailure("Invalid argument: \(key).") }
        }
    }
}

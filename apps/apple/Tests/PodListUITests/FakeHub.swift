import Foundation
import PodListCore
@testable import PodListUI

/// The real rules, with a server that answers at once and one other Device, "Pixel".
/// Used on the main thread only.
final class FakeHub: PlayingConnection, @unchecked Sendable {
    typealias Object = [String: Any]
    private struct Hub {
        var takeover = 7, revision = 0
        /// The server's clock.
        var now: Int64 = 0
        /// Nil when nothing plays, "here" or "pixel".
        var owner: String?
        var item: Object = [:]
        var playing = false
        /// Pixel stopped answering this long ago.
        var lost: Int?
        var name = "Pixel"
        var recent: Object?
        var offer: Object?
        var offline = false
        /// Pixel doesn't answer commands, and gives no exact place.
        var silent = false
        /// The server has moved playback, and waits for Pixel's exact place.
        var waits = false
        var held: Object?
        var handled: [String] = []
        var waiting: [Object] = []
        var requests: [Object] = []
        var events: [CorePlayingEvent] = []
        var stopped = false
        /// The app waited until everything was said before it quit.
        var finished = false
    }
    private let rules = CorePlayingRules(deviceId: "here", instance: "app")
    private let host: any CorePlayingHost
    private let clock: FakePlayerClock
    private var state = Hub()
    var stopTakes = 0.0

    init(host: any CorePlayingHost, clock: FakePlayerClock) { self.host = host; self.clock = clock }

    // MARK: What a test arranges

    func connect() { set { $0.offline = false }; news(["_tag": "Connected"]); told() }
    func disconnect() { set { $0.offline = true }; news(["_tag": "Disconnected"]) }
    /// Pixel plays, after it was pressed there.
    func pixelPlays(_ episode: String, playlist: String? = "default", at position: Double, speed: Double = 1, sleep: Object? = nil, playing: Bool = true) {
        set {
            $0.takeover += 1; $0.owner = "pixel"; $0.playing = playing; $0.handled = []
            $0.item = ["episodeId": episode, "playlistId": playlist ?? NSNull(), "position": position, "duration": 100, "speed": speed, "sleep": sleep ?? NSNull()]
        }
        told()
    }
    func pixelIsLost(for seconds: Int) { set { $0.lost = seconds * 1000 }; told() }
    func rename(_ name: String) { set { $0.name = name }; told() }
    /// An app from before version 13 said this.
    func olderAppPlayed(_ episode: String, at position: Double, secondsAgo: Int) {
        set {
            $0.recent = ["id": "tablet", "name": "Tablet", "kind": "android", "episodeId": episode, "playlistId": "default",
                         "position": position, "agoMillis": secondsAgo * 1000]
        }
        told()
    }
    func offers(_ episode: String, at position: Double) {
        set { $0.offer = ["id": 2, "deviceId": "pixel", "name": $0.name, "episodeId": episode, "playlistId": "default", "position": position] }
        told()
    }
    /// The connection breaks, and what was known has expired.
    func disconnects() { news(["_tag": "Disconnected"]); clock.advance(11); tick() }
    func pixelTakesLongToStop() { set { $0.waits = true } }
    func pixelHasStopped() {
        guard let held = state.held else { return }
        set { $0.held = nil }
        news(held)
    }
    func pixelIsSilent() { set { $0.silent = true } }
    /// A button on Pixel works this Device.
    func pixelPresses(_ button: Object, episode: String) {
        set { $0.waiting.append(["id": "c\($0.revision)", "episodeId": episode, "button": button, "agoMillis": 0]) }
        told()
    }
    func tick() { step(["event": ["_tag": "Tick"]]) }

    var requests: [String] { state.requests.map { $0["_tag"] as! String } }
    var commands: [Object] { state.requests.filter { $0["_tag"] as? String == "Command" }.map { $0["button"] as! Object } }
    var events: [CorePlayingEvent] { state.events }
    var finished: Bool { state.finished }
    var stopped: Bool { state.stopped }
    var owner: String? { state.owner }
    var playing: Bool { state.playing }
    var item: Object { state.item }

    // MARK: PlayingConnection

    func send(event: CorePlayingEvent) {
        set { $0.events.append(event) }
        step(["event": Self.json(event)])
    }
    /// Called away from the main thread. The real one waits up to a second for the server.
    func stop() {
        if stopTakes > 0 { Thread.sleep(forTimeInterval: stopTakes) }
        DispatchQueue.main.async { self.set { $0.stopped = true } }
    }
    func finish(waitMillis: UInt32) { set { $0.finished = !$0.stopped; $0.stopped = true } }

    // MARK: Rules and server

    private func set(_ change: (inout Hub) -> Void) { change(&state) }
    private func told() { set { $0.now = 1_000_000 + clock.clock.now() }; news(["_tag": "Received", "status": Self.status(&state)]) }
    private func news(_ news: Object) { step(["news": news]) }

    private func step(_ input: Object) {
        guard !state.stopped else { return }
        set { $0.now = 1_000_000 + clock.clock.now() }
        let data = try! JSONSerialization.data(withJSONObject: input)
        let result = try! rules.stepJson(at: clock.clock.now(), input: String(decoding: data, as: UTF8.self))
        let out = try! JSONSerialization.jsonObject(with: Data(result.utf8)) as! Object
        for effect in out["effects"] as! [Object] { host.perform(effect: Self.effect(effect)) }
        host.show(view: Self.view(out["view"] as! Object))
        for request in out["requests"] as! [Object] {
            let action = request["action"] as! Object
            set { $0.requests.append(action) }
            if state.offline { news(["_tag": "Failed", "id": request["id"]!, "unavailable": false]); continue }
            let answered: Object = ["_tag": "Answered", "id": request["id"]!, "answer": answer(action)]
            if state.waits, action["_tag"] as? String == "Take" { set { $0.held = answered }; told() } else { news(answered) }
        }
    }

    private func answer(_ action: Object) -> Object { Self.answer(action, &state) }
    private static func answer(_ action: Object, _ hub: inout Hub) -> Object {
            switch action["_tag"] as! String {
            case "Take":
                var item = action["item"] as! Object, exact = true
                if action["continues"] as? Bool == true, hub.owner == "pixel" {
                    if hub.silent { exact = false } else { item = hub.item }
                }
                hub.takeover += 1; hub.owner = "here"; hub.item = item; hub.playing = action["playing"] as! Bool; hub.handled = []
                return ["_tag": "Taken", "takeover": hub.takeover, "item": item, "exact": exact, "status": Self.status(&hub)]
            case "Announce":
                if hub.owner == "here" || action["pressedSince"] as? Bool == true || hub.owner == nil {
                    if hub.owner != "here" { hub.takeover += 1; hub.owner = "here" }
                    if let item = action["item"] as? Object { hub.item = item }
                    hub.playing = action["playing"] as! Bool
                }
                return ["_tag": "Announced", "status": Self.status(&hub)]
            case "Yield": return ["_tag": "Yielded", "status": Self.status(&hub)]
            case "Command":
                if !hub.silent {
                    let button = action["button"] as! Object
                    switch button["_tag"] as! String {
                    case "Pause": hub.playing = false
                    case "Play": hub.playing = true
                    case "Seek": hub.item["position"] = button["position"]
                    case "Skip": hub.item["position"] = (hub.item["position"] as! Double) + (button["seconds"] as! Double)
                    case "SetSpeed": hub.item["speed"] = button["speed"]
                    case "PlayEntry": hub.item = button["item"] as! Object; hub.playing = true
                    default: break
                    }
                    hub.handled.append(action["id"] as! String)
                }
                return ["_tag": "Accepted", "status": Self.status(&hub)]
            case "Claim":
                let commands = hub.waiting; hub.waiting = []
                return ["_tag": "Commands", "commands": commands, "status": Self.status(&hub)]
            case let tag: fatalError(tag)
            }
    }

    private static func status(_ hub: inout Hub) -> Object {
        hub.revision += 1
        let here = hub.owner == "here"
        let device: Any = hub.owner == nil ? NSNull() : [
            "id": here ? "here" : "pixel", "name": here ? "iPhone" : hub.name, "kind": here ? "pwa" : "android", "here": here,
            "takeover": hub.takeover, "press": hub.takeover + 100, "state": hub.lost != nil && !here ? "lost" : hub.playing ? "playing" : "paused", "reachable": here || hub.lost == nil, "item": hub.item,
            "itemAgoMillis": here ? 0 : hub.lost ?? 0, "heardAgoMillis": here ? 0 : hub.lost ?? 0, "problem": NSNull(), "handled": hub.handled] as Object
        return ["clock": hub.now, "revision": hub.revision, "device": device, "offer": hub.offer ?? NSNull(), "recent": hub.recent ?? NSNull(), "commands": hub.waiting.count]
    }

    // MARK: JSON

    static func json(_ item: CorePlayingItem?) -> Any {
        guard let item else { return NSNull() }
        return ["episodeId": item.episodeId, "playlistId": item.playlistId ?? NSNull(), "position": item.position,
                "duration": item.duration ?? NSNull(), "speed": item.speed, "sleep": json(item.sleep)] as Object
    }
    static func json(_ sleep: CorePlayingSleep?) -> Any {
        switch sleep {
        case let .after(remaining): ["_tag": "After", "remainingSeconds": remaining] as Object
        case .chapterEnd: ["_tag": "ChapterEnd"]
        case .episodeEnd: ["_tag": "EpisodeEnd"]
        case nil: NSNull()
        }
    }
    static func json(_ button: CorePlayingButton) -> Object {
        switch button {
        case .play: ["_tag": "Play"]
        case .pause: ["_tag": "Pause"]
        case let .seek(position): ["_tag": "Seek", "position": position]
        case let .skip(seconds): ["_tag": "Skip", "seconds": seconds]
        case .next: ["_tag": "Next"]
        case .previous: ["_tag": "Previous"]
        case let .setSpeed(speed): ["_tag": "SetSpeed", "speed": speed]
        case let .setSleep(sleep): ["_tag": "SetSleep", "sleep": json(sleep)]
        case let .playEntry(item): ["_tag": "PlayEntry", "item": json(item)]
        }
    }
    static func json(_ event: CorePlayingEvent) -> Object {
        switch event {
        case let .onScreen(visible): ["_tag": "OnScreen", "visible": visible]
        case let .player(item, playing): ["_tag": "Player", "item": json(item), "playing": playing]
        case let .press(button, canAsk, exact): ["_tag": "Press", "button": json(button), "canAsk": canAsk, "exact": exact]
        case let .choose(choice): ["_tag": "Choose", "choice": "\(choice)"]
        case let .prepared(id): ["_tag": "Prepared", "id": id]
        case let .prepareFailed(id): ["_tag": "PrepareFailed", "id": id]
        case let .startFailed(needsClick): ["_tag": "StartFailed", "needsClick": needsClick]
        case let .yielded(item): ["_tag": "Yielded", "item": json(item)]
        case let .wantsToResume(reason): ["_tag": "WantsToResume", "reason": "\(reason)"]
        case .outputLost: ["_tag": "OutputLost"]
        case let .wantsToRewind(playlist): ["_tag": "WantsToRewind", "playlistId": playlist]
        case .tick: ["_tag": "Tick"]
        }
    }

    static func item(_ o: Any?) -> CorePlayingItem {
        let o = o as! Object
        return CorePlayingItem(episodeId: o["episodeId"] as! String, playlistId: o["playlistId"] as? String, position: o["position"] as! Double,
                               duration: o["duration"] as? Double, speed: o["speed"] as! Double, sleep: sleep(o["sleep"]))
    }
    static func sleep(_ o: Any?) -> CorePlayingSleep? {
        guard let o = o as? Object else { return nil }
        return switch o["_tag"] as! String {
        case "After": .after(remainingSeconds: o["remainingSeconds"] as! Double)
        case "ChapterEnd": .chapterEnd
        default: .episodeEnd
        }
    }
    static func button(_ o: Object) -> CorePlayingButton {
        switch o["_tag"] as! String {
        case "Play": .play
        case "Pause": .pause
        case "Seek": .seek(position: o["position"] as! Double)
        case "Skip": .skip(seconds: o["seconds"] as! Double)
        case "Next": .next
        case "Previous": .previous
        case "SetSpeed": .setSpeed(speed: o["speed"] as! Double)
        case "SetSleep": .setSleep(sleep: sleep(o["sleep"]))
        case "PlayEntry": .playEntry(item: item(o["item"]))
        case let tag: fatalError(tag)
        }
    }
    static func effect(_ o: Object) -> CorePlayingEffect {
        switch o["_tag"] as! String {
        case "Prepare": return .prepare(id: (o["id"] as! NSNumber).uint64Value, item: item(o["item"]))
        case "Start": return .start(item: item(o["item"]), picked: o["picked"] as! Bool)
        case "Abandon": return .abandon(id: (o["id"] as! NSNumber).uint64Value)
        case "PauseAndReport": return .pauseAndReport
        case "Do": return .do(button: button(o["button"] as! Object))
        case "Rewind": return .rewind(playlistId: o["playlistId"] as! String)
        case "RewindDropped": return .rewindDropped(playlistId: o["playlistId"] as! String)
        case "Tell":
            let message = o["message"] as! Object, name = message["name"] as? String ?? ""
            let said: CorePlayingMessage = switch message["_tag"] as! String {
            case "Moved": .moved(name: name)
            case "CannotPlayHere": .cannotPlayHere
            case "CannotPlayThere": .cannotPlayThere(name: name)
            case "NeedsClick": .needsClick(name: name)
            case "Changed": .changed(name: name)
            default: .noAnswer(name: name)
            }
            return .tell(message: said)
        case let tag: fatalError(tag)
        }
    }
    static func device(_ o: Any?) -> CorePlayingOther {
        let o = o as! Object
        let kind: CoreDeviceKind = switch o["kind"] as! String { case "android": .android; case "desktop": .desktop; case "web": .web; default: .pwa }
        return CorePlayingOther(id: o["id"] as! String, name: o["name"] as! String, kind: kind, item: item(o["item"]),
                                asOf: (o["asOf"] as! NSNumber).int64Value, heardAt: (o["heardAt"] as! NSNumber).int64Value)
    }
    static func view(_ o: Object) -> CorePlayingView {
        let bar = o["bar"] as! Object
        let shown: CorePlayingBar = switch bar["_tag"] as! String {
        case "PlayingOn": .playingOn(device: device(bar["device"]), playing: bar["playing"] as! Bool, controlling: bar["controlling"] as! Bool,
                                     canControl: bar["canControl"] as! Bool, waiting: bar["waiting"] as! Bool)
        case "Lost": .lost(device: device(bar["device"]))
        case "RecentlyPlayed": .recentlyPlayed(name: bar["name"] as! String, episodeId: bar["episodeId"] as! String,
                                               position: bar["position"] as! Double, at: (bar["at"] as! NSNumber).int64Value)
        default: .nothing
        }
        let question = (o["question"] as? Object).map {
            CorePlayingQuestion(name: $0["name"] as! String, sameEpisode: $0["sameEpisode"] as! Bool, here: item($0["here"]), there: item($0["there"]))
        }
        let offer = (o["offer"] as? Object).map {
            CorePlayingOffer(id: ($0["id"] as! NSNumber).int64Value, name: $0["name"] as! String, episodeId: $0["episodeId"] as! String,
                             playlistId: $0["playlistId"] as? String, position: $0["position"] as! Double)
        }
        return CorePlayingView(available: o["available"] as! Bool, bar: shown, question: question, moving: o["moving"] as! Bool, offer: offer)
    }
}

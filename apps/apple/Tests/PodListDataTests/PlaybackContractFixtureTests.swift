import Foundation
import PodListCore
import Testing

private struct FixtureError: Error, CustomStringConvertible {
    let description: String
}

/// Every field must be there and every one must be read, so the names can't drift.
private struct Fields {
    let values: [String: Any]

    init(_ json: Any?, _ names: String...) throws {
        self = try Fields(open: json)
        let found = Set(values.keys).subtracting(["_tag"])
        guard found == Set(names) else { throw FixtureError(description: "Fields \(found.sorted()), not \(names)") }
    }
    init(open json: Any?) throws {
        guard let values = json as? [String: Any] else { throw FixtureError(description: "Not an object: \(json ?? "nothing")") }
        self.values = values
    }
    func value<T>(_ name: String, as type: T.Type = T.self) throws -> T {
        guard let value = values[name] as? T else { throw FixtureError(description: "No \(type) \(name) in \(values)") }
        return value
    }
    func optional<T>(_ name: String, as type: T.Type = T.self) throws -> T? {
        values[name] is NSNull ? nil : try value(name)
    }
}

private func tag(_ json: Any?) throws -> String { try Fields(open: json).value("_tag") }

private func time(_ json: Any?) throws -> CoreTransportTime {
    switch try tag(json) {
    case "Source": return .source(seconds: try Fields(json, "seconds").value("seconds"))
    case "Output":
        let time = try Fields(json, "seconds", "anchor")
        let anchor = try Fields(time.values["anchor"], "output", "source", "rate")
        return .output(seconds: try time.value("seconds"), anchor: CoreClockAnchor(
            output: try anchor.value("output"), source: try anchor.value("source"), rate: try anchor.value("rate")))
    case let other: throw FixtureError(description: "Unknown time \(other)")
    }
}

private func reason(_ name: String) throws -> CoreFailureReason {
    switch name {
    case "network": .network
    case "media": .media
    case "output": .output
    default: throw FixtureError(description: "Unknown reason \(name)")
    }
}

private func failure(_ json: Any?) throws -> CoreStreamFailure {
    switch json as? String {
    case "connection": .connection
    case "truncated": .truncated
    case nil: .status(try Fields(json, "status").value("status"))
    case let other?: throw FixtureError(description: "Unknown failure \(other)")
    }
}

private func event(_ json: Any?) throws -> CoreTransportEvent {
    switch try tag(json) {
    case "Buffering": _ = try Fields(json); return .buffering
    case "Recovered": _ = try Fields(json); return .recovered
    case "Ended": _ = try Fields(json); return .ended
    case "State":
        let state = try Fields(json, "position", "duration", "playing")
        return .state(position: try time(state.values["position"]), duration: try state.optional("duration"),
                      playing: try state.value("playing"))
    case "Interrupted":
        let interrupted = try Fields(json, "failure", "retryAfterMillis")
        return .interrupted(failure: try failure(interrupted.values["failure"]),
                            retryAfterMillis: try interrupted.optional("retryAfterMillis"))
    case "Failed":
        let failed = try Fields(json, "reason", "position")
        let position = try failed.optional("position", as: [String: Any].self)
        return .failed(reason: try reason(failed.value("reason")), position: try position.map(time))
    case let other: throw FixtureError(description: "Unknown event \(other)")
    }
}

private func sleepRequest(_ json: Any) throws -> CoreSleepRequest {
    switch try tag(json) {
    case "After": return .after(seconds: try Fields(json, "seconds").value("seconds"))
    case "ChapterEnd": return .chapterEnd(starts: try Fields(json, "starts").value("starts"))
    case "EpisodeEnd": _ = try Fields(json); return .episodeEnd
    case let other: throw FixtureError(description: "Unknown sleep \(other)")
    }
}

private func input(_ json: Any?) throws -> CorePlaybackInput {
    switch try tag(json) {
    case "Load":
        let load = try Fields(json, "episodeId", "playlistId", "position", "speed", "duration", "playedThreshold", "play")
        return .load(CoreLoadRequest(
            episodeId: try load.value("episodeId"), playlistId: try load.value("playlistId"),
            position: try load.value("position"), speed: try load.value("speed"),
            duration: try load.optional("duration"), playedThreshold: try load.optional("playedThreshold"),
            play: try load.value("play")))
    case "Play": _ = try Fields(json); return .play
    case "Pause": _ = try Fields(json); return .pause
    case "Tick": _ = try Fields(json); return .tick
    case "Flush": _ = try Fields(json); return .flush
    case "MarkedUnplayed": _ = try Fields(json); return .markedUnplayed
    case "SetDetails":
        let details = try Fields(json, "duration", "playedThreshold")
        return .setDetails(duration: try details.optional("duration"), playedThreshold: try details.optional("playedThreshold"))
    case "AdoptPosition": return .adoptPosition(position: try Fields(json, "position").value("position"))
    case "Stop": _ = try Fields(json); return .stop
    case "Seek": return .seek(position: try Fields(json, "position").value("position"))
    case "SetSpeed": return .setSpeed(speed: try Fields(json, "speed").value("speed"))
    case "SetSleep":
        let sleep = try Fields(json, "sleep").optional("sleep", as: [String: Any].self)
        return .setSleep(sleep: try sleep.map(sleepRequest))
    case "Transport":
        let said = try Fields(json, "command", "event")
        return .transport(command: try said.value("command"), event: try event(said.values["event"]))
    case let other: throw FixtureError(description: "Unknown input \(other)")
    }
}

private func effect(_ json: Any) throws -> CorePlaybackEffect {
    switch try tag(json) {
    case "Load":
        let load = try Fields(json, "command", "episodeId", "playlistId", "position", "speed", "play")
        return .load(command: try load.value("command"), episodeId: try load.value("episodeId"),
                     playlistId: try load.value("playlistId"), position: try load.value("position"),
                     speed: try load.value("speed"), play: try load.value("play"))
    case "Play": return .play(command: try Fields(json, "command").value("command"))
    case "Pause": return .pause(command: try Fields(json, "command").value("command"))
    case "Stop": return .stop(command: try Fields(json, "command").value("command"))
    case "Seek":
        let seek = try Fields(json, "command", "position")
        return .seek(command: try seek.value("command"), position: try seek.value("position"))
    case "SetSpeed":
        let speed = try Fields(json, "command", "speed")
        return .setSpeed(command: try speed.value("command"), speed: try speed.value("speed"))
    case "Retry": return .retry(delayMillis: try Fields(json, "delayMillis").value("delayMillis"))
    case "ReportPosition":
        let report = try Fields(json, "episodeId", "playlistId", "position", "listenedSeconds")
        return .reportPosition(episodeId: try report.value("episodeId"), playlistId: try report.value("playlistId"),
                               position: try report.value("position"), listenedSeconds: try report.value("listenedSeconds"))
    case "RecordListening":
        let report = try Fields(json, "episodeId", "playlistId", "listenedSeconds")
        return .recordListening(episodeId: try report.value("episodeId"), playlistId: try report.value("playlistId"),
                                listenedSeconds: try report.value("listenedSeconds"))
    case "MarkPlayed":
        let entry = try Fields(json, "episodeId", "playlistId")
        return .markPlayed(episodeId: try entry.value("episodeId"), playlistId: try entry.value("playlistId"))
    case "Advance":
        let entry = try Fields(json, "episodeId", "playlistId")
        return .advance(episodeId: try entry.value("episodeId"), playlistId: try entry.value("playlistId"))
    case let other: throw FixtureError(description: "Unknown effect \(other)")
    }
}

private func sleepStatus(_ json: Any) throws -> CoreSleepStatus {
    switch try tag(json) {
    case "Until": return .until(at: try Fields(json, "at").value("at"))
    case "ChapterEnd": return .chapterEnd(position: try Fields(json, "position").value("position"))
    case "EpisodeEnd": _ = try Fields(json); return .episodeEnd
    case let other: throw FixtureError(description: "Unknown sleep status \(other)")
    }
}

private func prefetchDecision(_ name: String) throws -> CorePrefetchDecision {
    switch name {
    case "fetch": .fetch
    case "wait": .wait
    case "cancel": .cancel
    default: throw FixtureError(description: "Unknown decision \(name)")
    }
}

/// The fixture gives only the fields that matter to a step. This puts them over `status`,
/// which then has to stay the same.
private func overlay(_ expected: Fields, on status: CorePlaybackStatus) throws -> CorePlaybackStatus {
    var wanted = status
    for name in expected.values.keys {
        switch name {
        case "episodeId": wanted.episodeId = try expected.value(name)
        case "playlistId": wanted.playlistId = try expected.value(name)
        case "load": wanted.load = try expected.value(name)
        case "position": wanted.position = try expected.value(name)
        case "duration": wanted.duration = try expected.optional(name)
        case "speed": wanted.speed = try expected.value(name)
        case "playing": wanted.playing = try expected.value(name)
        case "buffering": wanted.buffering = try expected.value(name)
        case "finished": wanted.finished = try expected.value(name)
        case "ended": wanted.ended = try expected.value(name)
        case "failure": wanted.failure = try expected.optional(name, as: String.self).map(reason)
        case "sleep": wanted.sleep = try expected.optional(name, as: [String: Any].self).map(sleepStatus)
        default: throw FixtureError(description: "Unknown status field \(name)")
        }
    }
    return wanted
}

private func load(_ episode: String, at position: Double = 0, duration: Double? = 100) -> CorePlaybackInput {
    .load(CoreLoadRequest(episodeId: episode, playlistId: "q", position: position, speed: 1,
                          duration: duration, playedThreshold: nil, play: true))
}

private func state(_ command: UInt64, _ seconds: Double, duration: Double? = 100) -> CorePlaybackInput {
    .transport(command: command, event: .state(position: .source(seconds: seconds), duration: duration, playing: true))
}

private func ended(_ command: UInt64) -> CorePlaybackInput { .transport(command: command, event: .ended) }

@Suite("Playback contract through the Rust library", .timeLimit(.minutes(1)))
struct PlaybackContractFixtureTests {
    @Test("The fixture that Rust, TypeScript and Kotlin also run")
    func sharedFixture() throws {
        let repo = (0..<5).reduce(URL(fileURLWithPath: #filePath)) { url, _ in url.deletingLastPathComponent() }
        let data = try Data(contentsOf: repo.appending(path: "packages/core/tests/fixtures/playback-contract.json"))
        let fixture = try Fields(JSONSerialization.jsonObject(with: data), "contractVersion", "cases")
        #expect(try fixture.value("contractVersion") == 1)
        let cases = try fixture.value("cases", as: [Any].self).map { try Fields($0, "name", "steps") }
        var count = 0
        for playback in cases {
            let contract = CorePlaybackContract()
            for (index, json) in try playback.value("steps", as: [Any].self).enumerated() {
                let name = Comment(rawValue: "\(try playback.value("name", as: String.self)) [\(index)]")
                let step = try Fields(open: json)
                let at: Int64 = try step.value("at")
                count += 1
                if let prefetch = step.values["prefetch"] {
                    _ = try Fields(json, "at", "prefetch", "decision")
                    let facts = try Fields(prefetch, "bufferedTo", "skipOutro", "metered")
                    let decision = contract.prefetch(at: at, input: CorePrefetchInput(
                        bufferedTo: try facts.value("bufferedTo"), skipOutro: try facts.value("skipOutro"),
                        metered: try facts.value("metered")))
                    #expect(try decision == prefetchDecision(step.value("decision")), name)
                    continue
                }
                #expect(Set(step.values.keys).subtracting(["status"]) == ["at", "input", "effects"], name)
                let answer = contract.apply(at: at, input: try input(step.values["input"]))
                #expect(try answer.effects == step.value("effects", as: [Any].self).map(effect), name)
                #expect(answer.status == contract.status(), name)
                guard step.values["status"] != nil else { continue }
                if let expected = try step.optional("status", as: [String: Any].self) {
                    let status = try #require(answer.status, name)
                    #expect(try status == overlay(Fields(open: expected), on: status), name)
                } else {
                    #expect(answer.status == nil, name)
                }
            }
        }
        print("Playback contract fixture: \(cases.count) cases, \(count) steps")
        #expect(cases.count >= 34 && count >= 301)
    }

    @Test("Times AVPlayer can't give change nothing")
    func numbersThatAreNotNumbers() {
        let contract = CorePlaybackContract()
        _ = contract.apply(at: 0, input: load("a", at: 40))
        let before = contract.apply(at: 1, input: state(1, 40)).status
        let nothing = CorePlaybackAnswer(effects: [], status: before)
        for bad in [Double.nan, .infinity, -.infinity] {
            #expect(contract.apply(at: 2, input: .seek(position: bad)) == nothing)
            #expect(contract.apply(at: 2, input: .setSpeed(speed: bad)) == nothing)
            #expect(contract.apply(at: 2, input: .adoptPosition(position: bad)) == nothing)
            #expect(contract.apply(at: 2, input: state(1, bad)) == nothing)
        }
        // The duration of an item that is still opening is CMTime.indefinite.
        let indefinite = CoreTransportEvent.state(position: .source(seconds: 40), duration: .nan, playing: true)
        #expect(contract.apply(at: 2, input: .transport(command: 1, event: indefinite)).status == before)
        // A number that was never given can't shut out the real ones.
        #expect(contract.apply(at: 2, input: ended(.max)) == nothing)
        #expect(contract.apply(at: 1_001, input: state(1, 41)).status?.position == 41)
        let failed = CoreTransportEvent.failed(reason: .media, position: .source(seconds: .nan))
        let status = contract.apply(at: 1_002, input: .transport(command: 1, event: failed)).status
        #expect(status?.failure == .media && status?.position == 41)
    }

    @Test("Two players don't share a contract")
    func separateContracts() {
        let one = CorePlaybackContract(), two = CorePlaybackContract()
        _ = one.apply(at: 0, input: load("a"))
        #expect(two.status() == nil)
        #expect(two.apply(at: 0, input: .play) == CorePlaybackAnswer(effects: [], status: nil))
        #expect(two.apply(at: 0, input: load("b")).effects.count == 1)
        #expect(one.status()?.episodeId == "a")
    }

    @Test("Many threads never share a number or advance twice")
    func manyThreads() async throws {
        let contract = CorePlaybackContract()
        _ = contract.apply(at: 0, input: load("a"))
        _ = contract.apply(at: 0, input: state(1, 0))
        func together(_ work: @escaping @Sendable (Int) -> [CorePlaybackEffect]) async -> [CorePlaybackEffect] {
            await withTaskGroup(of: [CorePlaybackEffect].self) { group in
                for thread in 0..<8 { group.addTask { work(thread) } }
                return await group.reduce(into: []) { $0 += $1 }
            }
        }
        let seeks = await together { thread in
            (0..<100).flatMap { contract.apply(at: 1, input: .seek(position: Double(thread + $0) / 2)).effects }
        }
        let numbers = seeks.compactMap { if case let .seek(command, _) = $0 { command } else { nil } }
        #expect(numbers.sorted() == Array(2...801))

        // An end from before the last seek only starts the player again.
        let late = await together { contract.apply(at: 2, input: ended(UInt64($0) + 1)).effects }
        #expect(!late.isEmpty && late.allSatisfy { if case .play = $0 { true } else { false } })
        let newest = try #require(contract.apply(at: 3, input: .seek(position: 90)).effects.compactMap {
            if case let .seek(command, _) = $0 { command } else { nil }
        }.first)
        _ = contract.apply(at: 3, input: state(newest, 90))
        let ends = await together { _ in (0..<50).flatMap { _ in contract.apply(at: 4, input: ended(newest)).effects } }
        #expect(ends.filter { $0 == .advance(episodeId: "a", playlistId: "q") }.count == 1)

        // A callback that loses the race against Stop finds nothing to change.
        _ = contract.apply(at: 5, input: load("b"))
        #expect(contract.apply(at: 6, input: .stop).effects == [.stop(command: newest + 2)])
        #expect(await together { _ in contract.apply(at: 7, input: state(newest + 1, 50)).effects } == [])
        #expect(contract.status() == nil)
    }

    /// The smallest adapter that keeps its promises. One loop takes every input, because an
    /// actor would let the next one in while it waits for the store.
    @Test("An adapter stores Played before it advances")
    func storesBeforeAdvancing() async throws {
        let contract = CorePlaybackContract()
        let (inputs, queue) = AsyncStream.makeStream(of: (at: Int64, input: CorePlaybackInput).self)
        for (at, input) in [
            // Without a duration Played is only known at the end, in the same answer as Advance.
            (0, load("a", duration: nil)), (100, state(1, 0, duration: nil)),
            (200, .seek(position: 50)), (210, .seek(position: 100)),
            // From before both seeks, so the player has to start again.
            (220, ended(1)), (230, state(2, 50, duration: nil)),
            // One number, in the order they happened: the seek landed, then the audio ended.
            (300, state(4, 100, duration: nil)), (310, ended(4)), (320, ended(4))
        ] as [(Int64, CorePlaybackInput)] { queue.yield((at, input)) }

        var log: [String] = []
        for await (at, input) in inputs {
            for effect in contract.apply(at: at, input: input).effects {
                switch effect {
                case let .markPlayed(episode, _):
                    try await Task.sleep(for: .milliseconds(50))
                    log.append("stored \(episode)")
                case let .load(command, episode, _, _, _, _):
                    log.append("load \(episode) \(command)")
                    if episode == "b" { queue.finish() }
                case let .seek(command, _): log.append("seek \(command)")
                case let .play(command): log.append("play \(command)")
                case let .advance(episode, _):
                    log.append("advance \(episode)")
                    queue.yield((at, load("b")))
                default: break
                }
            }
        }
        #expect(log == ["load a 1", "seek 2", "seek 3", "play 4", "stored a", "advance a", "load b 5"])
        #expect(contract.status()?.episodeId == "b" && contract.status()?.load == 5)
    }
}

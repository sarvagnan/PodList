import Foundation
import PodListCore

/// How Play behaves, the same on every Device since protocol 13. `nil` was never chosen, which
/// differs from a chosen default: only that takes over what a Device had before.
public struct PlayChoices: Codable, Equatable, Sendable {
    public var playPlacement: PlayPlacement?
    public var playlistPlay: PlaylistPlay?
    /// Resume with context: go back a little when playing again after a pause.
    public var resumeContext: Bool?

    public init(playPlacement: PlayPlacement? = nil, playlistPlay: PlaylistPlay? = nil, resumeContext: Bool? = nil) {
        self.playPlacement = playPlacement
        self.playlistPlay = playlistPlay
        self.resumeContext = resumeContext
    }

    static func update(_ current: PlayChoices?, with choices: PlayChoices, ifUnset: Bool) -> PlayChoices? {
        let was = current ?? PlayChoices()
        let (first, second) = ifUnset ? (was, choices) : (choices, was)
        let next = PlayChoices(playPlacement: first.playPlacement ?? second.playPlacement,
                               playlistPlay: first.playlistPlay ?? second.playlistPlay,
                               resumeContext: first.resumeContext ?? second.resumeContext)
        return next == PlayChoices() ? current : next
    }

    /// Goes by the shared rules in the Rust library.
    ///
    /// `own` holds only what a person changed on this Device before the choices were shared, never a
    /// default nobody touched. `now` is what to go by, at any time. The rest is for carrying `own`
    /// over; go by it only with a State that came from the server (or a Standalone Device's own) and
    /// has no carry waiting to be sent. Record `carry` with `ifUnset`, and keep `own` until a later
    /// call, after that was sent, has no `carry`. Then forget `own`, and say what was `replaced`.
    public static func settle(shared: PlayChoices?, own: PlayChoices) throws -> Settled {
        let encoder = JSONEncoder()
        func json(_ value: PlayChoices) throws -> String { String(decoding: try encoder.encode(value), as: UTF8.self) }
        let answer = try coreSettlePlayChoicesJson(sharedJson: shared.map(json), ownJson: json(own))
        return try JSONDecoder().decode(Settled.self, from: Data(answer.utf8))
    }

    public struct Settled: Decodable, Equatable, Sendable {
        public let carry: PlayChoices?
        public let replaced: [Replaced]
        /// Every choice is present.
        public let now: PlayChoices
    }

    /// A choice made on this Device that another Device's replaced.
    public enum Replaced: Decodable, Equatable, Sendable {
        case playPlacement(from: PlayPlacement, to: PlayPlacement)
        case playlistPlay(from: PlaylistPlay, to: PlaylistPlay)
        case resumeContext(from: Bool, to: Bool)

        private enum CodingKeys: String, CodingKey { case setting, from, to }
        private enum Setting: String, Decodable { case playPlacement, playlistPlay, resumeContext }

        public init(from decoder: any Decoder) throws {
            let c = try decoder.container(keyedBy: CodingKeys.self)
            func value<T: Decodable>(_ key: CodingKeys) throws -> T { try c.decode(T.self, forKey: key) }
            switch try c.decode(Setting.self, forKey: .setting) {
            case .playPlacement: self = .playPlacement(from: try value(.from), to: try value(.to))
            case .playlistPlay: self = .playlistPlay(from: try value(.from), to: try value(.to))
            case .resumeContext: self = .resumeContext(from: try value(.from), to: try value(.to))
            }
        }
    }
}

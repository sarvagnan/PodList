public enum TrimSilence: String, Codable, Sendable { case off, gentle, balanced, aggressive }
public enum EnhanceSpeech: String, Codable, Sendable { case off, light, strong }

/// Missing choices inherit. Explicit false and off remain in the saved override.
public struct AudioChoices: Codable, Equatable, Sendable {
    public var trimSilence: TrimSilence?
    public var normalizeVolume: Bool?
    public var enhanceSpeech: EnhanceSpeech?
    public var monoAudio: Bool?

    public init(trimSilence: TrimSilence? = nil, normalizeVolume: Bool? = nil,
                enhanceSpeech: EnhanceSpeech? = nil, monoAudio: Bool? = nil) {
        self.trimSilence = trimSilence
        self.normalizeVolume = normalizeVolume
        self.enhanceSpeech = enhanceSpeech
        self.monoAudio = monoAudio
    }
}

public struct ResolvedAudio: Equatable, Sendable {
    public let trimSilence: TrimSilence
    public let normalizeVolume: Bool
    public let enhanceSpeech: EnhanceSpeech
    public let monoAudio: Bool
    public let volumeBoost: Bool
}

public struct AudioSettings: Codable, Equatable, Sendable {
    public private(set) var defaults = AudioChoices()
    public private(set) var subscriptions: [String: AudioChoices] = [:]

    public init() {}

    public func choices(for id: String?) -> AudioChoices {
        guard let id else { return defaults }
        return subscriptions[id] ?? AudioChoices()
    }

    mutating func update(_ settings: AudioChoices, for id: String?) {
        if let id { subscriptions[id] = settings == AudioChoices() ? nil : settings }
        else { defaults = settings }
    }

    public func resolve(_ id: String, legacyBoost: Bool) -> ResolvedAudio {
        let local = subscriptions[id]
        let normalize = local?.normalizeVolume ?? defaults.normalizeVolume ?? false
        return ResolvedAudio(trimSilence: local?.trimSilence ?? defaults.trimSilence ?? .off,
                             normalizeVolume: normalize,
                             enhanceSpeech: local?.enhanceSpeech ?? defaults.enhanceSpeech ?? .off,
                             monoAudio: local?.monoAudio ?? defaults.monoAudio ?? false,
                             volumeBoost: legacyBoost && !normalize)
    }
}

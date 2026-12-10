import Foundation

public struct ParsedEpisode: Codable, Equatable, Sendable {
    public let guid: String
    public let title: String
    public let description: String
    public let published: Int64
    public let duration: Double?
    public let audioUrl: String
    public let artworkUrl: String?
    public let chaptersUrl: String?
    public let link: String?
}
public struct ParsedFeed: Codable, Equatable, Sendable {
    public let title: String
    public let author: String?
    public let description: String?
    public let artworkUrl: String?
    public let episodes: [ParsedEpisode]
    public let link: String?
}
public struct FeedFailure: Error, Sendable { public let reason: String }

public enum FeedParser {
    public static let sizeLimit = 32 * 1024 * 1024

    public static func duration(_ raw: String?) -> Double? {
        guard let raw else { return nil }
        let parts = raw.split(separator: ":", omittingEmptySubsequences: false)
        guard parts.count <= 3 else { return nil }
        var total = 0.0
        for part in parts {
            let trimmed = trimWhitespace(part)
            guard let value = trimmed.isEmpty ? 0 : Double(trimmed), value.isFinite, value >= 0 else { return nil }
            total = total * 60 + value
        }
        return total.isFinite ? total : nil
    }

    public static func parse(_ xml: String) throws -> ParsedFeed {
        guard xml.utf8.count <= sizeLimit else { throw FeedFailure(reason: "XML is too large") }
        let handler = FeedHandler()
        try FeedXML(xml).read(open: handler.open, close: handler.close, text: handler.text)
        return try handler.feed()
    }

    private static func trimWhitespace(_ s: Substring) -> Substring {
        var start = s.startIndex
        var end = s.endIndex
        while start < end, s[start].isWhitespace { start = s.index(after: start) }
        while end > start {
            let prev = s.index(before: end)
            if s[prev].isWhitespace { end = prev } else { break }
        }
        return s[start..<end]
    }

    // MARK: - Fast Zero-Allocation ASCII Date Parser

    fileprivate static func date(_ raw: String?) -> Int64 {
        guard var raw, !raw.isEmpty else { return 0 }
        let fastResult: Int64? = raw.withUTF8 { bytes in
            parseDateFast(bytes)
        }
        if let fastResult { return fastResult }
        // Fast reject strings with no ASCII digits (e.g. "bad date").
        if !raw.utf8.contains(where: { $0 >= 0x30 && $0 <= 0x39 }) { return 0 }
        return parseDateFallback(raw)
    }

    private static func parseDateFast(_ bytes: UnsafeBufferPointer<UInt8>) -> Int64? {
        var start = 0
        var end = bytes.count
        while start < end && isASCIIWhitespace(bytes[start]) { start += 1 }
        while end > start && isASCIIWhitespace(bytes[end - 1]) { end -= 1 }
        let len = end - start
        guard len >= 8 else { return nil }

        // Check ISO 8601: starts with 4 ASCII digits followed by '-'
        if len >= 10,
           isDigit(bytes[start]), isDigit(bytes[start + 1]),
           isDigit(bytes[start + 2]), isDigit(bytes[start + 3]),
           bytes[start + 4] == 0x2D { // '-'
            return parseISO8601(bytes, start: start, end: end)
        }

        // Check RFC 2822 / RSS date: optional "Mon, " then "d MMM yyyy HH:mm[:ss] TZ"
        return parseRFC2822(bytes, start: start, end: end)
    }

    private static func parseISO8601(_ bytes: UnsafeBufferPointer<UInt8>, start: Int, end: Int) -> Int64? {
        let len = end - start
        guard len >= 10,
              let year = parseFixedDigits(bytes, at: start, count: 4),
              bytes[start + 4] == 0x2D,
              let month = parseFixedDigits(bytes, at: start + 5, count: 2),
              bytes[start + 7] == 0x2D,
              let day = parseFixedDigits(bytes, at: start + 8, count: 2),
              month >= 1, month <= 12, day >= 1, day <= daysInMonth(year, month) else {
            return nil
        }
        let days = daysFromCivil(year: year, month: month, day: day)
        // Date-only: YYYY-MM-DD
        if len == 10 {
            return days * 86_400_000
        }
        // Full internet date-time: YYYY-MM-DDTHH:mm:ss[.fff](Z|±HH:MM|±HHMM)
        guard len >= 20 else { return nil }
        let sep = bytes[start + 10]
        guard sep == 0x54 || sep == 0x74 || sep == 0x20 else { return nil } // 'T', 't', ' '
        guard let hour = parseFixedDigits(bytes, at: start + 11, count: 2),
              bytes[start + 13] == 0x3A,
              let minute = parseFixedDigits(bytes, at: start + 14, count: 2),
              bytes[start + 16] == 0x3A,
              let second = parseFixedDigits(bytes, at: start + 17, count: 2),
              hour <= 23, minute <= 59, second <= 59 else {
            return nil
        }
        var i = start + 19
        var fracMillis: Int64 = 0
        if i < end && (bytes[i] == 0x2E || bytes[i] == 0x2C) { // '.' or ','
            i += 1
            let fracStart = i
            var digitsParsed = 0
            while i < end && isDigit(bytes[i]) {
                if digitsParsed < 3 {
                    fracMillis = fracMillis * 10 + Int64(bytes[i] - 0x30)
                    digitsParsed += 1
                }
                i += 1
            }
            guard i > fracStart else { return nil }
            while digitsParsed < 3 {
                fracMillis *= 10
                digitsParsed += 1
            }
        }
        guard i < end else { return nil }
        let tzOffsetSeconds: Int64
        let tzByte = bytes[i]
        if tzByte == 0x5A || tzByte == 0x7A { // 'Z' or 'z'
            guard i + 1 == end else { return nil }
            tzOffsetSeconds = 0
        } else if tzByte == 0x2B || tzByte == 0x2D { // '+' or '-'
            let sign: Int64 = tzByte == 0x2B ? 1 : -1
            let rem = end - (i + 1)
            if rem == 5 && bytes[i + 3] == 0x3A { // ±HH:MM
                guard let tzH = parseFixedDigits(bytes, at: i + 1, count: 2),
                      let tzM = parseFixedDigits(bytes, at: i + 4, count: 2),
                      tzH <= 23, tzM <= 59 else { return nil }
                tzOffsetSeconds = sign * Int64(tzH * 3600 + tzM * 60)
            } else if rem == 4 { // ±HHMM
                guard let tzH = parseFixedDigits(bytes, at: i + 1, count: 2),
                      let tzM = parseFixedDigits(bytes, at: i + 3, count: 2),
                      tzH <= 23, tzM <= 59 else { return nil }
                tzOffsetSeconds = sign * Int64(tzH * 3600 + tzM * 60)
            } else {
                return nil
            }
        } else {
            return nil
        }
        let epochSeconds = days * 86_400 + Int64(hour * 3600 + minute * 60 + second) - tzOffsetSeconds
        return epochSeconds * 1_000 + fracMillis
    }

    private static func parseRFC2822(_ bytes: UnsafeBufferPointer<UInt8>, start: Int, end: Int) -> Int64? {
        var i = start
        // Optional 3-letter weekday prefix: e.g. "Mon, "
        if end - i >= 4,
           isASCIILetter(bytes[i]), isASCIILetter(bytes[i + 1]), isASCIILetter(bytes[i + 2]),
           bytes[i + 3] == 0x2C { // ','
            i += 4
            while i < end && isASCIIWhitespace(bytes[i]) { i += 1 }
        }

        // Day: 1 or 2 digits
        guard i < end, isDigit(bytes[i]) else { return nil }
        var day = Int(bytes[i] - 0x30)
        i += 1
        if i < end, isDigit(bytes[i]) {
            day = day * 10 + Int(bytes[i] - 0x30)
            i += 1
        }
        guard i < end, isASCIIWhitespace(bytes[i]) else { return nil }
        while i < end && isASCIIWhitespace(bytes[i]) { i += 1 }

        // Month: 3 ASCII letters
        guard end - i >= 3, let month = parseMonth3(bytes, at: i) else { return nil }
        i += 3
        guard i < end, isASCIIWhitespace(bytes[i]) else { return nil }
        while i < end && isASCIIWhitespace(bytes[i]) { i += 1 }

        // Year: 4 digits or 2 digits (RSS 2-digit year rule: >= 50 -> 1900+, else 2000+)
        let yearStart = i
        var year = 0
        while i < end && isDigit(bytes[i]) {
            year = year * 10 + Int(bytes[i] - 0x30)
            i += 1
            if i - yearStart > 4 { return nil }
        }
        let yearDigits = i - yearStart
        if yearDigits == 2 {
            year = year >= 50 ? 1900 + year : 2000 + year
        } else if yearDigits != 4 {
            return nil
        }
        guard day >= 1, day <= daysInMonth(year, month) else { return nil }

        guard i < end, isASCIIWhitespace(bytes[i]) else { return nil }
        while i < end && isASCIIWhitespace(bytes[i]) { i += 1 }

        // Time: HH:mm or HH:mm:ss (also allows single-digit hour just in case)
        guard i < end, isDigit(bytes[i]) else { return nil }
        var hour = Int(bytes[i] - 0x30)
        i += 1
        if i < end, isDigit(bytes[i]) {
            hour = hour * 10 + Int(bytes[i] - 0x30)
            i += 1
        }
        guard i < end, bytes[i] == 0x3A else { return nil } // ':'
        i += 1
        guard let minute = parseFixedDigits(bytes, at: i, count: 2) else { return nil }
        i += 2
        var second = 0
        if i < end && bytes[i] == 0x3A { // ':ss'
            i += 1
            guard let s = parseFixedDigits(bytes, at: i, count: 2) else { return nil }
            second = s
            i += 2
        }
        guard hour <= 23, minute <= 59, second <= 59 else { return nil }

        guard i < end, isASCIIWhitespace(bytes[i]) else { return nil }
        while i < end && isASCIIWhitespace(bytes[i]) { i += 1 }
        guard i < end else { return nil }

        // Timezone: ±HHMM, ±HH:MM, or known abbreviation (GMT, UTC, UT, Z, EST/EDT, CST/CDT, MST/MDT, PST/PDT)
        guard let tzOffsetSeconds = parseRFC2822TimeZone(bytes, start: i, end: end) else { return nil }
        let days = daysFromCivil(year: year, month: month, day: day)
        let epochSeconds = days * 86_400 + Int64(hour * 3600 + minute * 60 + second) - tzOffsetSeconds
        return epochSeconds * 1_000
    }

    private static func parseRFC2822TimeZone(_ bytes: UnsafeBufferPointer<UInt8>, start: Int, end: Int) -> Int64? {
        let len = end - start
        let first = bytes[start]
        if first == 0x2B || first == 0x2D { // '+' or '-'
            let sign: Int64 = first == 0x2B ? 1 : -1
            if len == 5 { // ±HHMM
                guard let h = parseFixedDigits(bytes, at: start + 1, count: 2),
                      let m = parseFixedDigits(bytes, at: start + 3, count: 2),
                      h <= 23, m <= 59 else { return nil }
                return sign * Int64(h * 3600 + m * 60)
            } else if len == 6 && bytes[start + 3] == 0x3A { // ±HH:MM
                guard let h = parseFixedDigits(bytes, at: start + 1, count: 2),
                      let m = parseFixedDigits(bytes, at: start + 4, count: 2),
                      h <= 23, m <= 59 else { return nil }
                return sign * Int64(h * 3600 + m * 60)
            }
            return nil
        }
        if len == 1 && (first == 0x5A || first == 0x7A) { return 0 } // Z
        if len == 2 {
            let a = toUpper(bytes[start]), b = toUpper(bytes[start + 1])
            if a == 0x55 && b == 0x54 { return 0 } // UT
            return nil
        }
        if len == 3 {
            let a = toUpper(bytes[start]), b = toUpper(bytes[start + 1]), c = toUpper(bytes[start + 2])
            let code = (UInt32(a) << 16) | (UInt32(b) << 8) | UInt32(c)
            switch code {
            case 0x474D54, 0x555443: return 0           // GMT, UTC
            case 0x454454: return -4 * 3600             // EDT
            case 0x455354, 0x434454: return -5 * 3600   // EST, CDT
            case 0x435354, 0x4D4454: return -6 * 3600   // CST, MDT
            case 0x4D5354, 0x504454: return -7 * 3600   // MST, PDT
            case 0x505354: return -8 * 3600             // PST
            default: return nil
            }
        }
        return nil
    }

    @inline(__always)
    private static func isASCIIWhitespace(_ b: UInt8) -> Bool {
        b == 0x20 || b == 0x09 || b == 0x0A || b == 0x0D
    }

    @inline(__always)
    private static func isDigit(_ b: UInt8) -> Bool {
        b >= 0x30 && b <= 0x39
    }

    @inline(__always)
    private static func isASCIILetter(_ b: UInt8) -> Bool {
        (b >= 0x41 && b <= 0x5A) || (b >= 0x61 && b <= 0x7A)
    }

    @inline(__always)
    private static func toUpper(_ b: UInt8) -> UInt8 {
        (b >= 0x61 && b <= 0x7A) ? (b - 32) : b
    }

    @inline(__always)
    private static func parseFixedDigits(_ bytes: UnsafeBufferPointer<UInt8>, at offset: Int, count: Int) -> Int? {
        guard offset + count <= bytes.count else { return nil }
        var value = 0
        for k in 0..<count {
            let b = bytes[offset + k]
            guard isDigit(b) else { return nil }
            value = value * 10 + Int(b - 0x30)
        }
        return value
    }

    private static func parseMonth3(_ bytes: UnsafeBufferPointer<UInt8>, at offset: Int) -> Int? {
        let a = toUpper(bytes[offset])
        let b = toUpper(bytes[offset + 1])
        let c = toUpper(bytes[offset + 2])
        let code = (UInt32(a) << 16) | (UInt32(b) << 8) | UInt32(c)
        switch code {
        case 0x4A414E: return 1  // JAN
        case 0x464542: return 2  // FEB
        case 0x4D4152: return 3  // MAR
        case 0x415052: return 4  // APR
        case 0x4D4159: return 5  // MAY
        case 0x4A554E: return 6  // JUN
        case 0x4A554C: return 7  // JUL
        case 0x415547: return 8  // AUG
        case 0x534550: return 9  // SEP
        case 0x4F4354: return 10 // OCT
        case 0x4E4F56: return 11 // NOV
        case 0x444543: return 12 // DEC
        default: return nil
        }
    }

    @inline(__always)
    private static func isLeapYear(_ y: Int) -> Bool {
        (y % 4 == 0 && y % 100 != 0) || (y % 400 == 0)
    }

    @inline(__always)
    private static func daysInMonth(_ y: Int, _ m: Int) -> Int {
        switch m {
        case 1, 3, 5, 7, 8, 10, 12: return 31
        case 4, 6, 9, 11: return 30
        case 2: return isLeapYear(y) ? 29 : 28
        default: return 0
        }
    }

    /// Howard Hinnant's Gregorian civil-to-days-since-Unix-epoch algorithm.
    @inline(__always)
    private static func daysFromCivil(year: Int, month: Int, day: Int) -> Int64 {
        let y = Int64(month <= 2 ? year - 1 : year)
        let era = (y >= 0 ? y : y - 399) / 400
        let yoe = y - era * 400
        let m = Int64(month)
        let doy = (153 * (m + (m > 2 ? -3 : 9)) + 2) / 5 + Int64(day) - 1
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy
        return era * 146_097 + doe - 719_468
    }

    // Thread-cached fallback formatters for exotic/non-standard timezone abbreviations.
    private final class ThreadDateFormatters {
        let isoFractional: ISO8601DateFormatter
        let isoPlain: ISO8601DateFormatter
        let formatters: [DateFormatter]

        init() {
            let isoF = ISO8601DateFormatter()
            isoF.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
            self.isoFractional = isoF

            let isoP = ISO8601DateFormatter()
            isoP.formatOptions = [.withInternetDateTime]
            self.isoPlain = isoP

            let formats = [
                "d MMM yyyy HH:mm:ss Z",
                "d MMM yyyy HH:mm Z",
                "d MMM yyyy HH:mm:ss z",
                "d MMM yyyy HH:mm:ss ZZZZZ",
                "d MMM yy HH:mm:ss Z",
                "yyyy-MM-dd",
            ]
            let locale = Locale(identifier: "en_US_POSIX")
            let calendar = Calendar(identifier: .gregorian)
            let timeZone = TimeZone(secondsFromGMT: 0)
            let twoDigitStart = Date(timeIntervalSince1970: -631_152_000) // 1950-01-01
            self.formatters = formats.map { format in
                let f = DateFormatter()
                f.locale = locale
                f.calendar = calendar
                f.timeZone = timeZone
                f.isLenient = false
                f.twoDigitStartDate = twoDigitStart
                f.dateFormat = format
                return f
            }
        }
    }

    private static let formatterThreadKey = "app.podlist.FeedParser.dateFormatters"

    private static var fallbackFormatters: ThreadDateFormatters {
        let dict = Thread.current.threadDictionary
        if let existing = dict[formatterThreadKey] as? ThreadDateFormatters {
            return existing
        }
        let created = ThreadDateFormatters()
        dict[formatterThreadKey] = created
        return created
    }

    private static func parseDateFallback(_ raw: String) -> Int64 {
        let cached = fallbackFormatters
        if let date = cached.isoFractional.date(from: raw) { return Int64(date.timeIntervalSince1970 * 1000) }
        if let date = cached.isoPlain.date(from: raw) { return Int64(date.timeIntervalSince1970 * 1000) }
        var text = raw.replacingOccurrences(of: #"^[A-Za-z]{3},\s*"#, with: "", options: .regularExpression)
        // Normalize the RSS two-digit year explicitly; DateFormatter otherwise accepts it as year 26.
        let parts = text.split(whereSeparator: { $0.isWhitespace })
        if parts.count >= 3, parts[2].count == 2, let year = Int(parts[2]), parts[1].allSatisfy({ $0.isLetter }) {
            text = ([String(parts[0]), String(parts[1]), String(year >= 50 ? 1900 + year : 2000 + year)] + parts.dropFirst(3).map(String.init)).joined(separator: " ")
        }
        for formatter in cached.formatters {
            if let date = formatter.date(from: text) { return Int64((date.timeIntervalSince1970 * 1000).rounded()) }
        }
        return 0
    }
}

/// Only the first child of each name counts, and only its direct text (or CDATA).
private final class Fields {
    let wanted: Set<String>
    let attributes: [String: String]
    private var seen: Set<String> = []
    private var values: [String: String] = [:]
    init(_ wanted: Set<String>, _ attributes: [String: String] = [:]) { self.wanted = wanted; self.attributes = attributes }
    func open(_ name: String, attributes: [String: String]) -> Bool {
        guard wanted.contains(name) || self.attributes[name] != nil, seen.insert(name).inserted else { return false }
        if let attribute = self.attributes[name], let raw = attributes[attribute] {
            set(name, raw)
        }
        return wanted.contains(name)
    }
    func set(_ name: String, _ value: String) { if !value.isEmpty { values[name] = value } }
    subscript(_ key: String) -> String? { values[key] }
}

private final class FeedHandler {
    private static let channelWanted: Set<String> = ["link", "title", "itunes:author", "itunes:owner", "description", "itunes:summary"]
    private static let channelAttributes: [String: String] = ["itunes:image": "href"]
    private static let imageWanted: Set<String> = ["url"]
    private static let itemWanted: Set<String> = ["link", "guid", "title", "itunes:title", "content:encoded", "description", "itunes:summary", "pubDate", "itunes:duration"]
    private static let itemAttributes: [String: String] = ["enclosure": "url", "itunes:image": "href", "podcast:chapters": "url"]

    private var root: String?
    private var depth = 0
    private var channelSeen = false
    private var inChannel = false
    private let channel = Fields(channelWanted, channelAttributes)
    private var imageSeen = false
    private var inImage = false
    private let image = Fields(imageWanted)
    private var item: Fields?
    private var episodes: [ParsedEpisode] = []
    private var target: Fields?
    private var field: String?
    private var fieldDepth = 0
    private var value = ""
    func open(_ name: String, attributes: [String: String]) {
        depth += 1
        if field != nil { return }
        var fields: Fields?
        switch depth {
        case 1: root = name
        case 2:
            if name == "channel" && !channelSeen { channelSeen = true; inChannel = true }
        case 3 where inChannel:
            if name == "item" {
                item = Fields(Self.itemWanted, Self.itemAttributes)
            } else if name == "image" && !imageSeen { imageSeen = true; inImage = true }
            else { fields = channel }
        case 4: fields = item ?? (inImage ? image : nil)
        default: break
        }
        if let fields, fields.open(name, attributes: attributes) { target = fields; field = name; fieldDepth = depth; value = "" }
    }
    func text(_ text: String) { if field != nil && depth == fieldDepth { value += text } }
    func close(_ name: String) {
        if let field, depth == fieldDepth { target?.set(field, value); self.field = nil; target = nil }
        if inChannel && depth == 3 && name == "item" { if let item { finish(item) }; item = nil }
        if inChannel && depth == 3 && name == "image" { inImage = false }
        if inChannel && depth == 2 { inChannel = false }
        depth -= 1
    }
    private func finish(_ item: Fields) {
        guard let audio = item["enclosure"] else { return }
        episodes.append(ParsedEpisode(guid: item["guid"] ?? audio, title: item["title"] ?? item["itunes:title"] ?? "Untitled episode",
                                      description: item["content:encoded"] ?? item["description"] ?? item["itunes:summary"] ?? "",
                                      published: FeedParser.date(item["pubDate"]), duration: FeedParser.duration(item["itunes:duration"]),
                                      audioUrl: audio, artworkUrl: item["itunes:image"], chaptersUrl: item["podcast:chapters"], link: item["link"]))
    }
    func feed() throws -> ParsedFeed {
        guard root == "rss", channelSeen, let title = channel["title"] else { throw FeedFailure(reason: "RSS channel must have a title") }
        return ParsedFeed(title: title, author: channel["itunes:author"] ?? channel["itunes:owner"],
                          description: channel["description"] ?? channel["itunes:summary"], artworkUrl: channel["itunes:image"] ?? image["url"],
                          episodes: episodes, link: channel["link"])
    }
}

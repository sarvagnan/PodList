import Foundation

/// RSS-only, non-validating lexer. No I/O, entity declarations or recursive descent.
/// A closing tag pops one element regardless of its name, as on the server. EOF
/// retains completed fields/attributes but drops the final unfinished text run.
internal final class FeedXML {
    private let xml: [UInt8]
    private var pos = 0

    init(_ source: String) {
        let utf8 = source.utf8
        if utf8.contains(13) {
            var normalized: [UInt8] = []
            normalized.reserveCapacity(utf8.count)
            var pendingCR = false
            for b in utf8 {
                if pendingCR {
                    normalized.append(10)
                    pendingCR = false
                    if b == 10 { continue }
                }
                if b == 13 {
                    pendingCR = true
                } else {
                    normalized.append(b)
                }
            }
            if pendingCR { normalized.append(10) }
            xml = normalized
        } else {
            xml = Array(utf8)
        }
    }

    @inline(__always)
    private static func whitespace(_ c: UInt8) -> Bool { c == 32 || c == 9 || c == 10 || c == 13 }

    private static let cdataMarker: [UInt8] = Array("<![CDATA[".utf8)

    @inline(__always)
    private static func findByte(_ base: UnsafePointer<UInt8>, from start: Int, count: Int, byte: UInt8) -> Int? {
        guard start < count else { return nil }
        guard let ptr = memchr(base.advanced(by: start), Int32(byte), count - start) else { return nil }
        return base.distance(to: ptr.assumingMemoryBound(to: UInt8.self))
    }

    private static func findAfterCommentEnd(_ base: UnsafePointer<UInt8>, from start: Int, count: Int) throws -> Int {
        var i = start
        while i + 2 < count {
            guard let dash = findByte(base, from: i, count: count - 2, byte: 45) else { break }
            if base[dash + 1] == 45 && base[dash + 2] == 62 { return dash + 3 }
            i = dash + 1
        }
        throw FeedFailure(reason: "Unclosed XML token")
    }

    private static func findAfterCDATAEnd(_ base: UnsafePointer<UInt8>, from start: Int, count: Int) throws -> Int {
        var i = start
        while i + 2 < count {
            guard let bracket = findByte(base, from: i, count: count - 2, byte: 93) else { break }
            if base[bracket + 1] == 93 && base[bracket + 2] == 62 { return bracket + 3 }
            i = bracket + 1
        }
        throw FeedFailure(reason: "Unclosed XML token")
    }

    private static func findAfterPIEnd(_ base: UnsafePointer<UInt8>, from start: Int, count: Int) throws -> Int {
        var i = start
        while i + 1 < count {
            guard let q = findByte(base, from: i, count: count - 1, byte: 63) else { break }
            if base[q + 1] == 62 { return q + 2 }
            i = q + 1
        }
        throw FeedFailure(reason: "Unclosed XML token")
    }

    private static func skipDeclaration(_ base: UnsafePointer<UInt8>, pos: inout Int, count: Int) throws {
        var brackets = 0
        var quote: UInt8 = 0
        pos += 2
        while pos < count {
            let c = base[pos]
            pos += 1
            if quote != 0 {
                if c == quote { quote = 0 }
                continue
            }
            if c == 60 && pos + 2 < count && base[pos] == 33 && base[pos + 1] == 45 && base[pos + 2] == 45 {
                pos = try findAfterCommentEnd(base, from: pos + 3, count: count)
                continue
            }
            switch c {
            case 34, 39: quote = c
            case 91: brackets += 1
            case 93: if brackets > 0 { brackets -= 1 }
            case 62: if brackets == 0 { return }
            default: break
            }
        }
        throw FeedFailure(reason: "Unclosed XML declaration")
    }

    private static func trimWhitespace(_ raw: String) -> String {
        guard !raw.isEmpty else { return raw }
        let utf8 = raw.utf8
        if let first = utf8.first, let last = utf8.last,
           first < 128 && last < 128 &&
           !whitespace(first) && !whitespace(last) {
            return raw
        }
        return raw.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    func read(open: (String, [String: String]) -> Void, close: (String) -> Void, text: (String) -> Void) throws {
        try xml.withUnsafeBufferPointer { buf in
            let count = buf.count
            guard let base = buf.baseAddress, count > 0 else { return }
            var stack: [String] = []
            stack.reserveCapacity(16)
            var pending = ""

            @inline(__always)
            func makeString(_ start: Int, _ end: Int) -> String {
                String(decoding: UnsafeBufferPointer(start: base.advanced(by: start), count: end - start), as: UTF8.self)
            }

            @inline(__always)
            func flush() {
                guard !pending.isEmpty else { return }
                let trimmed = Self.trimWhitespace(pending)
                pending.removeAll(keepingCapacity: true)
                if !trimmed.isEmpty {
                    text(Self.decode(trimmed))
                }
            }

            var p = pos
            while p < count {
                if base[p] != 60 {
                    let start = p
                    let nextLT = Self.findByte(base, from: p, count: count, byte: 60) ?? count
                    p = nextLT
                    if pending.isEmpty {
                        // Trim leading/trailing ASCII whitespace before allocating pending text.
                        var s = start
                        while s < p && Self.whitespace(base[s]) { s += 1 }
                        if s < p {
                            pending = makeString(s, p)
                        }
                    } else {
                        pending += makeString(start, p)
                    }
                    continue
                }

                // base[p] == 60 ('<')
                let next: UInt8 = p + 1 < count ? base[p + 1] : 0
                if next == 47 { // "</"
                    flush()
                    guard let gt = Self.findByte(base, from: p + 2, count: count, byte: 62) else {
                        throw FeedFailure(reason: "Unclosed XML token")
                    }
                    p = gt + 1
                    if let name = stack.popLast() { close(name) }
                } else if next == 33 { // "<!"
                    if p + 3 < count && base[p + 2] == 45 && base[p + 3] == 45 { // "<!--"
                        p = try Self.findAfterCommentEnd(base, from: p + 4, count: count)
                    } else if p + 9 <= count && memcmp(base.advanced(by: p), Self.cdataMarker, 9) == 0 {
                        flush()
                        let end = try Self.findAfterCDATAEnd(base, from: p + 9, count: count)
                        text(makeString(p + 9, end - 3))
                        p = end
                    } else {
                        try Self.skipDeclaration(base, pos: &p, count: count)
                    }
                } else if next == 63 { // "<?"
                    flush()
                    p = try Self.findAfterPIEnd(base, from: p + 2, count: count)
                } else {
                    flush()
                    p += 1
                    let nameStart = p
                    while p < count {
                        let c = base[p]
                        if Self.whitespace(c) || c == 47 || c == 62 { break }
                        p += 1
                    }
                    guard p > nameStart else { throw FeedFailure(reason: "Missing tag name") }
                    let name = makeString(nameStart, p)
                    var attributes: [String: String] = [:]
                    var selfClosing = false
                    while true {
                        while p < count && Self.whitespace(base[p]) { p += 1 }
                        guard p < count else { throw FeedFailure(reason: "Unclosed opening tag") }
                        let ch = base[p]
                        if ch == 62 { p += 1; break }
                        if ch == 47 && p + 1 < count && base[p + 1] == 62 { selfClosing = true; p += 2; break }
                        let keyStart = p
                        while p < count {
                            let c = base[p]
                            if Self.whitespace(c) || c == 61 || c == 60 || c == 62 { break }
                            if c == 47 && p + 1 < count && base[p + 1] == 62 { break }
                            p += 1
                        }
                        guard p > keyStart else { throw FeedFailure(reason: "Invalid attribute") }
                        let key = makeString(keyStart, p)
                        while p < count && Self.whitespace(base[p]) { p += 1 }
                        if p < count && base[p] == 61 {
                            p += 1
                            while p < count && Self.whitespace(base[p]) { p += 1 }
                            if p < count && (base[p] == 34 || base[p] == 39) {
                                let quote = base[p]; p += 1
                                let valueStart = p
                                guard let closeQuote = Self.findByte(base, from: p, count: count, byte: quote) else {
                                    throw FeedFailure(reason: "Unclosed attribute")
                                }
                                p = closeQuote
                                let trimmed = Self.trimWhitespace(makeString(valueStart, p))
                                attributes[key] = Self.decode(trimmed)
                                p += 1
                            }
                        }
                    }
                    guard selfClosing || stack.count <= 100 else { throw FeedFailure(reason: "XML nesting is too deep") }
                    open(name, attributes)
                    if selfClosing { close(name) } else { stack.append(name) }
                }
            }
            pos = p
            // The reference parser never saves its final pending text at EOF.
            while let name = stack.popLast() { close(name) }
        }
    }

    // fast-xml-parser htmlEntities: XML + COMMON_HTML + CURRENCY. Decode once.
    private static let entities: [String: String] = [
        "amp": "&", "apos": "'", "gt": ">", "lt": "<", "quot": "\"",
        "nbsp": "\u{a0}", "copy": "©", "reg": "®", "trade": "™", "mdash": "—", "ndash": "–",
        "hellip": "…", "laquo": "«", "raquo": "»", "lsquo": "‘", "rsquo": "’", "ldquo": "“", "rdquo": "”",
        "bull": "•", "para": "¶", "sect": "§", "deg": "°", "frac12": "½", "frac14": "¼", "frac34": "¾",
        "cent": "¢", "pound": "£", "curren": "¤", "yen": "¥", "euro": "€", "dollar": "$", "fnof": "ƒ",
        "inr": "₹", "af": "؋", "birr": "ብር", "peso": "₱", "rub": "₽", "won": "₩", "yuan": "¥", "cedil": "¸"
    ]
    private static func decode(_ raw: String) -> String {
        guard raw.utf8.contains(38) else { return raw }
        var copy = raw
        return copy.withUTF8 { bytes in
            guard let base = bytes.baseAddress else { return raw }
            let count = bytes.count
            var out: [UInt8] = []
            out.reserveCapacity(count)
            var i = 0
            while i < count {
                guard let ampPtr = memchr(base.advanced(by: i), Int32(38), count - i) else {
                    out.append(contentsOf: UnsafeBufferPointer(start: base.advanced(by: i), count: count - i))
                    break
                }
                let amp = base.distance(to: ampPtr.assumingMemoryBound(to: UInt8.self))
                if amp > i {
                    out.append(contentsOf: UnsafeBufferPointer(start: base.advanced(by: i), count: amp - i))
                }
                // Scan forward for ';' starting after '&', validating entity token grammar:
                // #x[0-9a-fA-F]+ | #X[0-9a-fA-F]+ | #[0-9]+ | [a-zA-Z][a-zA-Z0-9]*
                var j = amp + 1
                var decoded: [UInt8]? = nil
                var matchedEnd: Int? = nil
                if j < count {
                    let first = base[j]
                    if first == 35 { // '#'
                        j += 1
                        if j < count && (base[j] == 120 || base[j] == 88) { // 'x' or 'X'
                            j += 1
                            let hexStart = j
                            var cp: UInt32 = 0
                            var overflow = false
                            while j < count {
                                let b = base[j]
                                let digit: UInt32
                                if b >= 48 && b <= 57 { digit = UInt32(b - 48) }
                                else if b >= 65 && b <= 70 { digit = UInt32(b - 55) }
                                else if b >= 97 && b <= 102 { digit = UInt32(b - 87) }
                                else { break }
                                if cp > 0x10ffff { overflow = true } else { cp = (cp << 4) | digit }
                                j += 1
                            }
                            if j > hexStart && j < count && base[j] == 59 { // ';'
                                matchedEnd = j + 1
                                if !overflow && cp <= 0x10ffff {
                                    if cp == 0 || (0xd800...0xdfff).contains(cp) || (cp < 32 && cp != 9 && cp != 10 && cp != 13) {
                                        decoded = []
                                    } else if let scalar = UnicodeScalar(cp) {
                                        decoded = Array(scalar.utf8)
                                    }
                                }
                            }
                        } else {
                            let decStart = j
                            var cp: UInt32 = 0
                            var overflow = false
                            while j < count {
                                let b = base[j]
                                guard b >= 48 && b <= 57 else { break }
                                if cp > 0x10ffff { overflow = true } else { cp = cp * 10 + UInt32(b - 48) }
                                j += 1
                            }
                            if j > decStart && j < count && base[j] == 59 { // ';'
                                matchedEnd = j + 1
                                if !overflow && cp <= 0x10ffff {
                                    if cp == 0 || (0xd800...0xdfff).contains(cp) || (cp < 32 && cp != 9 && cp != 10 && cp != 13) {
                                        decoded = []
                                    } else if let scalar = UnicodeScalar(cp) {
                                        decoded = Array(scalar.utf8)
                                    }
                                }
                            }
                        }
                    } else if (first >= 65 && first <= 90) || (first >= 97 && first <= 122) {
                        let nameStart = j
                        j += 1
                        while j < count {
                            let b = base[j]
                            if (b >= 65 && b <= 90) || (b >= 97 && b <= 122) || (b >= 48 && b <= 57) {
                                j += 1
                            } else { break }
                        }
                        if j < count && base[j] == 59 { // ';'
                            matchedEnd = j + 1
                            let name = String(decoding: UnsafeBufferPointer(start: base.advanced(by: nameStart), count: j - nameStart), as: UTF8.self)
                            if let replacement = entities[name] {
                                decoded = Array(replacement.utf8)
                            }
                        }
                    }
                }
                if let end = matchedEnd {
                    if let decoded {
                        out.append(contentsOf: decoded)
                    } else {
                        out.append(contentsOf: UnsafeBufferPointer(start: base.advanced(by: amp), count: end - amp))
                    }
                    i = end
                } else {
                    out.append(38)
                    i = amp + 1
                }
            }
            return String(decoding: out, as: UTF8.self)
        }
    }
}

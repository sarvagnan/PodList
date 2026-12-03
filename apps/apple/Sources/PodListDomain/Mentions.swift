import Foundation

/// Fixed Unicode 17 folding keeps Mentions independent of the platform's Unicode version.
public enum Mentions {
    private static let mappings: [UInt32: String] = Dictionary(uniqueKeysWithValues: mentionsFoldData.flatMap { $0.split(separator: ";", omittingEmptySubsequences: false) }.map { row in
        let parts = row.split(separator: ":", maxSplits: 1, omittingEmptySubsequences: false)
        let value = String(String.UnicodeScalarView(parts[1].split(separator: ",").map { Unicode.Scalar(UInt32($0, radix: 16)!)! }))
        return (UInt32(parts[0], radix: 16)!, value)
    })
    public static func fold(_ text: String) -> String {
        if text.utf8.allSatisfy({ $0 > 0 && $0 < 128 && !(65...90).contains($0) }) { return text }
        if text.utf8.allSatisfy({ $0 < 128 }) {
            let bytes = text.utf8.compactMap { byte -> UInt8? in
                guard byte != 0 else { return nil }
                return (65...90).contains(byte) ? byte + 32 : byte
            }
            return String(decoding: bytes, as: UTF8.self)
        }
        var result = ""
        result.reserveCapacity(text.utf8.count)
        for scalar in text.unicodeScalars {
            let cp = scalar.value
            // SQLite LIKE terminates at NUL. Drop it consistently from both operands.
            if cp == 0 { continue }
            if (0xac00...0xd7a3).contains(cp) {
                let syllable = cp - 0xac00
                result.unicodeScalars.append(Unicode.Scalar(0x1100 + syllable / 588)!)
                result.unicodeScalars.append(Unicode.Scalar(0x1161 + (syllable % 588) / 28)!)
                if syllable % 28 != 0 { result.unicodeScalars.append(Unicode.Scalar(0x11a7 + syllable % 28)!) }
            } else if cp < 128 {
                result.unicodeScalars.append((65...90).contains(cp) ? Unicode.Scalar(cp + 32)! : scalar)
            } else if let replacement = mappings[cp] {
                result += replacement
            } else {
                result.unicodeScalars.append(scalar)
            }
        }
        return result
    }

    /// ECMAScript whitespace (including BOM), as defined by the shared View contract.
    public static func words(_ text: String) -> [String] {
        let whitespace = CharacterSet(charactersIn: "\u{0009}\u{000a}\u{000b}\u{000c}\u{000d}\u{0020}\u{00a0}\u{1680}\u{2000}\u{2001}\u{2002}\u{2003}\u{2004}\u{2005}\u{2006}\u{2007}\u{2008}\u{2009}\u{200a}\u{2028}\u{2029}\u{202f}\u{205f}\u{3000}\u{feff}")
        return text.components(separatedBy: whitespace).filter { !$0.isEmpty }.map(fold).filter { !$0.isEmpty }
    }
}

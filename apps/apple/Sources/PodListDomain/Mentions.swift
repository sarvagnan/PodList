import Foundation

/// Fixed Unicode 17 folding keeps Mentions independent of the platform's Unicode version.
public enum Mentions {
    private static let mappings: [UInt32: [UInt8]] = Dictionary(uniqueKeysWithValues: mentionsFoldData.flatMap { $0.split(separator: ";", omittingEmptySubsequences: false) }.map { row in
        let parts = row.split(separator: ":", maxSplits: 1, omittingEmptySubsequences: false)
        let value = parts[1].split(separator: ",").flatMap { Unicode.Scalar(UInt32($0, radix: 16)!)!.utf8 }
        return (UInt32(parts[0], radix: 16)!, value)
    })

    public static func fold(_ text: String) -> String {
        if text.utf8.allSatisfy({ $0 > 0 && $0 < 128 && !(65...90).contains($0) }) { return text }

        // Write UTF-8 directly. Typical show notes have long ASCII stretches
        // around a few Unicode scalars, even when the whole string is not ASCII.
        var result: [UInt8] = []
        result.reserveCapacity(text.utf8.count)
        for scalar in text.unicodeScalars {
            let cp = scalar.value
            if cp == 0 { continue } // SQLite LIKE stops at an embedded NUL.
            if cp < 128 {
                result.append(UInt8((65...90).contains(cp) ? cp + 32 : cp))
            } else if (0xac00...0xd7a3).contains(cp) {
                let syllable = cp - 0xac00
                result.append(contentsOf: Unicode.Scalar(0x1100 + syllable / 588)!.utf8)
                result.append(contentsOf: Unicode.Scalar(0x1161 + (syllable % 588) / 28)!.utf8)
                if syllable % 28 != 0 { result.append(contentsOf: Unicode.Scalar(0x11a7 + syllable % 28)!.utf8) }
            } else if let replacement = mappings[cp] {
                result.append(contentsOf: replacement)
            } else {
                result.append(contentsOf: scalar.utf8)
            }
        }
        return String(decoding: result, as: UTF8.self)
    }

    /// ECMAScript whitespace (including BOM), as defined by the shared View contract.
    public static func words(_ text: String) -> [String] {
        let whitespace = CharacterSet(charactersIn: "\u{0009}\u{000a}\u{000b}\u{000c}\u{000d}\u{0020}\u{00a0}\u{1680}\u{2000}\u{2001}\u{2002}\u{2003}\u{2004}\u{2005}\u{2006}\u{2007}\u{2008}\u{2009}\u{200a}\u{2028}\u{2029}\u{202f}\u{205f}\u{3000}\u{feff}")
        return text.components(separatedBy: whitespace).filter { !$0.isEmpty }.map(fold).filter { !$0.isEmpty }
    }
}

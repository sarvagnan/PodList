import Foundation
import PodListCore

/// Fixed Unicode 17 folding backed by the shared portable Rust core (`podlist-core`).
public enum Mentions {
    public static func fold(_ text: String) -> String {
        if text.utf8.allSatisfy({ $0 > 0 && $0 < 128 && !(65...90).contains($0) }) { return text }
        return coreFoldMentions(text: text)
    }

    /// ECMAScript whitespace (including BOM), as defined by the shared View contract.
    public static func words(_ text: String) -> [String] {
        let whitespace = CharacterSet(charactersIn: "\u{0009}\u{000a}\u{000b}\u{000c}\u{000d}\u{0020}\u{00a0}\u{1680}\u{2000}\u{2001}\u{2002}\u{2003}\u{2004}\u{2005}\u{2006}\u{2007}\u{2008}\u{2009}\u{200a}\u{2028}\u{2029}\u{202f}\u{205f}\u{3000}\u{feff}")
        return text.components(separatedBy: whitespace).filter { !$0.isEmpty }.map(fold).filter { !$0.isEmpty }
    }
}

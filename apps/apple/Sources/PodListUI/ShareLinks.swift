import Foundation
import PodListDomain
#if os(macOS)
import AppKit
#endif

public enum ShareLinks {
    public static func web(_ value: String?) -> URL? { WebLinks.url(value) }
    public static func episode(page: String?, enclosure: String?) -> URL? { WebLinks.episode(page: page, enclosure: enclosure) }
    public static func podcast(page: String?, feed: String) -> URL? { web(page) ?? web(feed) }
    #if os(macOS)
    @MainActor public static func copy(_ url: URL) {
        let item = NSPasteboardItem()
        item.setString(url.absoluteString, forType: .string)
        item.setString(url.absoluteString, forType: .URL)
        let pasteboard = NSPasteboard.general
        pasteboard.clearContents()
        pasteboard.writeObjects([item])
    }
    #endif
}

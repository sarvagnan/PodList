import Foundation

package enum WebLinks {
    package static func url(_ value: String?) -> URL? {
        guard let text = value?.trimmingCharacters(in: .whitespacesAndNewlines), let url = URL(string: text),
              let scheme = url.scheme?.lowercased(), scheme == "http" || scheme == "https",
              url.host?.isEmpty == false else { return nil }
        return url
    }

    package static func episode(page: String?, enclosure: String?) -> URL? { url(page) ?? url(enclosure) }
}

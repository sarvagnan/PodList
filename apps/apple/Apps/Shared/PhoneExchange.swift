import Foundation

/// Neither extension opens a Library database or reads server credentials.
enum PhoneExchange {
    static var directory: URL? {
        guard var id = Bundle.main.bundleIdentifier else { return nil }
        if Bundle.main.bundleURL.pathExtension == "appex" {
            guard let separator = id.lastIndex(of: ".") else { return nil }
            id = String(id[..<separator])
        }
        return FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: "group." + id)
    }

    static func accepts(_ url: URL) -> Bool {
        guard let scheme = url.scheme?.lowercased(), ["https", "http"].contains(scheme),
              url.host?.isEmpty == false, url.user == nil, url.password == nil,
              url.absoluteString.utf8.count <= 8192 else { return false }
        return true
    }

    struct Link: Codable, Identifiable, Sendable {
        let id: UUID
        let url: URL
        let date: Date
        var name: String { "incoming-" + id.uuidString + ".json" }
    }

    static func stage(_ url: URL) throws {
        guard accepts(url), let directory else { throw CocoaError(.fileWriteNoPermission) }
        let link = Link(id: UUID(), url: url, date: .now)
        try JSONEncoder().encode(link).write(to: directory.appendingPathComponent(link.name),
                                             options: [.atomic, .completeFileProtection])
    }

    @concurrent static func links() async -> [Link] {
        guard let directory, let files = try? FileManager.default.contentsOfDirectory(
            at: directory, includingPropertiesForKeys: nil) else { return [] }
        return files.compactMap { file -> Link? in
            guard file.lastPathComponent.hasPrefix("incoming-"), file.pathExtension == "json",
                  let data = try? Data(contentsOf: file),
                  let link = try? JSONDecoder().decode(Link.self, from: data),
                  file.lastPathComponent == link.name, accepts(link.url) else { return nil }
            return link
        }.sorted { $0.date < $1.date }
    }

    static func remove(_ link: Link) throws {
        guard let directory else { throw CocoaError(.fileWriteNoPermission) }
        try FileManager.default.removeItem(at: directory.appendingPathComponent(link.name))
    }
}

#if os(macOS)
import SwiftUI

struct NowPlayingDetails: SwiftUI.View {
    private struct Input: Equatable {
        let episodeID: String?
        let library: LibraryProjectionIdentity
    }

    private struct Details: Sendable {
        let id: String
        let title: String
        let subtitle: String
        let notes: AttributedString
    }

    let controller: PlaybackController
    let library: LibraryModel
    let app: ApplicationModel
    let playlistPresentation: PlaylistPresentation
    @State private var details: Details?

    var body: some SwiftUI.View {
        let input = Input(episodeID: controller.displayedEpisodeID, library: library.snapshotIdentity)
        ScrollView {
            if let details, details.id == input.episodeID {
                VStack(alignment: .leading, spacing: 12) {
                    Text(details.title).macContentFont(.title3.weight(.semibold))
                        .accessibilityIdentifier("nowPlaying.episodeTitle")
                    Text(details.subtitle).macContentFont(.subheadline).foregroundStyle(MacReadableSecondaryStyle())
                    NowPlayingDetailActions(episodeID: details.id, controller: controller, presentation: playlistPresentation,
                                            canAdd: app.editing?.busy == false)
                    Divider()
                    Text("Show Notes").macContentFont(.headline)
                    Text(details.notes).lineSpacing(3).textSelection(.enabled)
                        .environment(\.openURL, OpenURLAction { url in
                            guard url.scheme == PlaybackShowNotes.seekScheme else { return .systemAction }
                            guard controller.displayedEpisodeID == details.id, let seconds = Double(url.lastPathComponent) else {
                                return .discarded
                            }
                            controller.seek(seconds)
                            return .handled
                        })
                }
                .frame(maxWidth: .infinity, alignment: .leading).padding(.bottom, 16)
            } else {
                ProgressView("Loading Details…").frame(maxWidth: .infinity)
            }
        }
        .accessibilityIdentifier("nowPlaying.details")
        .task(id: input) {
            guard let id = input.episodeID else { details = nil; return }
            let next = await Self.prepare(id, library: library)
            if !Task.isCancelled { details = next }
        }
        .task(id: input.episodeID) {
            if let id = input.episodeID { await app.resolveEpisodeDetails(id) }
        }
    }

    @concurrent private static func prepare(_ id: String, library: LibraryModel) async -> Details {
        let row = library.row(id)
        let subtitle = if row.episode != nil {
            "\(row.podcast) · \(row.publishedDate.formatted(date: .abbreviated, time: .omitted)) · \(row.durationText)"
        } else {
            row.podcast
        }
        let base = library.episodeShareURL(id)
        let notes = PlaybackShowNotes.prepare(row.episode?.description ?? "", duration: row.episode?.duration, base: base)
        return Details(id: id, title: row.title, subtitle: subtitle, notes: notes)
    }
}

private struct NowPlayingDetailActions: SwiftUI.View {
    let episodeID: String
    let controller: PlaybackController
    let presentation: PlaylistPresentation
    let canAdd: Bool
    @Environment(\.libraryEditOrigin) private var origin

    var body: some SwiftUI.View {
        HStack {
            Button(controller.wantsPlayback ? "Pause" : "Play", systemImage: controller.wantsPlayback ? "pause.fill" : "play.fill") {
                controller.toggle()
            }
            Button("Add to a Playlist", systemImage: "text.line.last.and.arrowtriangle.forward") {
                presentation.present(.add([episodeID], false), from: origin)
            }.disabled(!canAdd)
        }
    }
}

/// Preserve publisher link text without importing HTML or loading its resources.
enum PlaybackShowNotes {
    static let seekScheme = "podlist-seek"

    static func prepare(_ description: String, duration: Double?, base: URL? = nil) -> AttributedString {
        let source = description.replacingOccurrences(of: "(?is)<(script|style)[^>]*>.*?</\\1\\s*>", with: "", options: .regularExpression)
            .trimmingCharacters(in: .whitespacesAndNewlines)
        let anchor = try! NSRegularExpression(pattern: #"(?is)<a\b[^>]*?\s+href\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))[^>]*>(.*?)</a\s*>"#)
        let links = try! NSDataDetector(types: NSTextCheckingResult.CheckingType.link.rawValue)
        let times = try! NSRegularExpression(pattern: #"(?<![\w:])(?:(\d{1,3}):)?(\d{1,3}):([0-5]\d)(?![\w:])"#)
        var result = AttributedString()
        var start = source.startIndex
        for match in anchor.matches(in: source, range: NSRange(source.startIndex..., in: source)) {
            guard let whole = Range(match.range, in: source), let label = Range(match.range(at: 4), in: source) else { continue }
            appendText(source[start..<whole.lowerBound])
            let text = Presentation.stripShowNotesMarkup(String(source[label]))
            let href = (1...3).compactMap { Range(match.range(at: $0), in: source) }.first
            if let href,
               let absolute = URL(string: Presentation.stripShowNotesMarkup(String(source[href])), relativeTo: base)?.absoluteURL,
               let url = ShareLinks.web(absolute.absoluteString) {
                var link = AttributedString(text.isEmpty ? url.absoluteString : text)
                link.link = url
                result += link
            } else {
                appendText(source[label])
            }
            start = whole.upperBound
        }
        appendText(source[start...])
        return String(result.characters).trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
            ? AttributedString("No show notes") : result

        func appendText(_ raw: Substring) {
            let text = Presentation.stripShowNotesMarkup(String(raw), trimming: false)
            let whole = NSRange(text.startIndex..., in: text)
            let webLinks: [(NSRange, URL)] = links.matches(in: text, range: whole).compactMap { match in
                guard let url = ShareLinks.web(match.url?.absoluteString) else { return nil }
                return (match.range, url)
            }
            let timestamps: [(NSRange, URL)] = times.matches(in: text, range: whole).compactMap { match in
                let parts = (1...3).map { Range(match.range(at: $0), in: text).flatMap { Int(text[$0]) } ?? 0 }
                let seconds = parts[0] * 3600 + parts[1] * 60 + parts[2]
                guard duration.map({ Double(seconds) <= $0 }) ?? true else { return nil }
                return (match.range, URL(string: "\(seekScheme)://position/\(seconds)")!)
            }
            var cursor = text.startIndex
            let matches = (webLinks + timestamps).sorted { $0.0.location < $1.0.location }
            for (range, url) in matches {
                guard let match = Range(range, in: text), match.lowerBound >= cursor else { continue }
                result += AttributedString(text[cursor..<match.lowerBound])
                var link = AttributedString(text[match])
                link.link = url
                result += link
                cursor = match.upperBound
            }
            result += AttributedString(text[cursor...])
        }
    }
}
#endif

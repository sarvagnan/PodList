#if os(macOS)
import SwiftUI
import WebKit

struct NowPlayingDetails: SwiftUI.View {
    private struct Input: Equatable {
        let episodeID: String?
        let library: LibraryProjectionIdentity
    }

    private struct Details: Sendable {
        let id: String
        let title: String
        let subtitle: String
        let notes: PlaybackShowNotes.Document
    }

    let controller: PlaybackController
    let library: LibraryModel
    let app: ApplicationModel
    let playlistPresentation: PlaylistPresentation
    @State private var details: Details?
    @State private var resource: URL?

    var body: some SwiftUI.View {
        let input = Input(episodeID: controller.displayedEpisodeID, library: library.snapshotIdentity)
        ZStack {
            showNotes(input)
                .opacity(resource == nil ? 1 : 0)
                .accessibilityHidden(resource != nil)
                .allowsHitTesting(resource == nil)
            if let resource {
                VStack(alignment: .leading, spacing: 8) {
                    Button("Back to Show Notes", systemImage: "chevron.left") { self.resource = nil }
                    ShowNotesResource(url: resource).id(resource)
                }
            }
        }
        .frame(minWidth: 0, maxWidth: .infinity, minHeight: 0, maxHeight: .infinity)
        .clipped()
        .accessibilityIdentifier("nowPlaying.details")
        .task(id: input) {
            guard let id = input.episodeID else { details = nil; return }
            let next = await Self.prepare(id, library: library)
            if !Task.isCancelled { details = next }
        }
        .task(id: input.episodeID) {
            resource = nil
            if let id = input.episodeID { await app.resolveEpisodeDetails(id) }
        }
    }

    private func showNotes(_ input: Input) -> some SwiftUI.View {
        ScrollViewReader { scroll in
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
                        VStack(alignment: .leading, spacing: 0) {
                            ForEach(details.notes.sections) { section in
                                Text(section.text).lineSpacing(3).textSelection(.enabled)
                                    .modifier(NowPlayingLayoutBounds(region: section.id == details.notes.sections.last?.id ? .lastNote : nil))
                                    .id(section.id)
                            }
                        }
                        .environment(\.openURL, OpenURLAction { url in
                            guard controller.displayedEpisodeID == details.id else { return .discarded }
                            let handled = details.notes.activate(url, seek: controller.seek, scroll: {
                                scroll.scrollTo($0, anchor: .top)
                            }, resource: { resource = $0 })
                            return handled ? .handled : .discarded
                        })
                    }
                    .frame(maxWidth: .infinity, alignment: .leading).padding(.bottom, 16)
                } else {
                    ProgressView("Loading Details…").frame(maxWidth: .infinity)
                }
            }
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
        let notes = PlaybackShowNotes.document(row.episode?.description ?? "", duration: row.episode?.duration, base: base)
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
            NowPlayingAddToPlaylistButton(episodeID: episodeID, presentation: presentation, origin: origin, enabled: canAdd)
        }
    }
}

/// The native scroll container can resolve a window-level AX hit without reaching
/// a SwiftUI button inside it. An AppKit button supplies its own hit target.
private struct NowPlayingAddToPlaylistButton: NSViewRepresentable {
    private static let title = "Add to a Playlist"
    let episodeID: String
    let presentation: PlaylistPresentation
    let origin: EditOrigin?
    let enabled: Bool

    func makeCoordinator() -> Coordinator { Coordinator() }

    func makeNSView(context: Context) -> NSButton {
        let button = NSButton(title: Self.title, target: context.coordinator, action: #selector(Coordinator.add))
        button.bezelStyle = .rounded
        button.image = NSImage(systemSymbolName: "text.line.last.and.arrowtriangle.forward", accessibilityDescription: Self.title)
        button.imagePosition = .imageLeading
        button.setAccessibilityLabel(Self.title)
        return button
    }

    func updateNSView(_ button: NSButton, context: Context) {
        button.isEnabled = enabled
        let size = NSFont.systemFontSize * context.environment.macTextScale
        if button.font?.pointSize != size { button.font = .systemFont(ofSize: size) }
        context.coordinator.selection = (episodeID, presentation, origin)
    }

    func sizeThatFits(_ proposal: ProposedViewSize, nsView: NSButton, context: Context) -> CGSize? {
        let size = nsView.intrinsicContentSize
        return CGSize(width: min(proposal.width ?? size.width, size.width), height: size.height)
    }

    @MainActor final class Coordinator: NSObject {
        var selection: (episodeID: String, presentation: PlaylistPresentation, origin: EditOrigin?)?

        @objc func add() {
            guard let selection else { return }
            selection.presentation.present(.add([selection.episodeID], false), from: selection.origin)
        }
    }
}

/// Publisher pages stay in the Details column and use a nonpersistent web session.
private struct ShowNotesResource: NSViewRepresentable {
    let url: URL

    func makeCoordinator() -> Coordinator { Coordinator() }

    func makeNSView(context: Context) -> WKWebView {
        let configuration = WKWebViewConfiguration()
        configuration.websiteDataStore = .nonPersistent()
        let view = WKWebView(frame: .zero, configuration: configuration)
        view.navigationDelegate = context.coordinator
        view.load(URLRequest(url: url))
        return view
    }

    func updateNSView(_ view: WKWebView, context: Context) {}

    final class Coordinator: NSObject, WKNavigationDelegate {
        func webView(_ webView: WKWebView, decidePolicyFor action: WKNavigationAction) async -> WKNavigationActionPolicy {
            guard ShareLinks.web(action.request.url?.absoluteString) != nil else { return .cancel }
            if action.targetFrame == nil {
                webView.load(action.request)
                return .cancel
            }
            return .allow
        }
    }
}

/// Preserve publisher link text without importing HTML or loading its resources.
enum PlaybackShowNotes {
    static let seekScheme = "podlist-seek"
    private static let fragmentScheme = "podlist-note"

    struct Section: Identifiable, Sendable {
        let id: String
        let text: AttributedString
    }

    struct Document: Sendable {
        let sections: [Section]
        let anchors: Set<String>

        @discardableResult
        func activate(_ url: URL, seek: (Double) -> Void, scroll: (String) -> Void, resource: (URL) -> Void) -> Bool {
            if url.scheme == seekScheme, let seconds = Double(url.lastPathComponent), seconds.isFinite {
                seek(seconds)
            } else if url.scheme == fragmentScheme, let id = url.fragment(percentEncoded: false), anchors.contains(id) {
                scroll(id)
            } else if let web = ShareLinks.web(url.absoluteString) {
                resource(web)
            } else {
                return false
            }
            return true
        }
    }

    static func prepare(_ description: String, duration: Double?, base: URL? = nil) -> AttributedString {
        document(description, duration: duration, base: base).sections.reduce(into: AttributedString()) { $0 += $1.text }
    }

    static func document(_ description: String, duration: Double?, base: URL? = nil) -> Document {
        let source = description.replacingOccurrences(of: "(?is)<(script|style)[^>]*>.*?</\\1\\s*>", with: "", options: .regularExpression)
            .trimmingCharacters(in: .whitespacesAndNewlines)
        let markers = try! NSRegularExpression(pattern: #"(?is)<(?:[a-z][\w:-]*)\b[^>]*?\s+(?:id|name)\s*=\s*(?:"([^"]+)"|'([^']+)'|([^\s>]+))[^>]*>"#)
        var sections: [Section] = []
        var anchors = Set<String>()
        var id = ""
        var start = source.startIndex
        for marker in markers.matches(in: source, range: NSRange(source.startIndex..., in: source)) {
            guard let tag = Range(marker.range, in: source),
                  let value = (1...3).lazy.compactMap({ Range(marker.range(at: $0), in: source) }).first else { continue }
            let nextID = Presentation.stripShowNotesMarkup(String(source[value]))
            guard !nextID.isEmpty, anchors.insert(nextID).inserted else { continue }
            sections.append(Section(id: id, text: prepareText(String(source[start..<tag.lowerBound]), duration: duration, base: base)))
            id = nextID
            start = tag.lowerBound
        }
        sections.append(Section(id: id, text: prepareText(String(source[start...]), duration: duration, base: base)))
        if sections.allSatisfy({ String($0.text.characters).trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }) {
            sections = [Section(id: "", text: AttributedString("No show notes"))]
        }
        return Document(sections: sections, anchors: anchors)
    }

    private static func link(_ href: String, base: URL?) -> URL? {
        let absolute = URL(string: href, relativeTo: base)?.absoluteURL
        if let absolute, let fragment = absolute.fragment(percentEncoded: false) {
            var page = URLComponents(url: absolute, resolvingAgainstBaseURL: true)
            var basePage = base.flatMap { URLComponents(url: $0, resolvingAgainstBaseURL: true) }
            page?.fragment = nil
            basePage?.fragment = nil
            if href.hasPrefix("#") || (basePage != nil && page == basePage) {
                var fragmentURL = URLComponents()
                fragmentURL.scheme = fragmentScheme
                fragmentURL.host = "anchor"
                fragmentURL.fragment = fragment
                return fragmentURL.url
            }
        }
        return ShareLinks.web(absolute?.absoluteString)
    }

    private static func prepareText(_ source: String, duration: Double?, base: URL?) -> AttributedString {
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
            if let href, let url = link(Presentation.stripShowNotesMarkup(String(source[href])), base: base) {
                var link = AttributedString(text.isEmpty ? url.absoluteString : text)
                link.link = url
                result += link
            } else {
                appendText(source[label])
            }
            start = whole.upperBound
        }
        appendText(source[start...])
        return result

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

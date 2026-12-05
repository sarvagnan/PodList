#if os(macOS)
import AppKit
import SwiftUI
import PodListData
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
    @State private var anchors = ShowNotesAnchors()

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
        .task(id: input) {
            guard let id = input.episodeID, let database = app.database else { details = nil; return }
            let store = database.episodeStore
            let feed = await database.subscribeToLibraryChanges()
            var revision = feed.revision
            var previous = try? await store.detail(id).value
            await show(id, detail: previous)
            for await _ in feed.updates {
                guard !Task.isCancelled else { return }
                switch await database.libraryChanges(since: revision, publishedOnly: true) {
                case let .changes(through, changes):
                    revision = through
                    guard changes.contains(where: \.affectsEpisodeMetadata) else { continue }
                case let .reset(to):
                    revision = to
                }
                guard let read = try? await store.detail(id) else { continue }
                let detail = read.value
                guard previous?.episode != detail?.episode || previous?.websiteURL != detail?.websiteURL else { continue }
                previous = detail
                await show(id, detail: detail)
            }
        }
        .task(id: input.episodeID) {
            resource = nil
            if let id = input.episodeID { await app.resolveEpisodeDetails(id) }
        }
    }

    private func show(_ id: String, detail: EpisodeDetail?) async {
        let prepared = await Self.prepare(id, detail: detail, library: library)
        if !Task.isCancelled { details = prepared }
    }

    private func showNotes(_ input: Input) -> some SwiftUI.View {
        ShowNotesScroll {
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
                                .background(alignment: .topLeading) {
                                    if !section.id.isEmpty {
                                        ShowNotesAnchor(id: section.id, anchors: anchors)
                                            .frame(width: 0, height: 0)
                                    }
                                }
                        }
                    }
                    .environment(\.openURL, OpenURLAction { url in
                        guard controller.displayedEpisodeID == details.id else { return .discarded }
                        let handled = details.notes.activate(url, seek: controller.seek, scroll: anchors.scroll) { resource = $0 }
                        return handled ? .handled : .discarded
                    })
                }
                .frame(maxWidth: .infinity, alignment: .leading).padding(.bottom, 16)
            } else {
                ProgressView("Loading Details…").frame(maxWidth: .infinity)
            }
        }
    }

    @concurrent private static func prepare(_ id: String, detail: EpisodeDetail?, library: LibraryModel) async -> Details {
        let row = library.row(id, detail: detail)
        let subtitle = if row.episode != nil {
            "\(row.podcast) · \(row.publishedDate.formatted(date: .abbreviated, time: .omitted)) · \(row.durationText)"
        } else {
            row.podcast
        }
        let base = row.shareURL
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
            Button("Add to a Playlist", systemImage: "text.line.last.and.arrowtriangle.forward") {
                presentation.present(.add([episodeID], false), from: origin)
            }.disabled(!canAdd)
        }
    }
}

/// Own the scroll view's point queries so AppKit can reach the virtual SwiftUI
/// controls and text inside the document.
private struct ShowNotesScroll<Content: SwiftUI.View>: NSViewRepresentable {
    @ViewBuilder let content: Content

    struct Document: SwiftUI.View {
        let content: Content
        let environment: EnvironmentValues

        var body: some SwiftUI.View { content.environment(\.self, environment) }
    }

    func makeNSView(context: Context) -> ScrollView {
        let scroll = ScrollView()
        scroll.drawsBackground = false
        scroll.hasVerticalScroller = true
        scroll.autohidesScrollers = true
        scroll.automaticallyAdjustsContentInsets = false
        scroll.setAccessibilityIdentifier("nowPlaying.details")
        let document = NSHostingView(rootView: Document(content: content, environment: context.environment))
        document.sizingOptions = [.intrinsicContentSize]
        document.translatesAutoresizingMaskIntoConstraints = false
        scroll.documentView = document
        NSLayoutConstraint.activate([
            document.leadingAnchor.constraint(equalTo: scroll.contentView.leadingAnchor),
            document.topAnchor.constraint(equalTo: scroll.contentView.topAnchor),
            document.widthAnchor.constraint(equalTo: scroll.contentView.widthAnchor)
        ])
        return scroll
    }

    func updateNSView(_ scroll: ScrollView, context: Context) {
        let document = scroll.documentView as? NSHostingView<Document>
        document?.rootView = Document(content: content, environment: context.environment)
    }

    final class ScrollView: NSScrollView {
        override func accessibilityHitTest(_ point: NSPoint) -> Any? {
            if let documentView,
               let window, window.convertToScreen(contentView.convert(contentView.bounds, to: nil)).contains(point),
               let child = accessibleChild(in: documentView, at: point) {
                return child
            }
            return super.accessibilityHitTest(point)
        }

        private nonisolated func accessibleChild(in parent: AnyObject, at point: NSPoint) -> AnyObject? {
            for child in (parent.accessibilityChildren?() ?? []).reversed() {
                let element = child as AnyObject
                // SwiftUI publishes inline links as rotor destinations under the text.
                guard element.accessibilityFrame?().contains(point) == true,
                      element.accessibilityRole?() != .link else { continue }
                return accessibleChild(in: element, at: point) ?? element
            }
            return nil
        }
    }
}

@MainActor private final class ShowNotesAnchors {
    let views = NSMapTable<NSString, NSView>.strongToWeakObjects()

    func scroll(_ id: String) {
        guard let view = views.object(forKey: id as NSString), let scroll = view.enclosingScrollView,
              let document = scroll.documentView else { return }
        let clip = scroll.contentView
        var bounds = clip.bounds
        bounds.origin.y = document.convert(view.bounds, from: view).minY
        clip.scroll(to: clip.constrainBoundsRect(bounds).origin)
        scroll.reflectScrolledClipView(clip)
    }
}

private struct ShowNotesAnchor: NSViewRepresentable {
    let id: String
    let anchors: ShowNotesAnchors

    func makeNSView(context: Context) -> Anchor { Anchor() }

    func updateNSView(_ view: Anchor, context: Context) {
        anchors.views.setObject(view, forKey: id as NSString)
    }

    final class Anchor: NSView {
        override func hitTest(_ point: NSPoint) -> NSView? { nil }
        override func accessibilityHitTest(_ point: NSPoint) -> Any? { nil }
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

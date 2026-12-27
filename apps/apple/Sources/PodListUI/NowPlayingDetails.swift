#if os(macOS)
import AppKit
import SwiftUI
import PodListData
import WebKit

struct EpisodeMetadataRequest: Equatable {
    let id: String?
    let database: ObjectIdentifier?

    init(_ id: String?, in database: LocalDatabase?) {
        self.id = id
        self.database = database.map(ObjectIdentifier.init)
    }
}

struct NowPlayingEpisodeMetadata: Equatable, Sendable {
    let id: String
    let detail: EpisodeDetail?
    let shareURL: URL?
}

@MainActor
func observeNowPlayingEpisode(_ id: String, in database: LocalDatabase,
                              publish: @MainActor (NowPlayingEpisodeMetadata) -> Void) async {
    await observeLibraryResults(in: database, affects: { $0.affectsEpisodeMetadata }) { minimum, _ in
        guard let result = try? await database.episodeStore.detail(id), result.revision >= minimum, !Task.isCancelled else { return nil }
        let detail = result.value
        publish(.init(id: id, detail: detail, shareURL: ShareLinks.episode(page: detail?.websiteURL, enclosure: detail?.episode.audioUrl)))
        return (result.revision, nil)
    }
}

struct NowPlayingDetails: SwiftUI.View {
    private struct Input: Equatable {
        let episodeID: String?
        let library: LibraryProjectionIdentity
        let metadata: NowPlayingEpisodeMetadata?
    }

    private struct Details: Sendable {
        let id: String
        let title: String
        let podcast: String
        let subscriptionID: String?
        let metaSuffix: String
        let notes: PlaybackShowNotes.Document
    }

    let controller: PlaybackController
    let library: LibraryModel
    let app: ApplicationModel
    let playlistPresentation: PlaylistPresentation
    let metadata: NowPlayingEpisodeMetadata?
    @Environment(\.episodeNavigationActions) private var episodeNavigationActions
    @State private var details: Details?
    @State private var resource: URL?
    @State private var anchors = ShowNotesAnchors()

    var body: some SwiftUI.View {
        let input = Input(episodeID: controller.displayedEpisodeID, library: library.snapshotIdentity, metadata: metadata)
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
            guard let metadata = input.metadata else { details = nil; return }
            let prepared = await Self.prepare(metadata, library: library)
            if !Task.isCancelled { details = prepared }
        }
        .onChange(of: input.episodeID) { resource = nil }
    }

    private func showNotes(_ input: Input) -> some SwiftUI.View {
        ShowNotesScroll {
            if let details, details.id == input.episodeID {
                VStack(alignment: .leading, spacing: 12) {
                    Text(details.title).macContentFont(.title3.weight(.semibold))
                        .accessibilityIdentifier("nowPlaying.episodeTitle")
                    HStack(spacing: 4) {
                        if let subID = details.subscriptionID, let openPodcast = episodeNavigationActions?.openPodcast,
                           library.activeSubscription(subID) != nil {
                            PodcastNameLinkButton(title: details.podcast, font: .subheadline) {
                                openPodcast(subID)
                            }
                        } else {
                            Text(details.podcast).macContentFont(.subheadline)
                                .foregroundStyle(MacReadableSecondaryStyle())
                        }
                        if !details.metaSuffix.isEmpty {
                            Text(details.metaSuffix).macContentFont(.subheadline)
                                .foregroundStyle(MacReadableSecondaryStyle())
                        }
                    }
                    NowPlayingDetailActions(episodeID: details.id, controller: controller, presentation: playlistPresentation,
                                            canAdd: app.editing?.busy == false)
                    Divider()
                    Text("Show Notes").macContentFont(.headline)
                    VStack(alignment: .leading, spacing: 0) {
                        ForEach(details.notes.sections) { section in
                            Text(section.text).lineSpacing(3).textSelection(.enabled)
                                .fixedSize(horizontal: false, vertical: true)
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

    @concurrent private static func prepare(_ metadata: NowPlayingEpisodeMetadata, library: LibraryModel) async -> Details {
        let row = library.row(metadata.id, detail: metadata.detail)
        let metaSuffix = row.episode != nil
            ? "· \(Presentation.shortDate(row.published)) · \(row.durationText)"
            : ""
        let base = metadata.shareURL
        let notes = PlaybackShowNotes.document(row.episode?.description ?? "", duration: row.episode?.duration, base: base)
        return Details(id: metadata.id, title: row.title, podcast: row.podcast,
                       subscriptionID: row.subscriptionID, metaSuffix: metaSuffix, notes: notes)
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
            Button("Add to a Playlist", systemImage: EpisodeSwipeLabel.add.symbol) {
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
        let host = NSHostingController(rootView: Document(content: content, environment: context.environment))
        host.sizingOptions = []
        scroll.host = host
        let document = host.view
        document.translatesAutoresizingMaskIntoConstraints = false
        scroll.documentView = document
        let height = document.heightAnchor.constraint(equalToConstant: 1)
        scroll.documentHeight = height
        NSLayoutConstraint.activate([
            document.leadingAnchor.constraint(equalTo: scroll.contentView.leadingAnchor),
            document.topAnchor.constraint(equalTo: scroll.contentView.topAnchor),
            document.widthAnchor.constraint(equalTo: scroll.contentView.widthAnchor),
            height
        ])
        return scroll
    }

    func updateNSView(_ scroll: ScrollView, context: Context) {
        scroll.host?.rootView = Document(content: content, environment: context.environment)
        scroll.measuredWidth = nil
        scroll.needsLayout = true
    }

    final class ScrollView: NSScrollView {
        var host: NSHostingController<Document>?
        var documentHeight: NSLayoutConstraint?
        var measuredWidth: CGFloat?

        override func layout() {
            super.layout()
            // Intrinsic size assumes a single unwrapped line. Measure the
            // document at the viewport width so new lines grow the scroll
            // range instead of pushing the title above its top edge.
            let width = contentView.bounds.width
            guard width > 0, width != measuredWidth, let host, let documentHeight else { return }
            measuredWidth = width
            let height = ceil(host.sizeThatFits(in: CGSize(width: width, height: .greatestFiniteMagnitude)).height)
            if height != documentHeight.constant { documentHeight.constant = height }
        }

        private struct HitTestResult: @unchecked Sendable { let value: Any? }

        override func accessibilityHitTest(_ point: NSPoint) -> Any? {
            MainActor.assumeIsolated {
                if let documentView,
                   let window, window.convertToScreen(contentView.convert(contentView.bounds, to: nil)).contains(point),
                   let child = accessibleChild(in: documentView, at: point) {
                    return HitTestResult(value: child)
                }
                return HitTestResult(value: super.accessibilityHitTest(point))
            }.value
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

#endif

#if os(macOS) || os(iOS)
import Foundation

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

    private final class CachedDocument: NSObject {
        let document: Document
        init(_ document: Document) { self.document = document }
    }

    private final class DocumentCache: @unchecked Sendable {
        static let shared = DocumentCache()
        private let cache: NSCache<NSString, CachedDocument> = {
            let cache = NSCache<NSString, CachedDocument>()
            cache.countLimit = 64
            cache.totalCostLimit = 4 * 1024 * 1024
            return cache
        }()

        private static func key(_ description: String, duration: Double?, base: URL?) -> NSString {
            let durationBits = duration.map { String($0.bitPattern) } ?? "nil"
            let baseString = base?.absoluteString ?? ""
            return "\(durationBits)|\(baseString)|\(description)" as NSString
        }

        func get(_ description: String, duration: Double?, base: URL?) -> Document? {
            cache.object(forKey: Self.key(description, duration: duration, base: base))?.document
        }

        func set(_ description: String, duration: Double?, base: URL?, document: Document) {
            let cost = max(256, description.utf8.count * 2)
            cache.setObject(CachedDocument(document), forKey: Self.key(description, duration: duration, base: base), cost: cost)
        }
    }

    private static let markersRegex = try! NSRegularExpression(
        pattern: #"(?is)<(?:[a-z][\w:-]*)\b[^>]*?\s+(?:id|name)\s*=\s*(?:"([^"]+)"|'([^']+)'|([^\s>]+))[^>]*>"#
    )
    private static let anchorRegex = try! NSRegularExpression(
        pattern: #"(?is)<a\b[^>]*?\s+href\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))[^>]*>(.*?)</a\s*>"#
    )

    static func prepare(_ description: String, duration: Double?, base: URL? = nil) -> AttributedString {
        document(description, duration: duration, base: base).sections.reduce(into: AttributedString()) { $0 += $1.text }
    }

    static func document(_ description: String, duration: Double?, base: URL? = nil) -> Document {
        if let cached = DocumentCache.shared.get(description, duration: duration, base: base) {
            return cached
        }
        let source = Presentation.stripScriptAndStyleBlocks(description)
            .trimmingCharacters(in: .whitespacesAndNewlines)
        var sections: [Section] = []
        var anchors = Set<String>()
        if source.utf8.contains(UInt8(ascii: "<")) {
            var id = ""
            var start = source.startIndex
            for marker in markersRegex.matches(in: source, range: NSRange(source.startIndex..., in: source)) {
                guard let tag = Range(marker.range, in: source),
                      let value = (1...3).lazy.compactMap({ Range(marker.range(at: $0), in: source) }).first else { continue }
                let nextID = Presentation.stripShowNotesMarkup(String(source[value]))
                guard !nextID.isEmpty, anchors.insert(nextID).inserted else { continue }
                sections.append(Section(id: id, text: prepareText(String(source[start..<tag.lowerBound]), duration: duration, base: base)))
                id = nextID
                start = tag.lowerBound
            }
            sections.append(Section(id: id, text: prepareText(String(source[start...]), duration: duration, base: base)))
        } else {
            sections.append(Section(id: "", text: prepareText(source, duration: duration, base: base)))
        }
        if sections.allSatisfy({ String($0.text.characters).trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }) {
            sections = [Section(id: "", text: AttributedString("No show notes"))]
        }
        let built = Document(sections: sections, anchors: anchors)
        DocumentCache.shared.set(description, duration: duration, base: base, document: built)
        return built
    }

    private static func link(_ href: String, base: URL?) -> URL? {
        if !href.utf8.contains(UInt8(ascii: "#")) {
            let absolute = URL(string: href, relativeTo: base)?.absoluteURL
            return ShareLinks.web(absolute?.absoluteString)
        }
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

    @inline(__always)
    private static func isWordOrColonASCII(_ b: UInt8) -> Bool {
        (b >= 0x30 && b <= 0x39) || (b >= 0x41 && b <= 0x5A) || (b >= 0x61 && b <= 0x7A) || b == 0x5F || b == 0x3A
    }

    @inline(__always)
    private static func isDigit(_ b: UInt8) -> Bool {
        b >= 0x30 && b <= 0x39
    }

    @inline(__always)
    private static func isASCIIURLTerminator(_ b: UInt8) -> Bool {
        b <= 0x20 || b == 0x3C || b == 0x3E || b == 0x22 || b == 0x27
    }

    /// Decodes a single UTF-8 scalar at `index` in `base[0..<count]`, returning the scalar and its UTF-8 byte length.
    private static func decodeUTF8Scalar(_ base: UnsafePointer<UInt8>, at index: Int, count: Int) -> (scalar: Unicode.Scalar, length: Int)? {
        guard index < count else { return nil }
        let b0 = base[index]
        if b0 < 0x80 {
            return (Unicode.Scalar(b0), 1)
        }
        let len: Int
        var value: UInt32
        if (b0 & 0xE0) == 0xC0 {
            len = 2; value = UInt32(b0 & 0x1F)
        } else if (b0 & 0xF0) == 0xE0 {
            len = 3; value = UInt32(b0 & 0x0F)
        } else if (b0 & 0xF8) == 0xF0 {
            len = 4; value = UInt32(b0 & 0x07)
        } else {
            return nil
        }
        guard index &+ len <= count else { return nil }
        for k in 1..<len {
            let cont = base[index &+ k]
            guard (cont & 0xC0) == 0x80 else { return nil }
            value = (value << 6) | UInt32(cont & 0x3F)
        }
        guard let scalar = Unicode.Scalar(value) else { return nil }
        return (scalar, len)
    }

    private static func isUnicodeWordOrColon(_ scalar: Unicode.Scalar) -> Bool {
        if scalar == "_" || scalar == ":" { return true }
        let p = scalar.properties
        switch p.generalCategory {
        case .decimalNumber, .letterNumber, .otherNumber, .nonspacingMark, .spacingMark, .connectorPunctuation:
            return true
        default:
            return p.isAlphabetic
        }
    }

    private static func isWordOrColonBefore(_ base: UnsafePointer<UInt8>, byteIndex: Int) -> Bool {
        guard byteIndex > 0 else { return false }
        let b = base[byteIndex &- 1]
        if b < 0x80 { return isWordOrColonASCII(b) }
        var start = byteIndex &- 1
        while start > 0 && (base[start] & 0xC0) == 0x80 { start &-= 1 }
        guard let decoded = decodeUTF8Scalar(base, at: start, count: byteIndex) else { return false }
        return isUnicodeWordOrColon(decoded.scalar)
    }

    private static func isWordOrColonAt(_ base: UnsafePointer<UInt8>, byteIndex: Int, count: Int) -> Bool {
        guard byteIndex < count else { return false }
        let b = base[byteIndex]
        if b < 0x80 { return isWordOrColonASCII(b) }
        guard let decoded = decodeUTF8Scalar(base, at: byteIndex, count: count) else { return false }
        return isUnicodeWordOrColon(decoded.scalar)
    }

    private static func isBareWWWBoundaryBefore(_ base: UnsafePointer<UInt8>, byteIndex: Int) -> Bool {
        guard byteIndex > 0 else { return true }
        let b = base[byteIndex &- 1]
        if b < 0x80 {
            if isWordOrColonASCII(b) || b == 0x2E || b == 0x2F || b == 0x40 || b == 0x2D { return false }
            return true
        }
        var start = byteIndex &- 1
        while start > 0 && (base[start] & 0xC0) == 0x80 { start &-= 1 }
        guard let decoded = decodeUTF8Scalar(base, at: start, count: byteIndex) else { return true }
        return !isUnicodeWordOrColon(decoded.scalar)
    }

    /// Scans a URL starting at `urlStart` (content beginning at `scanFrom`) in O(L) time, stopping at
    /// ASCII terminators or Unicode whitespace (including NBSP), and trimming trailing punctuation
    /// and unbalanced closing brackets in a single pass.
    private static func scanURLBounds(_ base: UnsafePointer<UInt8>, count n: Int, urlStart: Int, scanFrom: Int) -> Int {
        var end = scanFrom
        var parensOpen = 0, parensClose = 0
        var bracketsOpen = 0, bracketsClose = 0
        var bracesOpen = 0, bracesClose = 0
        var k = urlStart
        while k < scanFrom {
            switch base[k] {
            case 0x28: parensOpen &+= 1
            case 0x29: parensClose &+= 1
            case 0x5B: bracketsOpen &+= 1
            case 0x5D: bracketsClose &+= 1
            case 0x7B: bracesOpen &+= 1
            case 0x7D: bracesClose &+= 1
            default: break
            }
            k &+= 1
        }
        while end < n {
            let b = base[end]
            if b < 0x80 {
                if isASCIIURLTerminator(b) { break }
                switch b {
                case 0x28: parensOpen &+= 1
                case 0x29: parensClose &+= 1
                case 0x5B: bracketsOpen &+= 1
                case 0x5D: bracketsClose &+= 1
                case 0x7B: bracesOpen &+= 1
                case 0x7D: bracesClose &+= 1
                default: break
                }
                end &+= 1
            } else if let decoded = decodeUTF8Scalar(base, at: end, count: n) {
                if decoded.scalar.properties.isWhitespace || CharacterSet.whitespacesAndNewlines.contains(decoded.scalar) {
                    break
                }
                end &+= decoded.length
            } else {
                end &+= 1
            }
        }
        while end > scanFrom {
            let last = base[end &- 1]
            if last == 0x2E || last == 0x2C || last == 0x3B || last == 0x21 || last == 0x3F || last == 0x3A {
                end &-= 1
                continue
            }
            if last == 0x29 && parensClose > parensOpen {
                parensClose &-= 1
                end &-= 1
                continue
            }
            if last == 0x5D && bracketsClose > bracketsOpen {
                bracketsClose &-= 1
                end &-= 1
                continue
            }
            if last == 0x7D && bracesClose > bracesOpen {
                bracesClose &-= 1
                end &-= 1
                continue
            }
            break
        }
        return end
    }

    private static func mightContainLinkOrTimestamp(_ text: String) -> Bool {
        var copy = text
        return copy.withUTF8 { bytes in
            let n = bytes.count
            guard n >= 4, let base = bytes.baseAddress else { return false }
            var i = 0
            while i < n {
                let b = base[i]
                if b == 0x3A { return true } // ':'
                if (b | 0x20) == 0x77, i &+ 4 < n,
                   (base[i &+ 1] | 0x20) == 0x77,
                   (base[i &+ 2] | 0x20) == 0x77,
                   base[i &+ 3] == 0x2E {
                    return true
                }
                i &+= 1
            }
            return false
        }
    }

    private static func scanLinksAndTimestamps(in text: String, duration: Double?) -> [(startByte: Int, endByte: Int, url: URL)] {
        var copy = text
        return copy.withUTF8 { bytes in
            let n = bytes.count
            guard n >= 4, let base = bytes.baseAddress else { return [] }
            var matches: [(Int, Int, URL)] = []
            var i = 0
            while i < n {
                let b = base[i]
                // Check for bare www. URLs (e.g. www.example.org/notes)
                if (b | 0x20) == 0x77, i &+ 4 < n,
                   (base[i &+ 1] | 0x20) == 0x77,
                   (base[i &+ 2] | 0x20) == 0x77,
                   base[i &+ 3] == 0x2E,
                   matches.last.map({ $0.1 <= i }) ?? true,
                   isBareWWWBoundaryBefore(base, byteIndex: i) {
                    let end = scanURLBounds(base, count: n, urlStart: i, scanFrom: i &+ 4)
                    if end > i &+ 4 {
                        let candidate = String(decoding: UnsafeBufferPointer(start: base.advanced(by: i), count: end &- i), as: UTF8.self)
                        if let url = ShareLinks.web("https://" + candidate) {
                            matches.append((i, end, url))
                            i = end
                            continue
                        }
                    }
                }
                if b != 0x3A { // ':'
                    i &+= 1
                    continue
                }
                // Check for http:// or https://
                if i &+ 2 < n && base[i &+ 1] == 0x2F && base[i &+ 2] == 0x2F {
                    var urlStart = -1
                    if i >= 5
                        && (base[i &- 5] | 0x20) == 0x68
                        && (base[i &- 4] | 0x20) == 0x74
                        && (base[i &- 3] | 0x20) == 0x74
                        && (base[i &- 2] | 0x20) == 0x70
                        && (base[i &- 1] | 0x20) == 0x73 {
                        urlStart = i &- 5
                    } else if i >= 4
                        && (base[i &- 4] | 0x20) == 0x68
                        && (base[i &- 3] | 0x20) == 0x74
                        && (base[i &- 2] | 0x20) == 0x74
                        && (base[i &- 1] | 0x20) == 0x70 {
                        urlStart = i &- 4
                    }
                    if urlStart >= 0, matches.last.map({ $0.1 <= urlStart }) ?? true {
                        let end = scanURLBounds(base, count: n, urlStart: urlStart, scanFrom: i &+ 3)
                        if end > i &+ 3 {
                            let candidate = String(decoding: UnsafeBufferPointer(start: base.advanced(by: urlStart), count: end &- urlStart), as: UTF8.self)
                            if let url = ShareLinks.web(candidate) {
                                matches.append((urlStart, end, url))
                                i = end
                                continue
                            }
                        }
                    }
                }
                // Check for timestamp: (?<![\w:])(?:(\d{1,3}):)?(\d{1,3}):([0-5]\d)(?![\w:]) with Unicode word boundaries.
                if i &+ 2 < n && base[i &+ 1] >= 0x30 && base[i &+ 1] <= 0x35 && isDigit(base[i &+ 2]) {
                    let afterSec = i &+ 3
                    if !isWordOrColonAt(base, byteIndex: afterSec, count: n) {
                        // Scan 1..3 minute digits backwards from i
                        var mStart = i
                        while mStart > 0 && (i &- mStart) < 3 && isDigit(base[mStart &- 1]) { mStart &-= 1 }
                        let mLen = i &- mStart
                        if mLen >= 1 && mLen <= 3 {
                            var tsStart = mStart
                            var h = 0
                            if mStart >= 2 && base[mStart &- 1] == 0x3A {
                                let colonPos = mStart &- 1
                                var hStart = colonPos
                                while hStart > 0 && (colonPos &- hStart) < 3 && isDigit(base[hStart &- 1]) { hStart &-= 1 }
                                let hLen = colonPos &- hStart
                                if hLen >= 1 && hLen <= 3 && !isWordOrColonBefore(base, byteIndex: hStart) {
                                    tsStart = hStart
                                    var k = hStart
                                    while k < colonPos { h = h &* 10 &+ Int(base[k] &- 0x30); k &+= 1 }
                                } else {
                                    i &+= 1
                                    continue
                                }
                            } else if isWordOrColonBefore(base, byteIndex: mStart) {
                                i &+= 1
                                continue
                            }
                            if matches.last.map({ $0.1 <= tsStart }) ?? true {
                                var m = 0
                                var k = mStart
                                while k < i { m = m &* 10 &+ Int(base[k] &- 0x30); k &+= 1 }
                                let s = Int(base[i &+ 1] &- 0x30) &* 10 &+ Int(base[i &+ 2] &- 0x30)
                                let seconds = h &* 3600 &+ m &* 60 &+ s
                                if duration.map({ Double(seconds) <= $0 }) ?? true,
                                   let url = URL(string: "\(seekScheme)://position/\(seconds)") {
                                    matches.append((tsStart, afterSec, url))
                                    i = afterSec
                                    continue
                                }
                            }
                        }
                    }
                }
                i &+= 1
            }
            return matches
        }
    }

    private static func prepareText(_ source: String, duration: Double?, base: URL?) -> AttributedString {
        var result = AttributedString()
        if source.utf8.contains(UInt8(ascii: "<")) {
            var start = source.startIndex
            for match in anchorRegex.matches(in: source, range: NSRange(source.startIndex..., in: source)) {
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
        } else {
            appendText(source[...])
        }
        return result

        func appendText(_ raw: Substring) {
            let text = Presentation.stripShowNotesMarkup(String(raw), trimming: false)
            guard !text.isEmpty else { return }
            guard mightContainLinkOrTimestamp(text) else {
                result += AttributedString(text)
                return
            }
            let matches = scanLinksAndTimestamps(in: text, duration: duration)
            guard !matches.isEmpty else {
                result += AttributedString(text)
                return
            }
            let utf8 = text.utf8
            var cursor = utf8.startIndex
            var cursorOffset = 0
            for (startByte, endByte, url) in matches {
                guard startByte >= cursorOffset else { continue }
                let matchStart = utf8.index(cursor, offsetBy: startByte &- cursorOffset)
                let matchEnd = utf8.index(matchStart, offsetBy: endByte &- startByte)
                if matchStart > cursor {
                    result += AttributedString(text[cursor..<matchStart])
                }
                var link = AttributedString(text[matchStart..<matchEnd])
                link.link = url
                result += link
                cursor = matchEnd
                cursorOffset = endByte
            }
            if cursor < utf8.endIndex {
                result += AttributedString(text[cursor...])
            }
        }
    }
}
#endif

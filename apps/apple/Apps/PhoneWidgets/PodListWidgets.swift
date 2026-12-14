import AppIntents
import SwiftUI
import WidgetKit

@main struct PodListWidgets: WidgetBundle {
    var body: some Widget {
        ListeningWidget()
        ListeningControl()
    }
}

enum WidgetContent: String, AppEnum {
    case current, playlist, recent
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Content"
    static let caseDisplayRepresentations: [Self: DisplayRepresentation] = [
        .current: "Resume", .playlist: "Favourite Playlist", .recent: "Recent Episodes"
    ]
}

struct ListeningOptions: WidgetConfigurationIntent {
    static let title: LocalizedStringResource = "PodList"
    @Parameter(title: "Content", default: .current) var content: WidgetContent
    @Parameter(title: "Favourite Playlist") var playlist: WidgetPlaylist?
}

struct ListeningEntry: TimelineEntry {
    let date: Date
    let library: WidgetLibrary?
    let options: ListeningOptions
}

struct LibraryTimeline: AppIntentTimelineProvider {
    func placeholder(in context: Context) -> ListeningEntry {
        ListeningEntry(date: .now, library: nil, options: ListeningOptions())
    }
    func snapshot(for configuration: ListeningOptions, in context: Context) async -> ListeningEntry {
        ListeningEntry(date: .now, library: WidgetLibrary.read(), options: configuration)
    }
    func timeline(for configuration: ListeningOptions, in context: Context) async -> Timeline<ListeningEntry> {
        Timeline(entries: [await snapshot(for: configuration, in: context)], policy: .after(Date.now.addingTimeInterval(3600)))
    }
}

struct ListeningWidget: Widget {
    var body: some WidgetConfiguration {
        AppIntentConfiguration(kind: "app.podlist.listening", intent: ListeningOptions.self, provider: LibraryTimeline()) { entry in
            ListeningView(entry: entry)
                .privacySensitive()
                .containerBackground(.fill.tertiary, for: .widget)
        }
        .configurationDisplayName("PodList")
        .description("Resume listening, open a favourite Playlist or browse recent Episodes.")
        .supportedFamilies([.systemSmall, .systemMedium, .accessoryRectangular, .accessoryInline, .accessoryCircular])
    }
}

struct ListeningView: View {
    @Environment(\.widgetFamily) private var family
    let entry: ListeningEntry

    var body: some View {
        if let library = entry.library {
            switch entry.options.content {
            case .current:
                if let item = library.current {
                    itemView(item, title: library.active, symbol: "play.fill")
                        .overlay(alignment: .bottomTrailing) {
                            if family == .systemMedium {
                                Button(intent: PodListControlIntent(.resume, expected: library.device + ":" + item.id)) {
                                    Label("Resume", systemImage: "play.fill")
                                }.buttonStyle(.borderedProminent)
                            }
                        }
                } else { Label("Choose an Episode", systemImage: "headphones") }
            case .playlist:
                if let item = library.playlists.first(where: { library.device + ":" + $0.id == entry.options.playlist?.id }) {
                    itemView(item, title: "Playlist", symbol: "music.note.list")
                } else { Label("Choose a Playlist", systemImage: "music.note.list") }
            case .recent:
                if family == .systemMedium, !library.recent.isEmpty {
                    VStack(alignment: .leading, spacing: 8) {
                        Label("Recent Episodes", systemImage: "clock").font(.caption.bold()).foregroundStyle(.secondary)
                        ForEach(library.recent.prefix(3)) { item in
                            Link(destination: item.url) {
                                Text(item.name).font(.subheadline).lineLimit(1).frame(maxWidth: .infinity, alignment: .leading)
                            }
                        }
                    }
                } else if let item = library.recent.first {
                    itemView(item, title: "Latest Episode", symbol: "clock")
                } else { Label("No Episodes", systemImage: "clock") }
            }
        } else { Label("Open PodList", systemImage: "headphones") }
    }

    @ViewBuilder private func itemView(_ item: WidgetLibrary.Item, title: String, symbol: String) -> some View {
        Group {
            switch family {
            case .accessoryInline: Label(item.name, systemImage: symbol)
            case .accessoryCircular: Image(systemName: symbol).accessibilityLabel(item.name)
            default:
                VStack(alignment: .leading, spacing: 4) {
                    Label(title, systemImage: symbol).font(.caption.bold()).lineLimit(1).foregroundStyle(.secondary)
                    Text(item.name).font(.headline).lineLimit(family == .systemSmall ? 4 : 2)
                }.frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
            }
        }.widgetURL(item.url)
    }
}

struct ControlOptions: ControlConfigurationIntent {
    static let title: LocalizedStringResource = "PodList Control"
    @Parameter(title: "Action", default: .resume) var action: WidgetCommand
    @Parameter(title: "Playlist") var playlist: WidgetPlaylist?
}

struct ListeningControl: ControlWidget {
    var body: some ControlWidgetConfiguration {
        AppIntentControlConfiguration(kind: "app.podlist.control", intent: ControlOptions.self) { options in
            ControlWidgetButton(action: PodListControlIntent(options.action, playlist: options.playlist)) {
                Label(options.action.label, systemImage: options.action.symbol)
            }
        }
        .displayName("PodList")
        .description("Resume, star the current Episode, or switch to a Playlist.")
    }
}

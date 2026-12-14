#if os(iOS)
import SwiftUI
import PodListData

struct PhoneActivity: View {
    let app: ApplicationModel
    let editing: PlaylistEditingModel
    let id: String
    @Environment(\.dismiss) private var dismiss
    @State private var timeline = false
    @State private var events: [PlaylistTimelineRow] = []
    @State private var history: [Finish] = []
    @State private var loading = true
    @State private var error = false
    @State private var limit = 200
    @State private var more = false
    @State private var retry = 0

    private struct Finish: Identifiable, Sendable {
        let id: Int
        let title: String
        let when: String
    }

    private struct Request: Equatable {
        let timeline: Bool
        let limit: Int
        let retry: Int
    }

    var body: some View {
        List {
            Picker("Activity", selection: $timeline) {
                Text("History").tag(false)
                Text("Timeline").tag(true)
            }.pickerStyle(.segmented)
            if error {
                Button("Retry Loading Activity") { retry += 1 }
            } else if loading {
                ProgressView()
            } else if timeline {
                Section {
                    if events.isEmpty { Text("No recent activity") }
                    ForEach(events) { row in
                        if row.canRewind {
                            NavigationLink {
                                PhoneRewind(app: app, editing: editing, id: id, target: row.event.moment)
                            } label: {
                                event(row)
                                Text("Rewind to Here…").font(.caption).foregroundStyle(.tint)
                            }
                        } else { event(row) }
                    }
                } footer: { Text("The Timeline keeps the last 30 days of listening and edits.") }
            } else {
                Section {
                    if history.isEmpty { Text("No Episodes finished through this Playlist.") }
                    ForEach(history) { item in
                        VStack(alignment: .leading) {
                            Text(item.title)
                            Text(item.when).font(.caption).foregroundStyle(.secondary)
                        }
                    }
                    if more { Button("Load More") { limit += 200 } }
                } footer: { Text("Marking an Episode Played by hand doesn’t add it to History.") }
            }
        }
        .navigationTitle(timeline ? "Listening Timeline" : "History")
        .navigationBarTitleDisplayMode(.inline)
        .toolbar { Button("Done") { dismiss() } }
        .safeAreaInset(edge: .bottom) { PhoneEpisodeEditStatus(app: app, editing: editing) }
        .task(id: Request(timeline: timeline, limit: limit, retry: retry)) {
            guard let database = app.database else { return }
            loading = true
            error = false
            await observeLibraryResults(in: database, affects: { $0.affectsEpisodeRows || $0.stateParts.contains("playlist") }) { minimum, _ in
                do {
                    let store = database.episodeStore
                    if timeline {
                        let result = try await store.timeline(playlistID: id, trashed: false, now: EpisodeCountClock.system.now())
                        let rows = await Self.project(result.value)
                        guard !Task.isCancelled, result.revision >= minimum else { return nil }
                        events = rows
                        loading = false
                        error = false
                        return (result.revision, result.value.nextExpiry)
                    }
                    let result = try await store.rows(.history(id), range: 0..<(limit + 1), generation: 0)
                    let rows = await Self.finishes(result.value, limit: limit)
                    guard !Task.isCancelled, result.revision >= minimum else { return nil }
                    history = rows
                    more = result.value.count > limit
                    loading = false
                    error = false
                    return (result.revision, nil)
                } catch {
                    if !Task.isCancelled { self.error = true }
                    return nil
                }
            }
        }
    }

    private func event(_ row: PlaylistTimelineRow) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(row.title)
            Text(row.eventText).font(.subheadline)
            Text(row.dateText).font(.caption).foregroundStyle(.secondary)
        }
    }

    @concurrent private static func project(_ timeline: EpisodeTimeline) async -> [PlaylistTimelineRow] {
        PlaylistTimelineProjection(timeline).rows
    }

    @concurrent private static func finishes(_ rows: [EpisodeSummary], limit: Int) async -> [Finish] {
        rows.prefix(limit).enumerated().map { index, row in
            Finish(id: index, title: row.title, when: row.finishedAt.map(Presentation.timelineDate) ?? "")
        }
    }
}

private struct PhoneRewind: View {
    let app: ApplicationModel
    let editing: PlaylistEditingModel
    let id: String
    let target: Int64
    @Environment(\.dismiss) private var dismiss
    @State private var preview: RewindDisplay?
    @State private var loaded = false
    @State private var message: String?
    @State private var retry = 0

    var body: some View {
        Form {
            if let message { Text(message).foregroundStyle(.secondary) }
            if let preview {
                Section("Return to \(preview.date)") { Text(preview.cursor) }
                Section("Unplayed Again") { Text(preview.unplayed) }
                Section("Back in the Playlist") { Text(preview.restored) }
                Section("What Stays") {
                    Text("Later additions, reorders and manual Played marks stay. Positions gained since this moment reset. The permanent Listening Log is unchanged. You can undo Rewind.")
                }
                Button("Rewind to Here") {
                    Task {
                        switch await editing.rewind(id, to: target, confirming: preview.effects) {
                        case .committed: dismiss()
                        case .changed:
                            message = "The Playlist changed. Review the updated effects before rewinding."
                            self.preview = nil
                            retry += 1
                        case .failed: message = editing.error ?? "Couldn’t rewind. Try again."
                        }
                    }
                }.disabled(editing.busy)
            } else if loaded {
                Text("This moment is no longer available.")
                Button("Retry") { retry += 1 }
            } else { ProgressView("Preparing Rewind…") }
        }
        .navigationTitle("Review Rewind")
        .toolbar { Button("Cancel") { dismiss() }.disabled(editing.busy) }
        .interactiveDismissDisabled(editing.busy)
        .task(id: retry) {
            loaded = false
            guard let store = app.database?.episodeStore else { loaded = true; return }
            let result = try? await store.rewind(playlistID: id, target: target, now: EpisodeCountClock.system.now())
            preview = await RewindDisplay.prepare(result?.value, target: target)
            loaded = true
        }
    }
}
#endif

#if os(iOS)
import SwiftUI
import PodListData
import PodListDomain

struct PhoneDownloads: SwiftUI.View {
    let app: ApplicationModel
    let library: LibraryModel
    @AppStorage("PodList.downloads.wifiOnly") private var wifiOnly = false
    @State private var mode: DownloadMode = .never
    @State private var cap: Int64?
    @State private var selection: Set<String> = []
    @State private var groups: [Group] = []
    @State private var names: [String: String] = [:]
    @State private var ids: [String] = []
    @State private var total = ""
    @State private var working = false
    @State private var failure: String?

    private struct Group: Identifiable {
        let id: DownloadMode
        let name: String
        let items: [Subscription]
    }

    var body: some SwiftUI.View {
        Form {
            Section {
                Toggle("Wi-Fi Only", isOn: $wifiOnly)
                NavigationLink("Storage and Transfers") { storage }
            } footer: {
                Text("Wi-Fi Only applies to new audio transfers on this Device. Manual downloads are independent of automatic limits.")
            }
            Section("Change Download Rules") {
                PhoneRuleFields(mode: $mode, cap: $cap)
                Button("Apply to \(selection.count) Podcasts") {
                    working = true
                    failure = nil
                    let ids = Array(selection)
                    Task {
                        defer { working = false }
                        if await app.setDownloadRules(subscriptions: ids, mode: mode, cap: mode == .never ? nil : cap) {
                            selection.removeAll()
                        } else { failure = app.editing?.error ?? "Couldn’t save Download Rules. Try again." }
                    }
                }.disabled(selection.isEmpty || working)
                if let failure { Text(failure).foregroundStyle(.red) }
            }
            ForEach(groups) { group in
                Section(group.name) {
                    ForEach(group.items, id: \.id) { show in
                        Button {
                            if !selection.insert(show.id).inserted { selection.remove(show.id) }
                        } label: {
                            HStack {
                                Image(systemName: selection.contains(show.id) ? "checkmark.circle.fill" : "circle")
                                Text(show.title)
                                Spacer()
                                if let cap = library.downloadRule(show.id)?.keepAtMost { Text("Keep \(cap)").foregroundStyle(.secondary) }
                            }
                        }
                        .accessibilityAddTraits(selection.contains(show.id) ? .isSelected : [])
                    }
                }
            }
        }
        .navigationTitle("Downloads")
        .onChange(of: library.snapshotIdentity, initial: true) {
            let shows = library.subscriptions.filter { $0.unsubscribedAt == nil }.sorted { $0.title.localizedStandardCompare($1.title) == .orderedAscending }
            selection.formIntersection(shows.map(\.id))
            groups = DownloadMode.allCases.compactMap { value in
                let items = shows.filter { (library.downloadRule($0.id)?.mode ?? .never) == value }
                let name = value == .never ? "Stream" : value == .onEntry ? "When Added to a Playlist" : "As Published"
                return items.isEmpty ? nil : Group(id: value, name: name, items: items)
            }
        }
    }

    private var storage: some SwiftUI.View {
        List {
            Section("On This Device") {
                Text(total).monospacedDigit()
                if ids.isEmpty { Text("No downloads yet.") }
            }
            ForEach(ids, id: \.self) { id in
                if let status = app.downloadStatuses[id] {
                    let action = EpisodeDownloadAction.primary(for: status.phase)
                    VStack(alignment: .leading, spacing: 8) {
                        Text(names[id] ?? "Episode details pending sync").font(.headline)
                        Text(status.manual ? "Manual" : "Automatic").font(.caption).foregroundStyle(.secondary)
                        if status.phase == .transferring {
                            ProgressView(value: status.total > 0 ? Double(status.received) / Double(status.total) : nil)
                        } else if status.phase == .queued { Text("Queued") }
                        else if let error = status.error { Text(error).foregroundStyle(.red) }
                        Button(action.title) { action.perform([id], app: app) }.buttonStyle(.borderless)
                        if status.phase == .failed {
                            Button("Cancel Download") { app.removeDownload(id) }.buttonStyle(.borderless)
                        }
                    }
                }
            }
            if let error = app.downloadError { Text(error).foregroundStyle(.red) }
        }
        .navigationTitle("Storage and Transfers")
        .onChange(of: app.downloadStatuses, initial: true) {
            let statuses = app.downloadStatuses
            if Set(statuses.keys) != Set(ids) { ids = statuses.keys.sorted() }
            let bytes = statuses.values.reduce(Int64(0)) { $0 + max($1.received, 0) }
            total = ByteCountFormatter.string(fromByteCount: bytes, countStyle: .file)
        }
        .task(id: ids) {
            guard let store = app.database?.episodeStore else { return }
            let rows = try? await store.summaries(ids: ids, generation: 0)
            if !Task.isCancelled { names = Dictionary(uniqueKeysWithValues: (rows?.value ?? []).map { ($0.id, $0.title) }) }
        }
    }
}
#endif

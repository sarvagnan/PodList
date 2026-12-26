#if os(iOS)
import SwiftUI
import PodListDomain
import PodListData
import UniformTypeIdentifiers

/// What Play does to the order, outside a Playlist and from one.
struct PhonePlayOrder: SwiftUI.View {
    let app: ApplicationModel
    var body: some SwiftUI.View {
        Section {
            PlayPlacementPicker(app: app).pickerStyle(.inline).labelsHidden()
        } header: { Text(PlayPlacement.setting) } footer: { Text(app.playChoices.help(PlayPlacement.help)) }
        Section {
            PlaylistPlayPicker(app: app).pickerStyle(.inline).labelsHidden()
        } header: { Text(PlaylistPlay.setting) } footer: { Text(app.playChoices.help(PlaylistPlay.help)) }
    }
}

struct PhonePlaybackSettings: SwiftUI.View {
    let app: ApplicationModel
    let library: LibraryModel
    let editing: PlaylistEditingModel
    @StateObject private var state: SheetState<GeneralSettingsEdits>
    private var draft: GeneralSettingsEdits { state.value }

    init(app: ApplicationModel, library: LibraryModel, editing: PlaylistEditingModel) {
        self.app = app
        self.library = library
        self.editing = editing
        _state = StateObject(wrappedValue: SheetState(GeneralSettingsEdits(playback: library.state.playbackSettings,
            trashDays: library.state.trashDays ?? 30, drafts: editing.drafts)))
    }

    var body: some SwiftUI.View {
        PhonePlayOrder(app: app)
        Section {
            Picker("Speed", selection: field(\.speed, "Speed")) {
                ForEach([0.5, 0.75, 1, 1.25, 1.5, 1.75, 2, 2.5, 3], id: \.self) { speed in
                    Text("\(speed.formatted())×").tag(speed)
                }
            }
            seconds("Skip intro", field(\.skipIntro, "Skip Intro"))
            seconds("Skip outro", field(\.skipOutro, "Skip Outro"))
            failures(["Speed", "Skip Intro", "Skip Outro"])
        }
        .onChange(of: library.state.playbackSettings) { _, value in
            draft.reconcile(playback: value, trashDays: library.state.trashDays ?? 30)
        }
        Section {
            Toggle("Resume with context", isOn: Binding(get: { app.playChoices.resumeContext }, set: { app.choose(PlayChoices(resumeContext: $0)) }))
        } footer: { Text(app.playChoices.help("Replay a few seconds after a longer pause.")) }
        Section("Sound") {
            Toggle("Volume boost", isOn: field(\.volumeBoost, "Volume Boost"))
            failures(["Volume Boost"])
        }
    }

    private func failures(_ keys: [String]) -> some SwiftUI.View {
        ForEach(keys, id: \.self) { key in
            if let message = draft.failures[key] {
                Text(message).foregroundStyle(.red)
                Button("Retry \(key)") { draft.save(.setPlaybackSettings(settings: draft.playback), setting: key, using: editing) }
            }
        }
    }

    private func seconds(_ title: String, _ value: Binding<Double>) -> some SwiftUI.View {
        LabeledContent(title) {
            HStack(spacing: 4) {
                TextField(title, value: value, format: .number).keyboardType(.decimalPad).multilineTextAlignment(.trailing)
                    .accessibilityLabel("\(title) in seconds")
                Text("sec").fixedSize().accessibilityHidden(true)
            }
        }
    }

    private func field<T>(_ path: WritableKeyPath<PlaybackSettings, T>, _ key: String) -> Binding<T> {
        Binding(get: { draft.playback[keyPath: path] }, set: { value in
            if let seconds = value as? Double, !seconds.isFinite || seconds < 0 { return }
            draft.playback[keyPath: path] = value
            draft.save(.setPlaybackSettings(settings: draft.playback), setting: key, using: editing)
        })
    }
}

struct PhoneDeletedPlaylists: SwiftUI.View {
    let library: LibraryModel
    let editing: PlaylistEditingModel
    @StateObject private var state: SheetState<GeneralSettingsEdits>
    private var draft: GeneralSettingsEdits { state.value }

    init(library: LibraryModel, editing: PlaylistEditingModel) {
        self.library = library
        self.editing = editing
        _state = StateObject(wrappedValue: SheetState(GeneralSettingsEdits(playback: library.state.playbackSettings,
            trashDays: library.state.trashDays ?? 30, drafts: editing.drafts)))
    }

    var body: some SwiftUI.View {
        Picker(TrashSetting.title, selection: Binding(get: { draft.trashDays }, set: save)) {
            ForEach([Int64(1), 7, 14, 30, 60, 90, 365], id: \.self) { days in
                Text(CountText.format(days, .day)).tag(days)
            }
        }
        .onChange(of: library.state.trashDays) { _, days in
            draft.reconcile(playback: library.state.playbackSettings, trashDays: days ?? 30)
        }
        if let message = draft.failures[TrashSetting.edit] {
            Text(message).foregroundStyle(.red)
            Button("Retry") { save(draft.trashDays) }
        }
    }

    private func save(_ days: Int64) {
        draft.trashDays = days
        draft.save(.setTrashDays(days: days), setting: TrashSetting.edit, using: editing)
    }
}

struct PhoneStatistics: SwiftUI.View {
    let app: ApplicationModel
    @State private var stats: ListeningStatsScreenContent?

    var body: some SwiftUI.View {
        Group {
            if let stats {
                if stats.isEmpty {
                    ContentUnavailableView("No Listening Yet", systemImage: "headphones",
                                           description: Text("Play an Episode to start recording listening time."))
                } else {
                    List {
                        Section("Listening Time") {
                            ForEach(stats.totals) { item in LabeledContent(item.label, value: item.value) }
                            LabeledContent("Listening Streak", value: stats.streak)
                        }
                        Section("Top Podcasts") {
                            ForEach(stats.podcasts) { item in LabeledContent(item.label, value: item.value) }
                        }
                        if stats.hasDailyData {
                            Section("Daily Listening") {
                                ForEach(stats.days) { item in LabeledContent(item.label, value: item.value) }
                            }
                        }
                        Text("Partial listening counts toward time. Only playback finishes count as finished Episodes. Marking Unplayed or rewinding can lower the finished count. Listening time stays recorded.")
                            .font(.footnote).foregroundStyle(.secondary)
                    }
                }
            } else { ProgressView() }
        }
        .navigationTitle("Listening stats")
        .task {
            if let database = app.database { await observeListeningStats(in: database) { stats = $0 } }
        }
    }
}

private struct PhoneOPMLFile: FileDocument {
    static var readableContentTypes: [UTType] { [.xml, .data] }
    /// Without this the exporter saves the first readable type, and adds .xml to the name.
    static var writableContentTypes: [UTType] { [opml] }
    static let opml = UTType(filenameExtension: "opml") ?? .xml
    let data: Data
    init(_ xml: String) { data = Data(xml.utf8) }
    init(configuration: ReadConfiguration) throws { data = configuration.file.regularFileContents ?? Data() }
    func fileWrapper(configuration: WriteConfiguration) throws -> FileWrapper { FileWrapper(regularFileWithContents: data) }

    @concurrent static func read(_ url: URL) async throws -> [String] {
        let scoped = url.startAccessingSecurityScopedResource()
        defer { if scoped { url.stopAccessingSecurityScopedResource() } }
        let file = try FileHandle(forReadingFrom: url)
        defer { try? file.close() }
        let bytes = try file.read(upToCount: 8 * 1024 * 1024 + 1) ?? Data()
        guard bytes.count <= 8 * 1024 * 1024 else { throw OPMLFailure.tooLarge }
        return try OPML.parse(OPML.decode(bytes))
    }

    @concurrent static func export(_ library: LibraryModel) async -> Self {
        Self(OPML.generate(library.subscriptions))
    }
}

struct PhoneOPML: SwiftUI.View {
    let editor: LibraryEditingModel
    let library: LibraryModel
    @State private var selecting = false
    @State private var reading = false
    @State private var exporting = false
    @State private var file: PhoneOPMLFile?
    @State private var failure: String?

    var body: some SwiftUI.View {
        Form {
            Section {
                Button(editor.importReady ? "Choose a Different File" : "Choose OPML File") { selecting = true }
                    .disabled(editor.busy || reading)
                Button("Export OPML") {
                    Task { file = await PhoneOPMLFile.export(library); exporting = true }
                }
                if reading { ProgressView() }
                if let failure = failure ?? editor.error { Text(failure).foregroundStyle(.red) }
            }
            if !editor.importName.isEmpty {
                Section {
                    if editor.importReady {
                        Text("\(editor.importTotal) podcasts, \(editor.importExisting) already in your Library.")
                        Button(editor.importPaused ? "Resume Import" : "Import") { editor.startImport() }
                        Button("Cancel", role: .cancel) { editor.cancelImportSelection() }
                    }
                    if editor.busy {
                        Text("Importing \(editor.importCompleted) of \(editor.importTotal)")
                        Button("Cancel Import", role: .destructive) { editor.cancelImport() }
                            .disabled(editor.importCancellationRequested)
                    } else if editor.importCompleted > 0 {
                        Text("\(editor.importAdded) added, \(editor.importSkipped) already in the Library, \(editor.importFailed.count) failed.")
                    }
                    if !editor.importFailed.isEmpty {
                        Button("Retry Failed Imports") { Task { await editor.retryImport() } }.disabled(editor.busy)
                    }
                } header: { Text(editor.importName) } footer: {
                    Text("You can leave Settings. Import progress stays in Library. Unfinished imports resume when PodList reopens unless you cancel.")
                }
                Section("Podcasts") {
                    ForEach(editor.importFeeds, id: \.self) { feed in
                        VStack(alignment: .leading) {
                            Text(feed).textSelection(.enabled)
                            Text(editor.importFailureReasons[feed] ?? editor.importResults[feed] ?? "Waiting")
                                .foregroundStyle(.secondary).font(.callout)
                        }
                    }
                }
            }
        }
        .navigationTitle("Import and export")
        .fileImporter(isPresented: $selecting, allowedContentTypes: [.data]) { result in
            reading = true
            failure = nil
            editor.cancelImportSelection()
            Task {
                defer { reading = false }
                do {
                    let url = try result.get()
                    let feeds = try await PhoneOPMLFile.read(url)
                    await editor.selectImportFeeds(feeds, name: url.lastPathComponent)
                } catch { failure = LibraryMessages.failure(error) }
            }
        }
        .fileExporter(isPresented: $exporting, document: file, contentType: PhoneOPMLFile.opml,
                      defaultFilename: "PodList.opml") { result in
            if case let .failure(error) = result { failure = LibraryMessages.failure(error) }
        }
    }
}
#endif

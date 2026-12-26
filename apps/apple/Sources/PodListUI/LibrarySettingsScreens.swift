#if os(macOS)
import SwiftUI
import AppKit
import Charts
import UniformTypeIdentifiers
import PodListDomain
import PodListData

struct AutomationSettingsScreen: SwiftUI.View {
    @Bindable var settings: AutomationSettings
    @Environment(\.hostedOpenWindow) private var hostedOpenWindow
    @Environment(\.openURL) private var openURL
    var body: some SwiftUI.View {
        Group {
            Form {
                if hostedOpenWindow == nil {
                    Section("Shortcuts and Siri") {
                        Text("Play, pause, add Episodes to a Playlist, mark them and more from Shortcuts, Spotlight and Siri. There’s nothing to turn on.")
                            .macContentFont(.caption).foregroundStyle(MacReadableSecondaryStyle())
                        Button("Open Shortcuts") { if let url = URL(string: "shortcuts://") { openURL(url) } }
                    }
                }
                Section("MCP server") {
                    Toggle("Enable MCP Server", isOn: Binding(get: { settings.isEnabled }, set: { settings.setEnabled($0) }))
                        // A grouped Form draws the title beside an unnamed switch for accessibility.
                        .accessibilityLabel("Enable MCP Server")
                    Text("Any app running as this user on this Mac can then read the Library and control playback.")
                        .macContentFont(.caption).foregroundStyle(MacReadableSecondaryStyle())
                    Text(hostedOpenWindow == nil
                         ? "This setting applies only to this Mac."
                         : "This setting applies only to PodList GPUI on this Mac. Use the GPUI bridge path below to access this Library.")
                        .macContentFont(.caption).foregroundStyle(MacReadableSecondaryStyle())
                    if let error = settings.error {
                        FailureFeedback(message: error, indexedElsewhere: true) { settings.retry() }
                    }
                    if settings.isEnabled {
                        LabeledContent("Bridge Path") { Text(settings.bridgePath).textSelection(.enabled) }
                        Text("MCP client configuration").macContentFont(.headline)
                        Text(settings.clientConfiguration).macContentFont(.system(.caption, design: .monospaced, weight: nil)).textSelection(.enabled)
                        Button("Copy Configuration", action: copyConfiguration)
                    }
                }
                Section("Command-line tool") {
                    Toggle("Enable Command-Line Tool", isOn: Binding(get: { settings.isCLIEnabled }, set: { settings.setCLIEnabled($0) }))
                        .accessibilityLabel("Enable Command-Line Tool")
                    Text("The podlist command can then play, seek, change speed, edit and undo in this Library. It works without MCP. Any app running as this user on this Mac can run it.")
                        .macContentFont(.caption).foregroundStyle(MacReadableSecondaryStyle())
                    if let error = settings.cliError {
                        FailureFeedback(message: error, indexedElsewhere: true) { settings.retry() }
                    }
                    if settings.isCLIEnabled {
                        LabeledContent("Command") { Text(settings.cliPath).textSelection(.enabled) }
                        Button("Link podlist Command") { settings.linkCommand() }
                        if let status = settings.linkStatus {
                            Text(status).macContentFont(.caption).textSelection(.enabled)
                        }
                        Text("Links ~/.local/bin/podlist to this app. Run podlist --help. Pass --launch to open PodList first. For completions run podlist completions with zsh, bash, fish or powershell.")
                            .macContentFont(.caption).foregroundStyle(MacReadableSecondaryStyle())
                    }
                }
            }.formStyle(.grouped)
                .contentSizedSettingsForm(pane: .automation)
        }
    }
    private func copyConfiguration() {
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(settings.clientConfiguration, forType: .string)
    }
}

/// Settings' own copy of a pane that needs an open Library.
private struct NoLibrarySettings: SwiftUI.View {
    var body: some SwiftUI.View {
        Text("Open a Library to change these settings.")
            .macContentFont(.callout).foregroundStyle(MacReadableSecondaryStyle())
    }
}

struct PlaybackSettingsScreen: SwiftUI.View {
    let app: ApplicationModel
    var body: some SwiftUI.View {
        Form {
            if let library = app.library, let editor = app.libraryEditing, let editing = app.editing {
                PlaybackSettingsFields(app: app, library: library, editor: editor, editing: editing).id(editor.scope)
            } else {
                Section {
                    PlayPlacementField(app: app)
                    PlaylistPlayField(app: app)
                    ResumeContextField(app: app)
                }
                Section("Sound") { NoLibrarySettings() }
            }
        }.formStyle(.grouped)
            .contentSizedSettingsForm(pane: .playback)
    }
}

private struct PlayPlacementField: SwiftUI.View {
    let app: ApplicationModel
    var body: some SwiftUI.View {
        VStack(alignment: .leading, spacing: 5) {
            // Only on the pop-up: as a list of choices it would replace each choice's own name.
            PlayPlacementPicker(app: app).accessibilityLabel(PlayPlacement.setting)
            Text(app.playChoices.help(PlayPlacement.help))
                .macContentFont(.caption).foregroundStyle(MacReadableSecondaryStyle())
                .fixedSize(horizontal: false, vertical: true)
        }
    }
}

private struct PlaylistPlayField: SwiftUI.View {
    let app: ApplicationModel
    var body: some SwiftUI.View {
        VStack(alignment: .leading, spacing: 5) {
            PlaylistPlayPicker(app: app).accessibilityLabel(PlaylistPlay.setting)
            Text(app.playChoices.help(PlaylistPlay.help))
                .macContentFont(.caption).foregroundStyle(MacReadableSecondaryStyle())
                .fixedSize(horizontal: false, vertical: true)
        }
    }
}

private struct ResumeContextField: SwiftUI.View {
    let app: ApplicationModel
    var body: some SwiftUI.View {
        Toggle("Resume with context", isOn: Binding(get: { app.playChoices.resumeContext }, set: { app.choose(PlayChoices(resumeContext: $0)) }))
            .accessibilityLabel("Resume with context")
            .help(app.playChoices.help("Replay a few seconds after a longer pause."))
    }
}

struct PlaylistSettingsScreen: SwiftUI.View {
    let app: ApplicationModel
    var body: some SwiftUI.View {
        Form {
            if let library = app.library, let editor = app.libraryEditing, let editing = app.editing {
                Section { DeletedPlaylistsField(library: library, editing: editing).id(editor.scope) }
                Section {
                    FeedCheckIntervalField(library: library, editing: editing).id(editor.scope)
                    let refresh = app.feedRefreshAction(.all)
                    VStack(alignment: .leading, spacing: 5) {
                        Button("Refresh Now") { refresh?() }.disabled(refresh == nil)
                        Text(app.isStandalone
                             ? "Each feed is checked at most this often while PodList runs, including Refresh Now. Failed checks retry with increasing waits, up to a day. The wait survives restarting PodList."
                             : "Each feed is checked at most this often, including Refresh Now. The setting syncs to all your devices.")
                            .macContentFont(.caption).foregroundStyle(MacReadableSecondaryStyle())
                            .fixedSize(horizontal: false, vertical: true)
                    }
                    if app.feedRefreshProgress != nil || app.feedRefreshIssue != nil || app.feedRefreshStatus != nil {
                        FeedRefreshFeedback(app: app)
                    }
                    if let error = app.syncError { Text(error).foregroundStyle(Color.podListError) }
                }
                Section("Import and export (OPML)") {
                    Button("Import OPML…") { LibraryFileActions.importOPML(app) }
                    OPMLImportContent(editor: editor, choose: { LibraryFileActions.importOPML(app) }, showsFileChooser: false)
                    Button("Export OPML…") { LibraryFileActions.exportOPML(app) }
                }
            } else {
                Section { NoLibrarySettings() }
            }
        }.formStyle(.grouped)
            .contentSizedSettingsForm(pane: .playlists)
    }
}

struct AppearanceSettingsScreen: SwiftUI.View {
    let app: ApplicationModel
    @AppStorage("PodList.appearance") private var appearance = "System"
    var body: some SwiftUI.View {
        Form {
            Section {
                Picker("Theme", selection: $appearance) { ForEach(["System", "Light", "Dark"], id: \.self) { Text($0).tag($0) } }
                    .accessibilityLabel("Theme")
                MacTextSizeControl()
            }
            Section("Episode swipes") {
                EpisodeSwipePickers(preferences: app.episodeSwipePreferences)
            }
        }.formStyle(.grouped)
            .contentSizedSettingsForm(pane: .appearance)
    }
}

struct ServerSettingsScreen: SwiftUI.View {
    @Bindable var app: ApplicationModel
    @AppStorage("PodList.serverDraft") private var serverDraft = ""
    var body: some SwiftUI.View {
        Form {
            Section {
                if app.connecting {
                    ProgressView("Checking Connection…")
                        .controlSize(.small)
                        .accessibilityIdentifier("settings.connectionProgress")
                }
                if let origin = app.origin {
                    LabeledContent("Server Address") {
                        Text(origin).foregroundStyle(.primary).textSelection(.enabled)
                    }
                    Button("Devices…") {
                        Task { if let url = await app.deviceManagementURL() { NSWorkspace.shared.open(url) } }
                    }
                    SecureField("Pairing code or link", text: $app.pairingInput)
                    Button("Pair This Mac") { Task { await app.pairCurrentServer() } }.disabled(app.pairingInput.isEmpty || app.connecting)
                    if let error = app.connectionError { Text(error).foregroundStyle(Color.podListError) }
                    if app.bringOverAvailable { Button("Bring Library from This Mac…") { Task { await app.offerBringOver() } }.disabled(app.syncing) }
                    if let job = app.bringOverJob {
                        Text(job.complete ? "Library brought over. The original Library on this Mac is retained." : "Bringing over: \(CountText.format(job.imported.count, .podcast)) transferred, \(CountText.format(job.copied.count, .download)) copied. Progress is saved.")
                            .macContentFont(.callout)
                        if !job.complete { Button("Retry") { Task { await app.sync(forceRefresh: true) } }.disabled(app.syncing || app.refreshingFeeds != nil) }
                    }
                    if let error = app.bringOverError { Text(error).foregroundStyle(Color.podListError).textSelection(.enabled) }
                    Button("Disconnect") { app.disconnect() }
                } else {
                    Text(app.isStandalone ? "Standalone Device — your Library is on this Mac." : "Connect to a server from Welcome.")
                        .macContentFont(.caption).foregroundStyle(MacReadableSecondaryStyle()).fixedSize(horizontal: false, vertical: true)
                    LabeledContent("Server Address") {
                        // One name only: a title plus an accessibility label read as
                        // "Server Address, Server Address"; LabeledContent adds none.
                        TextField("", text: Binding(get: { app.serverInput }, set: { app.acceptAddress($0) }), prompt: Text("https://podlist.example.ts.net"))
                            .labelsHidden()
                            .accessibilityLabel("Server Address")
                            .accessibilityIdentifier("settings.serverAddress")
                    }
                    SecureField("Pairing code or link", text: $app.pairingInput)
                    VStack(alignment: .leading, spacing: 5) {
                        Button("Check and Connect") { Task { await app.connect() } }.disabled(app.connecting || app.serverInput.isEmpty)
                        if app.isStandalone {
                            Text("You can preview bringing this Library over after checking the server. Not now keeps the Libraries separate.")
                                .macContentFont(.caption).foregroundStyle(MacReadableSecondaryStyle())
                                .fixedSize(horizontal: false, vertical: true)
                        }
                    }
                    if let error = app.connectionError { Text(error).foregroundStyle(Color.podListError) }
                }
                LibraryRecoveryOptions(app: app)
            }
        }.formStyle(.grouped)
            .contentSizedSettingsForm(pane: .server)
            .onAppear { if app.serverInput.isEmpty { app.serverInput = serverDraft } }
            .onChange(of: app.serverInput) { _, text in serverDraft = text.contains("#") ? "" : text }
    }
}

struct HelpSettingsScreen: SwiftUI.View {
    let app: ApplicationModel
    @Environment(\.openWindow) private var openWindow
    @Environment(\.hostedOpenWindow) private var hostedOpenWindow
    var body: some SwiftUI.View {
        Form {
            Section {
                Button("Getting started") { open("getting-started") }.disabled(app.libraryEditing == nil)
                Button("Listening stats") { open("listening-stats") }.disabled(app.library == nil)
                if hostedOpenWindow == nil { Button("PodList Help and keyboard shortcuts") { open("help") } }
            }
        }.formStyle(.grouped)
            .contentSizedSettingsForm(pane: .help)
    }
    private func open(_ window: String) { hostedOpenWindow?(window) ?? openWindow(id: window) }
}

extension ApplicationModel {
    /// What the menu bar can do for the server while Settings has focus, on any tab.
    var serverMenuActions: [MenuAction: () -> Void] {
        var actions: [MenuAction: () -> Void] = [:]
        if origin != nil {
            actions[.disconnect] = { self.disconnect() }
            if bringOverAvailable && !syncing { actions[.offerBringOver] = { Task { await self.offerBringOver() } } }
        } else if !connecting && !serverInput.isEmpty { actions[.connect] = { Task { await self.connect() } } }
        return actions
    }
}

struct BringOverPreviewScreen: SwiftUI.View {
    @Bindable var app: ApplicationModel
    let preview: BringOverPreview
    var body: some SwiftUI.View {
        PodListSheet(title: "Bring this Mac’s Library over?", width: 560, actionTitle: "Bring Over", actionEnabled: !app.syncing,
                     cancelTitle: "Not Now", cancel: { app.declineBringOver() },
                     action: { Task { await app.acceptBringOver() } }) {
            Text("To \(app.origin ?? "the server")").foregroundStyle(MacReadableSecondaryStyle()).textSelection(.enabled)
            LabeledContent("Subscriptions", value: "\(preview.addedSubscriptions) added · \(preview.mergedSubscriptions) merged")
            LabeledContent("Episodes", value: "\(preview.addedEpisodes) added · \(preview.mergedEpisodes) matched")
            LabeledContent("Playlists", value: "\(preview.playlists) added · Default merged")
            LabeledContent("Entries and Positions", value: "\(CountText.format(preview.entries, .entry)) · \(CountText.format(preview.positions, .position))")
            LabeledContent("Played and Starred", value: "\(preview.played) Played · \(preview.starred) Starred")
            LabeledContent("Listening Log", value: Presentation.time(preview.listeningSeconds))
            LabeledContent("Views and Downloads", value: "\(CountText.format(preview.views, .view)) · \(CountText.format(preview.downloads, .download))")
            Text("Podcasts match by feed address and Episodes by guid. Default Playlist Entries, Positions, Played and Starred marks and the Listening Log merge with the server. Other Playlists and Views are kept with unique names. Saved settings and this Mac’s Download Rules come too; downloads are kept as Manual Downloads.").macContentFont(.callout)
            Text("The original Library stays on this Mac. An interrupted bring-over resumes automatically, or use Retry in Settings. Not Now keeps the Libraries separate; you can return here later.").macContentFont(.callout).foregroundStyle(MacReadableSecondaryStyle())
        } status: {
            if app.syncing { ProgressView().controlSize(.small) }
            if let error = app.bringOverError { Text(error).foregroundStyle(Color.podListError) }
        }
        .focusedSceneValue(\.podListPanelActions, MenuActionContext(actions: [
            .notNow: { app.declineBringOver() }, .bringOver: { Task { await app.acceptBringOver() } }
        ]))
    }
}

private struct PlaybackSettingsFields: SwiftUI.View {
    let app: ApplicationModel
    let library: LibraryModel
    @Bindable var editor: LibraryEditingModel
    let editing: PlaylistEditingModel
    @StateObject private var state: SheetState<GeneralSettingsEdits>
    private var draft: GeneralSettingsEdits { state.value }
    init(app: ApplicationModel, library: LibraryModel, editor: LibraryEditingModel, editing: PlaylistEditingModel) {
        self.app = app; self.library = library; self.editor = editor; self.editing = editing
        _state = StateObject(wrappedValue: SheetState(GeneralSettingsEdits(
            playback: library.state.playbackSettings, effects: library.state.audioSettings?.defaults ?? AudioChoices(), trashDays: library.state.trashDays ?? 30, drafts: editing.drafts)))
    }
    var body: some SwiftUI.View {
        Group {
            Section {
                PlayPlacementField(app: app)
                PlaylistPlayField(app: app)
                Picker("Speed", selection: field(\.speed, setting: "Speed")) {
                    ForEach([0.5, 0.75, 1, 1.25, 1.5, 1.75, 2, 2.5, 3], id: \.self) { Text("\($0.formatted())×").tag($0) }
                    if ![0.5, 0.75, 1, 1.25, 1.5, 1.75, 2, 2.5, 3].contains(draft.playback.speed) { Text("\(draft.playback.speed.formatted())×").tag(draft.playback.speed) }
                }.accessibilityLabel("Speed")
                playbackFailure("Speed")
                PersistentNumberField(label: "Skip intro", field: "settings.skipIntro", value: draft.playback.skipIntro, editor: editor) {
                    draft.playback.skipIntro = $0; savePlayback("Skip Intro")
                }
                playbackFailure("Skip Intro")
                PersistentNumberField(label: "Skip outro", field: "settings.skipOutro", value: draft.playback.skipOutro, editor: editor) {
                    draft.playback.skipOutro = $0; savePlayback("Skip Outro")
                }
                playbackFailure("Skip Outro")
                ResumeContextField(app: app)
            }
            Section("Sound") {
                Toggle("Volume boost", isOn: field(\.volumeBoost, setting: "Volume Boost"))
                    .accessibilityLabel("Volume boost")
                playbackFailure("Volume Boost")
                Toggle("Normalize volume", isOn: effect(\.normalizeVolume, fallback: false))
                    .accessibilityLabel("Normalize volume")
                    .help("Even out recordings. Volume boost pauses while normalization is on.")
                Picker("Enhance speech", selection: effect(\.enhanceSpeech, fallback: .off)) {
                    Text("Off").tag(EnhanceSpeech.off)
                    Text("Light").tag(EnhanceSpeech.light)
                    Text("Strong").tag(EnhanceSpeech.strong)
                }.accessibilityLabel("Enhance speech")
                Picker("Trim silence", selection: effect(\.trimSilence, fallback: .off)) {
                    Text("Off").tag(TrimSilence.off)
                    Text("Gentle").tag(TrimSilence.gentle)
                    Text("Balanced").tag(TrimSilence.balanced)
                    Text("Aggressive").tag(TrimSilence.aggressive)
                }.accessibilityLabel("Trim silence")
                    .help("Speed through long pauses without changing Episode positions.")
                Toggle("Mono audio", isOn: effect(\.monoAudio, fallback: false))
                    .accessibilityLabel("Mono audio")
                    .help("Hear both channels in either ear.")
                if let error = draft.failures["Audio Effects"] {
                    SettingFailure(message: error) { saveEffects() }
                }
            }
        }
        .onChange(of: library.state.audioSettings?.defaults) { _, value in draft.reconcile(effects: value ?? AudioChoices()) }
        .onChange(of: library.state.playbackSettings) { _, value in draft.reconcile(playback: value, trashDays: library.state.trashDays ?? 30) }
    }
    private func field<T>(_ path: WritableKeyPath<PlaybackSettings, T>, setting: String) -> Binding<T> {
        Binding(get: { draft.playback[keyPath: path] }, set: { draft.playback[keyPath: path] = $0; savePlayback(setting) })
    }
    private func effect<T>(_ path: WritableKeyPath<AudioChoices, T?>, fallback: T) -> Binding<T> {
        Binding(get: { draft.effects[keyPath: path] ?? fallback }, set: { draft.effects[keyPath: path] = $0; saveEffects() })
    }
    private func saveEffects() { draft.save(.setAudioSettings(subscriptionId: nil, settings: draft.effects), setting: "Audio Effects", using: editing) }
    private func savePlayback(_ setting: String) { draft.save(.setPlaybackSettings(settings: draft.playback), setting: setting, using: editing) }
    @ViewBuilder private func playbackFailure(_ setting: String) -> some SwiftUI.View {
        if let error = draft.failures[setting] { SettingFailure(message: error) { savePlayback(setting) } }
    }
}

private struct DeletedPlaylistsField: SwiftUI.View {
    let library: LibraryModel
    let editing: PlaylistEditingModel
    @StateObject private var state: SheetState<GeneralSettingsEdits>
    private var draft: GeneralSettingsEdits { state.value }
    init(library: LibraryModel, editing: PlaylistEditingModel) {
        self.library = library; self.editing = editing
        _state = StateObject(wrappedValue: SheetState(GeneralSettingsEdits(
            playback: library.state.playbackSettings, trashDays: library.state.trashDays ?? 30, drafts: editing.drafts)))
    }
    var body: some SwiftUI.View {
        Group {
            Picker(TrashSetting.title, selection: Binding(get: { draft.trashDays }, set: { save($0) })) {
                ForEach([1, 7, 14, 30, 60, 90, 365] as [Int64], id: \.self) { Text(CountText.format($0, .day)).tag($0) }
                if ![1, 7, 14, 30, 60, 90, 365].contains(draft.trashDays) { Text(CountText.format(draft.trashDays, .day)).tag(draft.trashDays) }
            }.accessibilityLabel(TrashSetting.title)
            if let error = draft.failures[TrashSetting.edit] {
                SettingFailure(message: error) { save(draft.trashDays) }
            }
        }
        .onChange(of: library.state.trashDays) { _, days in
            draft.reconcile(playback: library.state.playbackSettings, trashDays: days ?? 30)
        }
    }
    private func save(_ days: Int64) {
        draft.trashDays = days
        draft.save(.setTrashDays(days: days), setting: TrashSetting.edit, using: editing)
    }
}

/// The synced "Check feeds" setting, edited like the other general settings.
private struct FeedCheckIntervalField: SwiftUI.View {
    let library: LibraryModel
    let editing: PlaylistEditingModel
    @StateObject private var state: SheetState<GeneralSettingsEdits>
    private var draft: GeneralSettingsEdits { state.value }
    init(library: LibraryModel, editing: PlaylistEditingModel) {
        self.library = library; self.editing = editing
        _state = StateObject(wrappedValue: SheetState(GeneralSettingsEdits.feedCheck(library, drafts: editing.drafts)))
    }
    var body: some SwiftUI.View {
        Group {
            Picker(FeedCheckChoices.title, selection: Binding(get: { draft.feedRefreshMinutes }, set: { save($0) })) {
                ForEach(FeedCheckChoices.all, id: \.minutes) { Text($0.label).tag($0.minutes) }
            }.accessibilityLabel(FeedCheckChoices.title)
            if let error = draft.failures[FeedCheckChoices.setting] {
                SettingFailure(message: error) { save(draft.feedRefreshMinutes) }
            }
        }
        .onChange(of: library.feedRefreshMinutes) { _, minutes in draft.reconcile(feedRefreshMinutes: minutes) }
    }
    private func save(_ minutes: Int64) { draft.saveFeedCheck(minutes, using: editing) }
}

private struct SettingFailure: SwiftUI.View {
    let message: String
    let retry: () -> Void
    var body: some SwiftUI.View {
        VStack(alignment: .leading, spacing: 4) {
            FailureFeedback(message: message, retryTitle: "Retry Saving Settings", retry: retry).macContentFont(.callout)
        }
    }
}

private struct PersistentNumberField: SwiftUI.View {
    let label: String
    let field: String
    let value: Double
    @Bindable var editor: LibraryEditingModel
    let changed: (Double) -> Void
    @Environment(\.locale) private var locale
    @StateObject private var text: SheetState<String?>
    @FocusState private var focused: Bool
    init(label: String, field: String, value: Double, editor: LibraryEditingModel, changed: @escaping (Double) -> Void) {
        self.label = label; self.field = field; self.value = value; self.editor = editor; self.changed = changed
        _text = StateObject(wrappedValue: SheetState(editor.storedDraft(field)))
    }
    private var stagedText: String? { text.value }
    private var raw: String { stagedText ?? FormNumbers.string(value, locale: locale) }
    private var valid: Bool {
        guard let stagedText else { return value.isFinite && value >= 0 }
        return FormNumbers.nonnegative(stagedText, locale: locale) != nil
    }
    var body: some SwiftUI.View {
        LabeledContent(label) {
            VStack(alignment: .leading, spacing: 4) {
                HStack {
                    TextField(label, text: Binding(get: { raw }, set: { raw in
                        text.value = raw; editor.setDraft(raw, field: field)
                        if let number = FormNumbers.nonnegative(raw, locale: locale), number != value { changed(number) }
                    }))
                    .labelsHidden()
                    .frame(width: 88).textFieldStyle(.roundedBorder).focused($focused)
                    Text("seconds").foregroundStyle(MacReadableSecondaryStyle())
                }
                if !valid { Text("\(label) must be a nonnegative number of seconds.").macContentFont(.caption).foregroundStyle(Color.podListError).fixedSize(horizontal: false, vertical: true) }
            }
        }
        .onChange(of: value) { _, _ in if !focused && valid { text.value = nil; editor.clearDraft(field) } }
        .onChange(of: focused) { _, active in if !active && valid { text.value = nil; editor.clearDraft(field) } }
    }
}

struct GettingStartedScreen: SwiftUI.View {
    let add: () -> Void
    let close: () -> Void

    var body: some SwiftUI.View {
        ContentSizedPanel(width: 500, settings: true) {
            GettingStartedSteps()
        } footer: {
            HStack {
                Button("Add Podcasts…", action: add)
                Spacer()
                Button("Hide Getting Started", action: close).macDefaultAction()
            }
            .padding(.horizontal, 24).padding(.vertical, 16)
        }
        .closesOnEscape(close)
        .focusedSceneValue(\.podListTutorialActions, MenuActionContext(actions: [.dismissTutorial: close]))
    }
}

struct GettingStartedSteps: SwiftUI.View {
    var body: some SwiftUI.View {
        VStack(alignment: .leading, spacing: 16) {
            step("Add Podcasts to Your Library", number: 1,
                 detail: "Search by name or enter a feed address. In Library, you can also choose File › Add Podcasts… (⇧⌘A).")
            step("Understand Views", number: 2,
                 detail: "Views find Episodes. Open a View, or edit its conditions to see the match count change.")
            step("Add Episodes to Playlists", number: 3,
                 detail: "Use Add to a Playlist or Play Now. Each Playlist remembers its own Position.")
        }
        .padding(24)
    }

    private func step(_ title: String, number: Int, detail: String) -> some SwiftUI.View {
        VStack(alignment: .leading, spacing: 5) {
            Label(title, systemImage: "\(number).circle").macContentFont(.headline)
            Text(detail).foregroundStyle(MacReadableSecondaryStyle()).fixedSize(horizontal: false, vertical: true)
        }
    }
}

public struct GettingStartedWindow: SwiftUI.View {
    @Bindable var app: ApplicationModel
    @Environment(\.openWindow) private var openWindow
    @Environment(\.hostedOpenWindow) private var hostedOpenWindow
    @Environment(\.dismissWindow) private var dismissWindow

    public init(app: ApplicationModel) { self.app = app }

    public var body: some SwiftUI.View {
        GettingStartedScreen(add: { hostedOpenWindow?("add-podcasts") ?? openWindow(id: "add-podcasts") },
                             close: { dismissWindow(id: "getting-started") })
            .onDisappear { app.libraryEditing?.showGettingStarted = false }
    }
}

public struct ListeningStatsScreen: SwiftUI.View {
    @Bindable var app: ApplicationModel
    @Environment(\.openWindow) private var openWindow
    @Environment(\.hostedOpenWindow) private var hostedOpenWindow
    @State private var table = false
    @State private var content: ListeningStatsScreenContent?
    @State private var loadedDatabase: LocalDatabase?

    public init(app: ApplicationModel) { self.app = app }
    public var body: some SwiftUI.View {
        let openPlaylist = app.activePlaylistLinkAction { hostedOpenWindow?("library") ?? openWindow(id: "library") }
        let database = app.database
        Group {
            if let content, loadedDatabase === database {
                if content.isEmpty {
                    PodListEmptyState("No Listening Time Yet", systemImage: "chart.bar",
                                      description: "Stats count the time you spend playing Episodes. Moving an Episode’s Position without playing it doesn’t count.") {
                        if let openPlaylist { Button("Open Active Playlist", action: openPlaylist) }
                    }
                } else {
                    ScrollView {
                        VStack(alignment: .leading, spacing: 20) {
                            Text("Time Listened").macContentFont(.headline)
                            ForEach(content.totals) { total in LabeledContent(total.label, value: total.value) }
                            Text("Listening time includes Episodes you have not finished. The finished count includes only Episodes finished by listening; Rewind or Mark Unplayed can reduce it.").macContentFont(.caption).foregroundStyle(MacReadableSecondaryStyle())
                            Text("Listening Streak: \(content.streak)").macContentFont(.headline)
                            if content.hasDailyData {
                                Text("Daily Listening").macContentFont(.headline)
                                Toggle("Show Daily Table", isOn: $table)
                                if table {
                                    ForEach(content.days) { day in LabeledContent(day.label, value: day.value) }
                                } else {
                                    Chart(content.bars) { day in
                                        BarMark(x: .value("Day", day.date, unit: .day), y: .value(content.valueLabel, day.amount))
                                            .foregroundStyle(MacAccentForegroundStyle())
                                    }
                                        .chartXAxis { AxisMarks { _ in
                                            AxisGridLine()
                                            AxisTick()
                                            AxisValueLabel().foregroundStyle(MacReadableSecondaryStyle())
                                        } }
                                        .chartYAxis { AxisMarks { _ in
                                            AxisGridLine()
                                            AxisTick()
                                            AxisValueLabel().foregroundStyle(MacReadableSecondaryStyle())
                                        } }
                                        .chartYScale(domain: 0...content.chartMaximum)
                                        .chartYAxisLabel { Text(content.axisLabel).foregroundStyle(MacReadableSecondaryStyle()) }
                                        .frame(height: 200).accessibilityLabel(content.chartAccessibility)
                                }
                            }
                            if !content.podcasts.isEmpty {
                                Text("Top Podcasts").macContentFont(.headline)
                                ForEach(content.podcasts) { item in
                                    LabeledContent(item.label, value: item.value)
                                }
                            }
                        }.padding(25)
                    }
                    .focusedSceneValue(\.podListDailyTable, content.hasDailyData ? $table : nil)
                }
            } else if database != nil {
                ProgressView()
            } else { PodListEmptyState("Open a Library to see Listening Stats", systemImage: "chart.bar") }
        }
        .task(id: database.map(ObjectIdentifier.init)) {
            guard let database else { return }
            await observeListeningStats(in: database) { built in
                loadedDatabase = database
                content = built
            }
        }
        .focusedSceneValue(\.podListOpenPlaylist, openPlaylist)
        .macContentFont(.body).frame(minWidth: 650, minHeight: 600)
    }
}

@MainActor public enum LibraryFileActions {
    public static func importOPML(_ app: ApplicationModel) {
        guard let editor = app.libraryEditing, !editor.busy else { return }
        let panel = NSOpenPanel(); panel.canChooseDirectories = false; panel.allowsMultipleSelection = false
        panel.allowedContentTypes = [.xml, .data]; panel.message = "Choose an OPML subscriptions document"
        panel.begin { result in
            guard result == .OK, let url = panel.url else { return }
            Task { @MainActor in
                await editor.selectOPMLFile(url)
            }
        }
    }
    public static func exportOPML(_ app: ApplicationModel) {
        guard let library = app.library, let editor = app.libraryEditing else { return }
        let panel = NSSavePanel(); panel.nameFieldStringValue = "PodList.opml"
        panel.begin { result in
            guard result == .OK, let url = panel.url else { return }
            Task { @MainActor in
                let scoped = url.startAccessingSecurityScopedResource(); defer { if scoped { url.stopAccessingSecurityScopedResource() } }
                do { try OPML.generate(library.snapshot.subscriptions).write(to: url, atomically: true, encoding: .utf8); editor.notice = "Exported \(CountText.format(library.subscriptions.count, .subscription))." }
                catch { editor.error = LibraryMessages.failure(error) }
            }
        }
    }
}
#endif

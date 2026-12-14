#if os(iOS)
import SwiftUI
import PodListDomain

struct PhoneSubscriptionControls: SwiftUI.View {
    let app: ApplicationModel
    let id: String
    let editor: LibraryEditingModel
    @State private var settings = false
    @State private var mark = false
    @State private var confirmation = UnsubscribeControl()
    @Environment(\.scenePhase) private var phase
    @State private var failure: String?
    @State private var saving = false

    var body: some SwiftUI.View {
        if let library = app.library, let podcast = library.subscription(id) {
            HStack {
                if podcast.unsubscribedAt != nil {
                    Button("Subscribe") { perform { try await editor.subscribe(podcast.feedUrl) } }
                } else {
                    subscribedControls(podcast)
                }
            }
            .disabled(saving || editor.edits.busy)
            .onDisappear { confirmation.reset() }
            .onChange(of: phase) { if phase != .active { confirmation.reset() } }
            .onChange(of: podcast.unsubscribedAt) { confirmation.reset() }
            .confirmationDialog("Mark all Episodes of “\(podcast.title)” Played?", isPresented: $mark, titleVisibility: .visible) {
                Button("Mark All Played") { perform { try await editor.edit(.markSubscriptionPlayed(subscriptionId: id)) } }
                Button("Cancel", role: .cancel) {}
            }
            .alert("Podcast", isPresented: Binding(get: { failure != nil }, set: { if !$0 { failure = nil } })) {
                Button("OK", role: .cancel) {}
            } message: { Text(failure ?? "") }
            .sheet(isPresented: $settings) {
                NavigationStack {
                    PhoneSubscriptionSettings(podcast: podcast, library: library, editing: editor.edits)
                }
            }
        }
    }

    @ViewBuilder private func subscribedControls(_ podcast: Subscription) -> some SwiftUI.View {
        Button {
            guard confirmation.click() else { return }
            perform { try await editor.unsubscribe(podcast) }
        } label: {
            if confirmation.isArmed {
                Text("Unsubscribe").foregroundStyle(.red)
                    .frame(minHeight: 44).contentShape(Rectangle())
                    .background(OutsideTouch { confirmation.reset() })
            }
            else { Image(systemName: "checkmark.circle.fill").foregroundStyle(.green).accessibilityLabel("Subscribed") }
        }
        .task(id: confirmation.isArmed) {
            if confirmation.isArmed {
                do { try await Task.sleep(for: .seconds(4)) } catch { return }
                confirmation.reset()
            }
        }
        Menu("Podcast Options", systemImage: "ellipsis.circle") {
            Button("Podcast Settings", systemImage: "gearshape") { settings = true }
            let refresh = app.feedRefreshAction(.subscription(id))
            Button("Refresh Podcast", systemImage: "arrow.clockwise") { refresh?() }.disabled(refresh == nil)
            Button("Mark All Played", systemImage: "checkmark.circle") { mark = true }
            if let url = ShareLinks.podcast(page: podcast.websiteUrl ?? nil, feed: podcast.feedUrl) { ShareLink(item: url) }
        }
    }

    private func perform(_ action: @escaping @MainActor () async throws -> Void) {
        saving = true
        Task {
            defer { saving = false }
            do { try await action() } catch { failure = LibraryMessages.failure(error) }
        }
    }
}

/// Observe the start of an outside touch, including scrolls and touches in
/// other panes. Always decline the gesture so the original control handles it.
private struct OutsideTouch: UIViewRepresentable {
    let reset: () -> Void

    func makeUIView(context: Context) -> Probe {
        let probe = Probe()
        probe.isUserInteractionEnabled = false
        return probe
    }

    func updateUIView(_ probe: Probe, context: Context) { probe.reset = reset }

    final class Probe: UIView, UIGestureRecognizerDelegate {
        var reset: (() -> Void)?
        private let observer = UITapGestureRecognizer()

        override func willMove(toWindow window: UIWindow?) {
            observer.view?.removeGestureRecognizer(observer)
            super.willMove(toWindow: window)
            observer.delegate = self
            window?.addGestureRecognizer(observer)
        }

        func gestureRecognizer(_ gestureRecognizer: UIGestureRecognizer, shouldReceive touch: UITouch) -> Bool {
            if !bounds.contains(touch.location(in: self)) { reset?() }
            return false
        }
    }
}

struct PhoneRuleFields: SwiftUI.View {
    @Binding var mode: DownloadMode
    @Binding var cap: Int64?

    var body: some SwiftUI.View {
        Picker("Download", selection: $mode) {
            Text("Stream").tag(DownloadMode.never)
            Text("When Added to a Playlist").tag(DownloadMode.onEntry)
            Text("As Published").tag(DownloadMode.allNew)
        }
        if mode != .never {
            Toggle("Limit Automatic Downloads", isOn: Binding(get: { cap != nil }, set: { cap = $0 ? 5 : nil }))
            if let cap {
                Stepper("Keep at Most \(cap)", value: Binding(get: { cap }, set: { self.cap = $0 }), in: 1...Int64.max)
            }
        }
    }
}

private struct PhoneSubscriptionSettings: SwiftUI.View {
    let podcast: Subscription
    let library: LibraryModel
    let editing: PlaylistEditingModel
    @State private var draft: SubscriptionSettingsDraft
    @State private var saving = false
    @Environment(\.dismiss) private var dismiss

    init(podcast: Subscription, library: LibraryModel, editing: PlaylistEditingModel) {
        self.podcast = podcast
        self.library = library
        self.editing = editing
        _draft = State(initialValue: editing.drafts.subscriptionSettings(podcast, rule: library.downloadRule(podcast.id), deviceID: library.deviceID))
    }

    var body: some SwiftUI.View {
        Form {
            Section("On This Device") { PhoneRuleFields(mode: $draft.mode, cap: $draft.cap) }
            Section {
                let defaults = library.state.playbackSettings
                Picker("Speed", selection: $draft.overrides.speed) {
                    Text("Default (\(defaults.speed.formatted())×)").tag(Double?.none)
                    ForEach([0.5, 0.75, 1, 1.25, 1.5, 1.75, 2, 2.5, 3], id: \.self) { speed in Text("\(speed.formatted())×").tag(speed) }
                }
                amount("Skip Intro", value: $draft.overrides.skipIntro, fallback: defaults.skipIntro)
                amount("Skip Outro", value: $draft.overrides.skipOutro, fallback: defaults.skipOutro)
                Picker("Volume Boost", selection: $draft.overrides.volumeBoost) {
                    Text(defaults.volumeBoost ? "Default (On)" : "Default (Off)").tag(Bool?.none)
                    Text("On").tag(true)
                    Text("Off").tag(false)
                }
                amount("Played Threshold", value: $draft.threshold, fallback: nil)
            } header: { Text("Playback") } footer: {
                Text("Enter seconds. Clear a value to use the default. The Played threshold controls how many seconds may remain when an Episode is marked Played.")
            }
            if let error = editing.error { Text(error).foregroundStyle(.red) }
        }
        .navigationTitle(podcast.title)
        .navigationBarTitleDisplayMode(.inline)
        .onChange(of: draft.changes) { editing.drafts.stage(draft) }
        .toolbar {
            ToolbarItem(placement: .cancellationAction) { Button("Cancel", action: discard) }
            ToolbarItem(placement: .confirmationAction) { Button("Save", action: save).disabled(editing.busy) }
        }
        .disabled(saving)
        .interactiveDismissDisabled(saving)
    }

    private func amount(_ title: String, value: Binding<Double?>, fallback: Double?) -> some SwiftUI.View {
        LabeledContent(title) {
            HStack(spacing: 4) {
                TextField(fallback.map { "Default (\($0.formatted()))" } ?? "Default", value: value, format: .number)
                    .keyboardType(.decimalPad).multilineTextAlignment(.trailing)
                    .accessibilityLabel("\(title) in seconds")
                Text("sec").fixedSize().accessibilityHidden(true)
            }
        }
    }

    private func discard() { editing.drafts.remove(draft.field); dismiss() }
    private func save() {
        let changes = draft.changes
        guard !changes.isEmpty else { discard(); return }
        saving = true
        Task {
            defer { saving = false }
            if await editing.edit(changes, name: "Podcast Settings") { discard() }
        }
    }
}
#endif

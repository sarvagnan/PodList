#if os(iOS)
import SwiftUI
import PodListDomain

struct PhoneViewCount: SwiftUI.View {
    let app: ApplicationModel
    let filter: ViewFilter
    let limit: Int64?
    @State private var label = "Counting…"
    private struct Request: Equatable { let filter: ViewFilter; let limit: Int64? }
    var body: some SwiftUI.View {
        Text(label).font(.subheadline.monospacedDigit()).foregroundStyle(.primary.opacity(0.8))
            .task(id: Request(filter: filter, limit: limit)) {
                guard let database = app.database else { return }
                label = "Counting…"
                do { try await Task.sleep(for: .milliseconds(180)) } catch { return }
                await observeDraftEpisodeCount(in: database, filter: filter, limit: limit, clock: .system) { count in
                    if !Task.isCancelled { label = CountText.format(count, .matchingEpisode) }
                }
            }
    }
}

struct PhoneViewRequest: Identifiable {
    let draft: ViewEditorDraft
    let creating: Bool
    var id: String { draft.value.id }

    @MainActor static func make(editor: LibraryEditingModel, existing: PodListDomain.View?, search: String?) -> Self {
        let key = "newViewID.phone"
        let id = editor.storedDraft(key) ?? UUID().uuidString
        if existing == nil { editor.setDraft(id, field: key) }
        let value = existing ?? .init(id: id, name: "", filter: .init(text: search), sort: .publishedDesc, limit: nil)
        var draft = editor.viewDraft(for: value, in: "phone", creating: existing == nil)
        if let search { draft.edit(.mentions) { $0.filter.text = search } }
        return Self(draft: draft, creating: existing == nil)
    }
}

struct PhoneViewEditor: SwiftUI.View {
    let app: ApplicationModel
    let editor: LibraryEditingModel
    let creating: Bool
    let finished: (String?) -> Void
    @State private var draft: ViewEditorDraft
    @State private var saving = false
    @State private var error: String?
    @State private var nameProblem: String?
    @State private var rename = ""
    @State private var renaming = false
    @State private var revision = 0
    @Environment(\.locale) private var locale
    @Environment(\.dismiss) private var dismiss

    init(app: ApplicationModel, editor: LibraryEditingModel, request: PhoneViewRequest, finished: @escaping (String?) -> Void) {
        self.app = app
        self.editor = editor
        self.creating = request.creating
        self.finished = finished
        _draft = State(initialValue: request.draft)
    }

    private var value: PodListDomain.View { draft.value }
    private var dateMode: String {
        switch value.filter.published { case .lastDays: "days"; case .between: "between"; case nil: "any" }
    }

    private func field<T>(_ id: ViewEditorDraft.Field, _ key: WritableKeyPath<PodListDomain.View, T>) -> Binding<T> {
        Binding(get: { value[keyPath: key] }, set: { input in
            let before = value
            draft.edit(id) { $0[keyPath: key] = input }
            if before != value { changed() }
        })
    }

    private func number(_ id: ViewEditorDraft.Field, _ initial: String) -> Binding<String> {
        Binding(get: { draft.numbers[id] ?? initial }, set: {
            draft.setNumber($0, for: id, locale: locale)
            changed()
        })
    }

    private func changed() {
        error = nil
        validateName()
        editor.stageViewDraft(draft, in: "phone")
        revision += 1
    }

    private func validateName() {
        nameProblem = creating || draft.touched.contains(.name)
            ? ViewNames.problem(value.name, views: app.library?.state.views ?? [], excluding: value.id) : nil
    }

    private var problem: String? {
        if let nameProblem { return nameProblem }
        if dateMode == "days", let text = draft.numbers[.published],
           let issue = FormNumbers.lastDaysProblem(text, locale: locale) { return issue }
        if let text = draft.numbers[.limit], let issue = FormNumbers.countProblem(text, locale: locale) { return issue }
        for (id, title) in [(ViewEditorDraft.Field.minimumLength, "Minimum length"), (.maximumLength, "Maximum length")] {
            if let text = draft.numbers[id], let issue = FormNumbers.minutesProblem(text, label: title, locale: locale) { return issue }
        }
        return ViewEdits.problem(value)
    }

    var body: some SwiftUI.View {
        NavigationStack {
            Form {
                Section {
                    if creating {
                        TextField("View Name", text: field(.name, \.name))
                    } else {
                        Button { rename = value.name; renaming = true } label: {
                            LabeledContent("Rename", value: value.name)
                        }
                    }
                    PhoneViewCount(app: app, filter: value.filter, limit: value.limit)
                }
                Section("All conditions must match") {
                    TextField("Mentions", text: Binding(get: { value.filter.text ?? "" }, set: {
                        field(.mentions, \.filter.text).wrappedValue = $0.isEmpty ? nil : $0
                    }))
                    published
                    podcasts
                    Picker("Played", selection: field(.played, \.filter.played)) {
                        Text("Any").tag(PlayedFilter?.none)
                        Text("Unplayed").tag(PlayedFilter.unplayed)
                        Text("In Progress").tag(PlayedFilter.inProgress)
                        Text("Played").tag(PlayedFilter.played)
                    }
                    Picker("Starred", selection: field(.starred, \.filter.starred)) {
                        Text("Any").tag(Bool?.none)
                        Text("Starred").tag(true)
                        Text("Not Starred").tag(false)
                    }
                    Toggle("Not in Any Playlist", isOn: Binding(get: { value.filter.notInAnyPlaylist == true },
                        set: { field(.playlist, \.filter.notInAnyPlaylist).wrappedValue = $0 ? true : nil }))
                    length("Minimum minutes", .minimumLength, value.filter.minDuration)
                    length("Maximum minutes", .maximumLength, value.filter.maxDuration)
                }
                Section {
                    Picker("Sort", selection: field(.sort, \.sort)) {
                        Text("Newest First").tag(ViewSort.publishedDesc)
                        Text("Oldest First").tag(ViewSort.publishedAsc)
                        Text("Shortest First").tag(ViewSort.durationAsc)
                        Text("Longest First").tag(ViewSort.durationDesc)
                    }
                    LabeledContent("Episodes to Show") {
                        TextField("All", text: number(.limit, value.limit.map(String.init) ?? ""))
                            .multilineTextAlignment(.trailing).keyboardType(.numberPad)
                    }
                }
                if !creating {
                    Button("Delete View", role: .destructive) { delete() }
                }
            }
            .disabled(saving && creating)
            .scrollDismissesKeyboard(.interactively)
            .navigationTitle(creating ? "New View" : "Edit View")
            .navigationBarTitleDisplayMode(.inline)
            .safeAreaInset(edge: .bottom) {
                if let message = error ?? problem, !creating || !value.name.isEmpty || error != nil {
                    Text(message).font(.callout).foregroundStyle(.red).padding().frame(maxWidth: .infinity).background(.bar)
                }
            }
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(creating ? "Cancel" : "Close") {
                        if creating || draft.touched.isEmpty { discard() }
                        else if problem != nil || error != nil { dismiss() }
                        else { save(close: true) }
                    }.disabled(saving)
                }
                if !creating, let editing = app.editing, editing.history.undo?.name == "Edit View" {
                    ToolbarItem(placement: .confirmationAction) {
                        Button("Undo Edit View", systemImage: "arrow.uturn.backward") {
                            Task { await editing.reverse(); receive() }
                        }.disabled(saving || editing.busy || !draft.touched.isEmpty)
                    }
                }
                if creating {
                    ToolbarItem(placement: .confirmationAction) {
                        Button("Create View") { save(close: true) }.disabled(saving || problem != nil)
                    }
                }
            }
            .alert("Rename View", isPresented: $renaming) {
                TextField("View Name", text: $rename)
                Button("Cancel", role: .cancel) {}
                Button("Save") {
                    field(.name, \.name).wrappedValue = rename
                }
            }
            .onChange(of: app.library?.snapshotIdentity, initial: true) { receive(); validateName() }
            .task(id: revision) {
                guard !creating, !draft.touched.isEmpty, problem == nil else { return }
                do { try await Task.sleep(for: .milliseconds(420)) } catch { return }
                if !saving { save(close: false) }
            }
        }
        .interactiveDismissDisabled(saving || !draft.touched.isEmpty)
    }

    @ViewBuilder private var published: some SwiftUI.View {
        Picker("Published", selection: Binding(get: { dateMode }, set: { mode in
            draft.clearNumber(.published)
            field(.published, \.filter.published).wrappedValue = mode == "days" ? .lastDays(days: 7)
                : mode == "between" ? Self.range(.now, .now) : nil
        })) {
            Text("Any").tag("any")
            Text("Last Days").tag("days")
            Text("Between Dates").tag("between")
        }
        if case let .lastDays(days) = value.filter.published {
            LabeledContent("Days") {
                TextField("Days", text: number(.published, String(days))).keyboardType(.numberPad).multilineTextAlignment(.trailing)
            }
        } else if case let .between(start, end) = value.filter.published {
            let from = start.map { Date(timeIntervalSince1970: Double($0) / 1000) } ?? .now
            let through = end.map { Date(timeIntervalSince1970: Double($0) / 1000) } ?? .now
            DatePicker("From", selection: Binding(get: { from }, set: {
                field(.published, \.filter.published).wrappedValue = Self.range($0, through)
            }), displayedComponents: .date)
            DatePicker("Through", selection: Binding(get: { through }, set: {
                field(.published, \.filter.published).wrappedValue = Self.range(from, $0)
            }), displayedComponents: .date)
        }
    }

    private static func range(_ from: Date, _ through: Date) -> PublishedFilter {
        let calendar = Calendar.current
        let first = calendar.startOfDay(for: from)
        let after = calendar.date(byAdding: .day, value: 1, to: calendar.startOfDay(for: through))!
        return .between(from: Int64(first.timeIntervalSince1970 * 1000), to: Int64(after.timeIntervalSince1970 * 1000) - 1)
    }

    @ViewBuilder private var podcasts: some SwiftUI.View {
        Picker("Podcasts", selection: Binding(get: { value.filter.podcasts?.mode }, set: { mode in
            field(.podcasts, \.filter.podcasts).wrappedValue = mode.map {
                PodcastFilter(mode: $0, subscriptionIds: value.filter.podcasts?.subscriptionIds ?? [])
            }
        })) {
            Text("Any").tag(PodcastMode?.none)
            Text("Include").tag(PodcastMode.include)
            Text("Exclude").tag(PodcastMode.exclude)
        }
        if let filter = value.filter.podcasts {
            NavigationLink("Selected Podcasts (\(filter.subscriptionIds.count))") {
                List(app.library?.subscriptions ?? [], id: \.id) { sub in
                    if sub.unsubscribedAt == nil {
                        Toggle(sub.title, isOn: Binding(get: { value.filter.podcasts?.subscriptionIds.contains(sub.id) == true },
                            set: { enabled in
                                draft.edit(.podcasts) { view in
                                    view.filter.podcasts?.subscriptionIds.removeAll { $0 == sub.id }
                                    if enabled { view.filter.podcasts?.subscriptionIds.append(sub.id) }
                                }
                                changed()
                            }))
                    }
                }.navigationTitle("Podcasts")
            }
        }
    }

    private func length(_ label: String, _ id: ViewEditorDraft.Field, _ seconds: Double?) -> some SwiftUI.View {
        LabeledContent(label) {
            TextField("Any", text: number(id, seconds.map { FormNumbers.string($0 / 60, locale: locale) } ?? ""))
                .keyboardType(.decimalPad).multilineTextAlignment(.trailing)
        }
    }

    private func receive() {
        if !creating, let current = app.library?.savedView(value.id) { draft.receive(current) }
    }

    private func discard() {
        editor.discardViewDraft(value.id, in: "phone", creating: creating)
        dismiss()
    }

    private func save(close: Bool) {
        guard !saving, problem == nil else { return }
        saving = true
        let submitted = draft, stamp = revision
        Task {
            defer { saving = false }
            do {
                try await editor.saveViewDraft(submitted, creating: creating)
                if !creating && stamp != revision { revision += 1; return }
                if close {
                    discard()
                    finished(value.id)
                } else {
                    draft = ViewEditorDraft(app.library?.savedView(value.id) ?? submitted.value)
                    editor.discardViewDraft(value.id, in: "phone", creating: false)
                    error = nil
                }
            } catch { self.error = LibraryMessages.failure(error) }
        }
    }

    private func delete() {
        guard !saving, let current = app.library?.savedView(value.id) else { return }
        saving = true
        Task {
            defer { saving = false }
            do { try await editor.deleteView(current); discard(); finished(nil) }
            catch { self.error = LibraryMessages.failure(error) }
        }
    }
}
#endif

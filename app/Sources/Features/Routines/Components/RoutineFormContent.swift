import Client
import SwiftUI
import UI

/// The one New / Edit Routine form, a native grouped form as New To-do's is; the side pane holds it.
struct RoutineFormContent: View {
    @Bindable var model: RoutinesViewModel
    @FocusState private var nameFocused: Bool

    var body: some View {
        VStack(spacing: .zero) {
            Form {
                TextField(RoutinesCopy.nameColumn, text: $model.draft.name, prompt: Text(RoutinesCopy.nameColumn))
                    .labelsHidden()
                    .focused($nameFocused)
                when
                skill
                builtInTools
                ForEach(model.tools.servers) { tools(of: $0) }
                unavailableTools
                Section {
                    modelMenu
                    Picker(RoutinesCopy.notifyMe, selection: $model.draft.notify) {
                        ForEach(RoutineNotify.allCases, id: \.self) { Text(RoutinesCopy.notify($0)).tag($0) }
                    }
                }
            }
            .formStyle(.grouped)
            .scrollContentBackground(.hidden)
            HStack {
                if let failure = model.formFailure { FailureNote(failure) }
                Spacer()
                Button(model.draft.isNew ? TodosCopy.add : TodosCopy.save) { Task { await model.saveDraft() } }
                    .buttonStyle(.borderedProminent)
                    .keyboardShortcut(.defaultAction)
                    .disabled(model.draft.saved == nil || model.isSaving)
            }
            .padding(Spacing.large)
        }
        .onAppear { nameFocused = model.draft.isNew }
    }

    // MARK: When

    private var when: some View {
        Section {
            Picker(RoutinesCopy.whenColumn, selection: $model.draft.start.animation(Motion.standard)) {
                ForEach(RoutineFormDraft.Start.allCases, id: \.self) { Text(Self.title($0)).tag($0) }
            }
            switch model.draft.start {
            case .schedule:
                DayPicker(days: $model.draft.days)
                DatePicker(TodosCopy.time, selection: $model.draft.time, displayedComponents: .hourAndMinute)
            case .beforeMeeting:
                Picker(String(localized: "How long before"), selection: $model.draft.leadMinutes) {
                    ForEach(leadMinutes, id: \.self) { Text("\($0) min").tag($0) }
                }
            case .summaryReady, .byHand: EmptyView()
            }
        }
    }

    /// Rust's choices, and the saved one when chat chose another.
    private var leadMinutes: [Int] { Set(model.tools.leadMinutes + [model.draft.leadMinutes]).sorted() }

    private static func title(_ start: RoutineFormDraft.Start) -> String {
        switch start {
        case .schedule: String(localized: "On a schedule")
        case .beforeMeeting: String(localized: "Before a meeting")
        case .summaryReady: String(localized: "After a meeting")
        case .byHand: String(localized: "When you run it")
        }
    }

    // MARK: Skill

    private var skill: some View {
        Section {
            Picker(RoutinesCopy.skill, selection: $model.draft.skillId) {
                if model.draft.skillId == nil { Text("Choose…").tag(String?.none) }
                ForEach(model.skills.skills) { Text($0.name).tag(String?.some($0.id)) }
            }
            TextField(
                RoutinesCopy.alsoTold, text: $model.draft.request,
                prompt: Text("Anything else, such as: focus on one project"), axis: .vertical
            )
            .labelsHidden()
        }
    }

    // MARK: Tools

    private var builtInTools: some View {
        Section(RoutinesCopy.uses) {
            ForEach(model.tools.builtIn.filter { $0.available || model.draft.tools[$0.key] != nil }) { tool in
                Toggle(isOn: isGranted(tool.key)) {
                    Text(ToolWords.name(tool.key))
                    if tool.alwaysAsks { Text("Always asks before a change") }
                }
                .tint(Palette.accent)
            }
        }
    }

    private func tools(of server: ChatToolsMenu.Server) -> some View {
        Section(server.name) {
            ForEach(server.tools) { tool in
                Picker(tool.name, selection: $model.draft.tools[tool.key]) {
                    Text("Allow").tag(ToolGrant?.some(.allow))
                    Text("Ask me").tag(ToolGrant?.some(.ask))
                    Divider()
                    Text("Off").tag(ToolGrant?.none)
                }
            }
        }
    }

    /// Tools it was granted that are gone: turned off here, it can run again.
    @ViewBuilder private var unavailableTools: some View {
        let offered = Set(model.tools.builtIn.map(\.key) + model.tools.servers.flatMap(\.tools).map(\.key))
        let gone = model.draft.tools.keys.filter { !offered.contains($0) }.sorted()
        if !gone.isEmpty, !offered.isEmpty {
            Section(String(localized: "Not available now")) {
                ForEach(gone, id: \.self) { Toggle(ToolWords.name($0), isOn: isGranted($0)).tint(Palette.accent) }
            }
        }
    }

    private func isGranted(_ key: String) -> Binding<Bool> {
        Binding(
            get: { model.draft.tools[key] != nil },
            set: { model.draft.tools[key] = $0 ? .allow : nil })
    }

    // MARK: Model

    private var modelMenu: some View {
        let name = model.models.choice(model.draft.model)?.label
        return LabeledContent(RoutinesCopy.model) {
            ModelMenu(title: RoutinesCopy.model, value: name ?? RoutinesCopy.chatModel) {
                ModelMenuItems(
                    selection: model.draft.model, leading: [("", RoutinesCopy.chatModel)],
                    groups: model.models.menuGroups(\.value), choose: { model.draft.model = $0 })
            } label: {
                Text(name ?? (model.draft.model.isEmpty ? RoutinesCopy.chatModel : model.draft.model))
            }
            .settingsMenu()
        }
    }
}

/// The week's days as buttons, in the Mac's own order; each is on or off.
private struct DayPicker: View {
    /// 1 is Monday, 7 Sunday.
    @Binding var days: Set<Int>
    @Environment(\.calendar) private var calendar

    var body: some View {
        HStack(spacing: Spacing.xSmall) {
            ForEach(week, id: \.self) { index in
                let day = index == 0 ? 7 : index
                Toggle(isOn: isOn(day)) {
                    Text(calendar.veryShortStandaloneWeekdaySymbols[index]).frame(maxWidth: .infinity)
                }
                .toggleStyle(.button)
                .tint(Palette.accent)
                .accessibilityLabel(calendar.weekdaySymbols[index])
            }
        }
    }

    /// The weekday symbols' places (0 is Sunday), from the week's first day.
    private var week: [Int] { (0..<7).map { (calendar.firstWeekday - 1 + $0) % 7 } }

    private func isOn(_ day: Int) -> Binding<Bool> {
        Binding(get: { days.contains(day) }, set: { if $0 { days.insert(day) } else { days.remove(day) } })
    }
}

#Preview("New routine") {
    let system = PreviewSystemServices()
    RoutineFormContent(model: RoutinesViewModel(client: MockClient.demo(), loginOffer: LoginOffer(system: system)))
        .frame(width: Layout.paneWidth, height: Layout.previewWindowHeight)
}

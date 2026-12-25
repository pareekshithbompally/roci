import Client
import SwiftUI
import UI

/// The one New / Edit Routine form, a native grouped form as New To-do's is; the side pane holds it.
struct RoutineFormContent: View {
    @Bindable var model: RoutinesViewModel
    @FocusState private var nameFocused: Bool

    var body: some View {
        PaneForm(
            action: model.draft.isNew ? TodosCopy.add : TodosCopy.save,
            canSubmit: model.draft.saved != nil && !model.isSaving, failure: model.formFailure,
            onSubmit: { Task { await model.saveDraft() } }
        ) {
            TextField(RoutinesCopy.nameLabel, text: $model.draft.name, prompt: Text(RoutinesCopy.nameLabel))
                .labelsHidden()
                .focused($nameFocused)
            task
            when
            Section {
                modelMenu
                Picker(RoutinesCopy.notifyMe, selection: $model.draft.notify) {
                    ForEach(RoutineNotify.allCases, id: \.self) { Text(RoutinesCopy.notify($0)).tag($0) }
                }
                .formMenu()
            }
            uses
            unavailableTools
        }
        .onAppear { nameFocused = model.draft.isNew }
        .sheet(item: $model.skillSheet) { target in
            SkillSheet(
                model: model.skills, target: target, onOpen: { model.openCopy($0) },
                onDone: { model.closeSkill($0) }
            )
            .id(target.id)
        }
    }

    // MARK: When

    private var when: some View {
        Section {
            Picker(RoutinesCopy.whenLabel, selection: $model.draft.start.animation(Motion.standard)) {
                ForEach(RoutineFormDraft.Start.allCases, id: \.self) { Text(Self.title($0)).tag($0) }
            }
            .formMenu()
            switch model.draft.start {
            case .schedule:
                DayPicker(days: $model.draft.days)
                DatePicker(TodosCopy.time, selection: $model.draft.time, displayedComponents: .hourAndMinute)
            case .beforeMeeting:
                Picker(String(localized: "How long before"), selection: $model.draft.leadMinutes) {
                    ForEach(leadMinutes, id: \.self) { Text("\($0) min").tag($0) }
                }
                .formMenu()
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

    // MARK: What it does

    /// The user's own words, and a skill to follow; either is enough.
    private var task: some View {
        Section(RoutinesCopy.whatToDo) {
            TextField(
                RoutinesCopy.whatToDo, text: $model.draft.request,
                prompt: Text("In your words, such as: tell me what’s late"), axis: .vertical
            )
            .labelsHidden()
            LabeledContent(RoutinesCopy.skill) { skillMenu }
        }
    }

    private var skillMenu: some View {
        let chosen = model.chosenSkill
        return Menu {
            Picker(RoutinesCopy.skill, selection: $model.draft.skillId) {
                Text(RoutinesCopy.noSkill).tag(String?.none)
                ForEach(model.offeredSkills) { Text($0.name).tag(String?.some($0.id)) }
            }
            .pickerStyle(.inline)
            .labelsHidden()
            Divider()
            if let chosen { Button(RoutinesCopy.showSkill) { model.skillSheet = .open(chosen) } }
            Button(RoutinesCopy.newSkill) { model.skillSheet = .new }
        } label: {
            Text(chosen?.name ?? (model.draft.skillId == nil ? RoutinesCopy.noSkill : RoutinesCopy.none))
        }
        .settingsMenu()
    }

    // MARK: Tools

    /// Web search, Roci's own tools by family, then each connected app: a row each, however many tools it has.
    private var uses: some View {
        let own = model.tools.builtIn.filter { $0.available || model.draft.tools[$0.key] != nil }
        return Section(RoutinesCopy.uses) {
            ForEach(own.filter { ToolFamily(key: $0.key) == nil }) { granting($0.key) }
            ForEach(ToolFamily.allCases, id: \.self) { family in
                let tools = own.filter { ToolFamily(key: $0.key) == family }
                if !tools.isEmpty {
                    ToolGrantGroup(
                        name: family.name,
                        tools: tools.map {
                            .init(
                                id: $0.key, name: ToolWords.name($0.key),
                                detail: $0.alwaysAsks ? String(localized: "Always asks before a change") : nil)
                        }, canAsk: false, grants: $model.draft.tools)
                }
            }
            ForEach(model.tools.servers.filter { !$0.tools.isEmpty }) { server in
                ToolGrantGroup(
                    name: server.name,
                    tools: server.tools.map {
                        .init(id: $0.key, name: $0.name, detail: $0.writes ? ToolWords.writes : nil)
                    }, canAsk: true, grants: $model.draft.tools)
            }
        }
    }

    private func granting(_ key: String) -> some View {
        Toggle(ToolWords.name(key), isOn: $model.draft.tools.isGranted(key)).tint(Palette.accent)
    }

    /// Tools it was granted that are gone: turned off here, it can run again.
    @ViewBuilder private var unavailableTools: some View {
        let offered = Set(model.tools.builtIn.map(\.key) + model.tools.servers.flatMap(\.tools).map(\.key))
        let gone = model.draft.tools.keys.filter { !offered.contains($0) }.sorted()
        if !gone.isEmpty, !offered.isEmpty {
            Section(String(localized: "Not available now")) {
                ForEach(gone, id: \.self) { granting($0) }
            }
        }
    }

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

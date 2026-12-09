import Client
import SwiftUI
import UI

/// The one New / Edit To-do form, a native grouped form as Reminders lays it out; the ＋ corner panel holds it on a Mac.
struct TodoForm: View {
    @Binding var draft: TodoDraft
    let meetings: [(id: String, title: String)]
    let isSaving: Bool
    let onSave: () -> Void
    @FocusState private var titleFocused: Bool

    var body: some View {
        VStack(spacing: .zero) {
            Form {
                Section {
                    TextField(TodosCopy.titleField, text: $draft.text, prompt: Text(TodosCopy.titleField))
                        .labelsHidden()
                        .focused($titleFocused)
                        .onSubmit(onSave)
                }
                Section {
                    Toggle(isOn: $draft.hasDate.animation(Motion.standard)) {
                        Label(TodosCopy.date, systemImage: "calendar")
                    }
                    if draft.hasDate {
                        DatePicker(TodosCopy.date, selection: $draft.date, displayedComponents: .date)
                    }
                    Toggle(isOn: $draft.hasTime.animation(Motion.standard)) {
                        Label(TodosCopy.time, systemImage: "clock")
                    }
                    .disabled(!draft.hasDate)
                    if draft.hasDate && draft.hasTime {
                        DatePicker(TodosCopy.time, selection: $draft.date, displayedComponents: .hourAndMinute)
                    }
                }
                Section {
                    Picker(selection: $draft.meetingId) {
                        Text(TodosCopy.noMeeting).tag(String?.none)
                        if let id = draft.meetingId, !meetings.contains(where: { $0.id == id }) {
                            Text(draft.kept?.meetingTitle ?? id).tag(String?.some(id))
                        }
                        ForEach(meetings, id: \.id) { meeting in
                            Text(meeting.title).tag(String?.some(meeting.id))
                        }
                    } label: {
                        Label(TodosCopy.meeting, systemImage: "person.2")
                    }
                }
            }
            .formStyle(.grouped)
            .scrollContentBackground(.hidden)
            HStack {
                Spacer()
                Button(draft.isNew ? TodosCopy.add : TodosCopy.save, action: onSave)
                    .buttonStyle(.borderedProminent)
                    .keyboardShortcut(.defaultAction)
                    .disabled(!draft.canSave || isSaving)
            }
            .padding(Spacing.large)
        }
        .onChange(of: draft.hasDate) { _, on in if !on { draft.hasTime = false } }
        .onAppear { titleFocused = true }
    }
}

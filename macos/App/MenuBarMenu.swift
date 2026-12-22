import Client
import Features
import SwiftUI
import UI

/// The menu bar item's menu, the old tray's: Rust lays out its rows (`MenuBarModel`), this draws them as native items.
struct MenuBarMenu: View {
    let session: AppSession
    @Environment(\.openWindow) private var openWindow

    var body: some View {
        if let shell = session.shell {
            let sections = shell.menuBar.menu.sections
            ForEach(Array(sections.enumerated()), id: \.offset) { index, rows in
                if index > 0 { Divider() }
                ForEach(rows, id: \.self) { row in
                    rowView(row, shell: shell)
                }
            }
        } else {
            // The backend is starting: the window and Quit still answer.
            Button(String(localized: "Open \(session.identity.displayName)")) { open() }
            Divider()
            Button(String(localized: "Quit \(session.identity.displayName)")) { NSApp.terminate(nil) }
                .keyboardShortcut("q")
        }
    }

    @ViewBuilder private func rowView(_ row: MenuBarRow, shell: ShellViewModel) -> some View {
        if row.children.isEmpty {
            itemView(row.item, shell: shell)
        } else {
            Menu {
                ForEach(row.children, id: \.self) { child in
                    if child.managesChoices { Divider() }
                    itemView(child, shell: shell)
                }
            } label: {
                label(row.item, shell: shell)
            }
        }
    }

    @ViewBuilder private func itemView(_ item: MenuBarEntry, shell: ShellViewModel) -> some View {
        if case .upcomingMeeting(let meeting) = item {
            meetingCard(meeting, item: item, shell: shell)
        } else if item == .updates {
            CheckForUpdatesButton(updates: session.updates)
        } else if item.isChecked {
            Toggle(isOn: .constant(true)) { label(item, shell: shell) }
        } else {
            Button {
                perform(item, shell: shell)
            } label: {
                label(item, shell: shell)
            }
            .keyboardShortcut(item.shortcut)
            .disabled(item.isInert)
        }
    }

    /// A meeting as a native menu card, its symbol, title and details line, opening what it can be recorded with.
    private func meetingCard(_ meeting: MenuBarMeeting, item: MenuBarEntry, shell: ShellViewModel) -> some View {
        Menu {
            if meeting.isJoinable {
                Button(CalendarCopy.joinAndRecord) { record(meeting, join: true, shell: shell) }
            }
            Button(CalendarCopy.record) { record(meeting, join: false, shell: shell) }
        } label: {
            Label {
                Text(meeting.title)
                if let details = item.details(now: shell.menuBar.now) { Text(details) }
            } icon: {
                Image(systemName: meeting.isJoinable ? "video" : "calendar")
            }
        }
    }

    /// Records a meeting from the menu, as its reminder's buttons do.
    private func record(_ meeting: MenuBarMeeting, join: Bool, shell: ShellViewModel) {
        Task { await shell.client.recordNextMeeting(occurrence: meeting.occurrence, join: join) }
    }

    @ViewBuilder private func label(_ item: MenuBarEntry, shell: ShellViewModel) -> some View {
        let clock = shell.recordingClock.map { ClockText.format($0.elapsed(at: shell.menuBar.now)) }
        let title = item.title(appName: session.identity.displayName, clock: clock)
        if let dot = item.dot {
            Label {
                Text(title)
            } icon: {
                Image(nsImage: StatusItemIcon.dot(dot))
            }
            .labelStyle(.titleAndIcon)
        } else if let systemImage = item.systemImage {
            MenuOption(title, systemImage: systemImage)
        } else {
            Text(title)
        }
    }

    /// What picking an item does, through the commands the app already has.
    private func perform(_ item: MenuBarEntry, shell: ShellViewModel) {
        switch item {
        case .recordMeeting, .stopRecording: session.run(.toggleRecording)
        case .pauseRecording, .resumeRecording: Task { await shell.togglePause() }
        case .startDictation, .stopDictation: session.run(.dictateAnywhere)
        case .activity(let item):
            open()
            if item.actions.contains(.open) { Task { await shell.run(.open, on: item) } }
        case .agent, .manageAgents, .mcpServer:
            open()
            shell.openSettings(.integrations)
        case .speechChoice(let model, _, _):
            Task { try? await shell.client.updateDefaultModels(.setTranscriptionModel(model)) }
        case .manageModels, .speechModel:
            open()
            shell.openSettings(.providers)
        case .newChat:
            open()
            session.run(.newChat)
        case .search:
            open()
            session.run(.search)
        case .recentMeeting(let id, _):
            // The full transcript as Markdown, as the meeting page's Copy Transcript gives it.
            Task {
                if let text = try? await shell.client.exportMeeting(id: id, format: .markdown, part: .transcript) {
                    Clipboard.copy(text)
                }
            }
        case .recentDictation(_, _, let text): Clipboard.copy(text)
        case .open, .upcomingMeetings, .upcomingMeeting, .recentMeetings, .recentDictations:
            open()
        case .settings:
            open()
            session.run(.openSettings)
        case .quit: NSApp.terminate(nil)
        case .noSpeechModels, .updates: break
        }
    }

    /// Brings the window forward, opening it again when it was closed.
    private func open() {
        if AppSession.mainWindow != nil {
            session.showWindow()
        } else {
            openWindow(id: MacApp.mainWindow)
            NSApp.activate()
        }
    }
}

#if os(macOS)
    import Client
    import Foundation
    import SwiftUI
    import UI

    /// How the menu bar's items read: their words, keys and marks; Rust decides which show and in what order.
    extension MenuBarEntry {
        /// Its words; `clock` is the running recording's time ("12:04") for Stop.
        public func title(appName: String, clock: String? = nil) -> String {
            switch self {
            case .recordMeeting: String(localized: "Record Meeting")
            case .pauseRecording: String(localized: "Pause")
            case .resumeRecording: String(localized: "Resume")
            case .stopRecording(let paused):
                Self.joined(
                    String(localized: "Stop Recording"),
                    clock.map { paused ? String(localized: "\($0) (paused)") : $0 })
            case .startDictation: String(localized: "Start Dictation")
            case .stopDictation: String(localized: "Stop Dictation")
            case .upcomingMeetings: String(localized: "Upcoming Meetings")
            case .upcomingMeeting(let meeting): meeting.title
            case .activity(let item): Self.joined(item.name, item.fraction.map { $0.formatted(.percent) })
            case .mcpServer: String(localized: "MCP Server")
            case .agent(_, let title): title
            case .manageAgents: String(localized: "Manage Agents…")
            case .speechModel: String(localized: "Speech Model")
            case .speechChoice(_, let name, _): name
            case .noSpeechModels: String(localized: "No downloaded models")
            case .manageModels: String(localized: "Manage Models…")
            case .newChat: String(localized: "New Chat")
            case .search: String(localized: "Search")
            case .recentMeetings: String(localized: "Recent Meetings")
            case .recentMeeting(_, let title): title
            case .recentDictations: String(localized: "Recent Dictations")
            case .recentDictation(_, let title, _): title
            case .open: String(localized: "Open \(appName)")
            case .settings: String(localized: "Settings…")
            case .updates: String(localized: "Check for Updates…")
            case .quit: String(localized: "Quit \(appName)")
            }
        }

        /// A meeting's second line: its time (its day too, past today), how soon, its call and who's invited.
        public func details(now: Date) -> String? {
            guard case .upcomingMeeting(let meeting) = self else { return nil }
            let today = Calendar.current.isDateInToday(meeting.start)
            let span = Date.IntervalFormatStyle(date: today ? .omitted : .abbreviated, time: .shortened)
                .format(meeting.start..<meeting.end)
            let soon =
                meeting.start <= now
                ? String(localized: "now")
                : meeting.start.formatted(.relative(presentation: .named, unitsStyle: .abbreviated))
            let people =
                meeting.attendees > 0
                ? String(AttributedString(localized: "^[\(meeting.attendees) person](inflect: true)").characters) : nil
            return [span, soon, meeting.provider, people].compactMap(\.self).joined(separator: MenuOption.factSeparator)
        }

        /// The key it answers to, from the app's one list of shortcuts (Quit's is the system's).
        public var shortcut: KeyboardShortcut? {
            switch self {
            case .recordMeeting, .stopRecording: AppShortcut.toggleRecording.keyboardShortcut
            case .startDictation, .stopDictation: AppShortcut.dictateAnywhere.keyboardShortcut
            case .newChat: AppShortcut.newChat.keyboardShortcut
            case .search: AppShortcut.search.keyboardShortcut
            case .settings: AppShortcut.openSettings.keyboardShortcut
            case .quit: KeyboardShortcut("q")
            default: nil
            }
        }

        /// The MCP server's status dot, as the old tray drew it.
        public var dot: StatusDot? {
            guard case .mcpServer(let level) = self else { return nil }
            return switch level {
            case .available: .on
            case .starting: .starting
            case .unavailable: .off
            }
        }

        /// A copy mark before it: picking a recent meeting or dictation copies its text.
        public var systemImage: String? {
            switch self {
            case .recentMeeting, .recentDictation: CopyButton.symbol
            default: nil
            }
        }

        /// It opens where a submenu's choices are managed, so a divider sets it apart from them.
        public var managesChoices: Bool { self == .manageAgents || self == .manageModels }

        /// It shows a fact and does nothing when picked.
        public var isInert: Bool {
            switch self {
            case .noSpeechModels: true
            case .speechChoice(_, _, let selected): selected
            default: false
            }
        }

        /// A checkmark before it: the selected speech model.
        public var isChecked: Bool {
            if case .speechChoice(_, _, true) = self { return true }
            return false
        }

        private static func joined(_ head: String, _ tail: String?) -> String {
            tail.map { head + MenuOption.factSeparator + $0 } ?? head
        }
    }
#endif

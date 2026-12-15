import Foundation

/// The app's MCP server at a glance (the menu bar's dot).
public enum HostLevel: Sendable, Hashable {
    case unavailable, starting, available
}

/// One menu bar item: what it is and the data it shows (Rust lays the menu out; the app words it).
public enum MenuBarEntry: Sendable, Hashable {
    case recordMeeting
    case pauseRecording
    case resumeRecording
    case stopRecording(paused: Bool)
    case startDictation
    case stopDictation
    /// Upcoming Meetings, opening the soonest meetings.
    case upcomingMeetings
    /// A meeting that hasn't ended, opening Join & Record (when joinable) and Record.
    case upcomingMeeting(MenuBarMeeting)
    case activity(ActivityItem)
    case mcpServer(HostLevel)
    case agent(name: String, title: String)
    case manageAgents
    /// Speech Model, opening the downloaded choices, the selected one checked.
    case speechModel
    case speechChoice(model: ModelRef, name: String, selected: Bool)
    case noSpeechModels
    case manageModels
    case newChat
    case search
    case recentMeetings
    /// A recent meeting; picking it copies its full transcript.
    case recentMeeting(id: String, title: String)
    case recentDictations
    /// A recent dictation by its opening words; picking it copies `text`.
    case recentDictation(id: String, title: String, text: String)
    case open
    case settings
    case updates
    case quit
}

/// A menu row, with the items its submenu opens.
public struct MenuBarRow: Sendable, Hashable {
    public var item: MenuBarEntry
    public var children: [MenuBarEntry]

    public init(item: MenuBarEntry, children: [MenuBarEntry] = []) {
        self.item = item
        self.children = children
    }
}

/// The menu bar item's menu, top to bottom: sections divided where they meet.
public struct MenuBarModel: Sendable, Hashable {
    public var sections: [[MenuBarRow]]

    public init(sections: [[MenuBarRow]] = []) {
        self.sections = sections
    }
}

import Bindings
import Client
import Foundation

extension MenuBarModel {
    init(_ value: Bindings.MenuModel) {
        self.init(sections: value.sections.map { $0.rows.map(MenuBarRow.init) })
    }
}

extension MenuBarRow {
    init(_ value: Bindings.MenuRow) {
        self.init(item: MenuBarEntry(value.item), children: value.children.map(MenuBarEntry.init))
    }
}

extension HostLevel {
    init(_ value: Bindings.HostLevel) {
        switch value {
        case .unavailable: self = .unavailable
        case .starting: self = .starting
        case .available: self = .available
        }
    }
}

extension MenuBarEntry {
    init(_ value: Bindings.MenuItem) {
        switch value {
        case .recordMeeting: self = .recordMeeting
        case .pauseRecording: self = .pauseRecording
        case .resumeRecording: self = .resumeRecording
        case .stopRecording(let paused): self = .stopRecording(paused: paused)
        case .startDictation: self = .startDictation
        case .stopDictation: self = .stopDictation
        case .upcomingMeetings: self = .upcomingMeetings
        case .upcomingMeeting(let occurrence, let title, let startAt, let endAt, let provider, let attendees):
            self = .upcomingMeeting(
                MenuBarMeeting(
                    occurrence: occurrence, title: title, start: Date(unixMs: startAt), end: Date(unixMs: endAt),
                    provider: provider, attendees: Int(attendees)))
        case .activity(let item): self = .activity(ActivityItem(item))
        case .mcpServer(let level): self = .mcpServer(HostLevel(level))
        case .agent(let name, let title): self = .agent(name: name, title: title)
        case .manageAgents: self = .manageAgents
        case .speechModel: self = .speechModel
        case .speechChoice(let model, let name, let selected):
            self = .speechChoice(model: ModelRef(model), name: name, selected: selected)
        case .noSpeechModels: self = .noSpeechModels
        case .manageModels: self = .manageModels
        case .newChat: self = .newChat
        case .search: self = .search
        case .recentMeetings: self = .recentMeetings
        case .recentMeeting(let id, let title): self = .recentMeeting(id: id, title: title)
        case .recentDictations: self = .recentDictations
        case .recentDictation(let id, let title, let text): self = .recentDictation(id: id, title: title, text: text)
        case .open: self = .open
        case .settings: self = .settings
        case .updates: self = .updates
        case .quit: self = .quit
        }
    }
}

/// Agenda's tabs, in order: one screen's views, as a meeting's and the Gallery's are.
public enum AgendaTab: Hashable, Sendable, CaseIterable {
    /// What needs the user, the next meeting, the week and who owes them.
    case overview
    case todos
    case calendar
    /// Everyone and everything the meetings mention.
    case people
}

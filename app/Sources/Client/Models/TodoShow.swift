import Foundation

/// Which to-dos a list shows (the To-dos screen's Show menu).
public enum TodoShow: Sendable, Hashable, CaseIterable {
    case all
    case open
    case today
    case overdue
    case completed
}

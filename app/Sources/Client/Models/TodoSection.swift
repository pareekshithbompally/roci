import Foundation

/// Where a to-do sits in a list, as Rust places it: open ones by when they are due, then the done ones (in this order).
public enum TodoSection: Sendable, Hashable, CaseIterable {
    case overdue
    case today
    case upcoming
    case noDate
    case completed
}

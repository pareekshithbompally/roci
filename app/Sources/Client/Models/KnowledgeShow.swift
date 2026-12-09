import Foundation

/// Which kept files Knowledge shows: every one, documents only, or saved notes only.
public enum KnowledgeShow: Sendable, Hashable, CaseIterable {
    case all
    case documents
    case notes

    /// Whether `file` is one this picks.
    public func picks(_ file: KnowledgeFile) -> Bool {
        switch self {
        case .all: true
        case .documents: !file.isNote
        case .notes: file.isNote
        }
    }
}

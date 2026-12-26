import Bindings
import Client
import Foundation

extension ReferenceGroup {
    init(_ v: Bindings.ReferenceGroup) {
        self =
            switch v {
            case .recent: .recent
            case .skills: .skills
            case .tools: .tools
            case .meetings: .meetings
            case .people: .people
            case .files: .files
            case .chats: .chats
            }
    }

    var bindings: Bindings.ReferenceGroup {
        switch self {
        case .recent: .recent
        case .skills: .skills
        case .tools: .tools
        case .meetings: .meetings
        case .people: .people
        case .files: .files
        case .chats: .chats
        }
    }
}

extension ReferenceState {
    init(_ v: Bindings.ReferenceState) {
        self =
            switch v {
            case .ready: .ready
            case .offInTools: .offInTools
            case .needsImageModel: .needsImageModel
            case .memoryOff: .memoryOff
            case .notConnected: .notConnected
            case .modelTakesNoTools: .modelTakesNoTools
            case .modelHasNoWebSearch: .modelHasNoWebSearch
            }
    }
}

extension ReferenceRow {
    init(_ v: Bindings.ReferenceRow) {
        self.init(
            Reference(v.reference), detail: v.detail, labelRanges: v.labelRanges.map(TextRange.init),
            at: v.at.map(Date.init(unixMs:)), isLive: v.isLive, state: ReferenceState(v.state))
    }
}

extension ReferencePage {
    init(_ v: Bindings.ReferencePage) {
        self.init(
            sections: v.sections.map { Section(ReferenceGroup($0.group), rows: $0.rows.map(ReferenceRow.init)) },
            hasMore: v.hasMore)
    }
}

import Bindings
import Client
import Foundation

extension MeetingStep {
    init(_ value: Bindings.MeetingStep) {
        switch value {
        case .transcribe: self = .transcribe
        case .summarize: self = .summarize
        }
    }

    var bindings: Bindings.MeetingStep {
        switch self {
        case .transcribe: .transcribe
        case .summarize: .summarize
        }
    }
}

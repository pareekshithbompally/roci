import Bindings
import Foundation

extension MeetingStep {
    init(_ value: Bindings.MeetingStep) {
        switch value {
        case .transcribe: self = .transcribe
        case .summarize: self = .summarize
        }
    }
}

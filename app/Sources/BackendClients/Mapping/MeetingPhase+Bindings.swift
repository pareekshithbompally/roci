import Bindings
import Client
import Foundation

extension MeetingPhase {
    init(_ value: Bindings.MeetingPhase) {
        switch value {
        case .recording: self = .recording
        case .captured: self = .captured
        case .transcribing: self = .transcribing
        case .transcribed: self = .transcribed
        case .summarizing: self = .summarizing
        case .ready: self = .ready
        case .failed(let step, let error, let needsSetup):
            self = .failed(step: FailedStep(step), error: error, needsSetup: needsSetup)
        }
    }
}

import Bindings
import Client
import Foundation

extension FailedStep {
    init(_ value: Bindings.FailedStep) {
        switch value {
        case .record: self = .record
        case .transcribe: self = .transcribe
        case .summarize: self = .summarize
        }
    }
}

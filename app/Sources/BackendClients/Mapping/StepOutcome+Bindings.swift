import Bindings
import Client

extension StepOutcome {
    init(_ value: Bindings.StepOutcome) {
        switch value {
        case .done: self = .done
        case .refused: self = .refused
        case .cancelled: self = .cancelled
        case .failed(let error): self = .failed(error)
        }
    }
}

import Bindings
import Client

extension StopReason {
    init(_ value: Bindings.StopReason) {
        switch value {
        case .silence(let minutes): self = .silence(minutes: Int(minutes))
        }
    }
}

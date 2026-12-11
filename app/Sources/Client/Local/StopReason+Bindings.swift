import Bindings

extension StopReason {
    init(_ value: Bindings.StopReason) {
        switch value {
        case .silence(let minutes): self = .silence(minutes: Int(minutes))
        }
    }
}

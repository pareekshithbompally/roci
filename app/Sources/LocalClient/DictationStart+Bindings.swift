import Bindings
import Client

extension DictationStart {
    init(_ value: Bindings.DictationStart) {
        switch value {
        case .started(let id): self = .started(id: id)
        case .missingPermission(let kind, let state):
            self = .missingPermission(kind: PermissionKind(kind), state: PermissionState(state))
        }
    }
}

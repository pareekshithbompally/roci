import Bindings
import Client
import Foundation

extension SourceStatus {
    init(_ value: Bindings.SourceStatus) {
        self.init(
            ownerId: value.ownerId,
            state: SourceState(value.state),
            error: value.error
        )
    }
}

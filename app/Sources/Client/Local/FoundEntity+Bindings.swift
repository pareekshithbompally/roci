import Bindings
import Foundation

extension FoundEntity {
    init(_ value: Bindings.FoundEntity) {
        self.init(
            entity: Entity(value.entity),
            prominent: value.prominent
        )
    }
}

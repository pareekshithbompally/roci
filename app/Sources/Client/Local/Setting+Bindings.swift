import Bindings
import Foundation

extension Setting {
    init(_ value: Bindings.SettingsEntry) {
        self.init(
            key: value.key,
            value: value.value
        )
    }
}

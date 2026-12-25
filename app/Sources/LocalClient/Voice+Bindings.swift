import Bindings
import Client
import Foundation

extension Voice {
    init(_ value: Bindings.VoiceInfo) {
        self.init(
            id: value.id,
            name: value.name,
            detail: value.detail
        )
    }
}

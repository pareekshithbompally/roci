import Bindings
import Client
import Foundation

extension AppleSpeechStatus {
    init(_ value: Bindings.AppleSpeechStatus) {
        self.init(
            available: value.available,
            authorization: value.authorization,
            installed: value.installed,
            languages: value.languages
        )
    }

    var bindings: Bindings.AppleSpeechStatus {
        Bindings.AppleSpeechStatus(
            available: available,
            authorization: authorization,
            installed: installed,
            languages: languages
        )
    }
}

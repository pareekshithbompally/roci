import Bindings
import Client

extension MeetingSource {
    init(_ value: Bindings.MeetingSource) {
        switch value {
        case .system: self = .system
        case .microphone: self = .microphone
        }
    }
}

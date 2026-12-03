import Bindings

extension Speaker {
    init(_ value: Bindings.MeetingSource) {
        switch value {
        case .system: self = .system
        case .microphone: self = .microphone
        }
    }

    var bindings: Bindings.MeetingSource {
        switch self {
        case .system: .system
        case .microphone: .microphone
        }
    }
}

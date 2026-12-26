import Bindings
import Client

extension ModelJob {
    init(_ value: Bindings.ModelJob) {
        switch value {
        case .chat: self = .chat
        case .transcribe: self = .transcribe
        case .speak: self = .speak
        case .image: self = .image
        case .embed: self = .embed
        }
    }

    var bindings: Bindings.ModelJob {
        switch self {
        case .chat: .chat
        case .transcribe: .transcribe
        case .speak: .speak
        case .image: .image
        case .embed: .embed
        }
    }
}

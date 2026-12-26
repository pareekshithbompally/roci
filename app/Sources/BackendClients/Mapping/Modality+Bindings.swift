import Bindings
import Client

extension Modality {
    init(_ value: Bindings.Modality) {
        switch value {
        case .text: self = .text
        case .audio: self = .audio
        case .image: self = .image
        case .video: self = .video
        case .pdf: self = .pdf
        case .vector: self = .vector
        }
    }

    var bindings: Bindings.Modality {
        switch self {
        case .text: .text
        case .audio: .audio
        case .image: .image
        case .video: .video
        case .pdf: .pdf
        case .vector: .vector
        }
    }
}

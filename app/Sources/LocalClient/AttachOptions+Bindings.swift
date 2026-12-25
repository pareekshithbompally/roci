import Bindings
import Client
import Foundation

extension AttachOptions {
    init(_ value: Bindings.AttachOptions) {
        self.init(
            items: value.kinds.map { Item(kind: Kind($0.kind), extensions: $0.extensions) }, canLookUp: value.canLookUp,
            takesImages: value.takesImages, maxFiles: Int(value.maxFiles),
            importAudio: value.importAudio + WAVConverter.convertibleExtensions,
            importTranscript: value.importTranscript)
    }
}

extension AttachOptions.Kind {
    init(_ value: Bindings.AttachmentKind) {
        switch value {
        case .images: self = .images
        case .pdfs: self = .pdfs
        case .textFiles: self = .textFiles
        case .audio: self = .audio
        case .video: self = .video
        }
    }
}

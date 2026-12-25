import Bindings
import Client
import Foundation

extension GalleryKind {
    init(_ value: Bindings.GalleryKind) {
        switch value {
        case .image: self = .image
        case .audio: self = .audio
        case .artifact: self = .artifact
        }
    }

    var bindings: Bindings.GalleryKind {
        switch self {
        case .image: .image
        case .audio: .audio
        case .artifact: .artifact
        }
    }
}

extension GalleryItem {
    init(_ value: Bindings.GalleryItem) {
        self.init(
            id: value.id,
            kind: GalleryKind(value.kind),
            path: value.path,
            previewPath: value.previewPath,
            chatId: value.chatId,
            durationSeconds: value.durationSeconds,
            createdAt: Date(unixMs: value.createdAt),
            image: value.image.map {
                ImageFacts(prompt: $0.prompt, provider: $0.provider, model: $0.model, aspectRatio: $0.aspectRatio)
            },
            model: value.model.map(ModelCredit.init),
            text: value.text,
            voice: value.voice,
            marks: value.marks.map(SpeechMark.init),
            chatTitle: value.chatTitle,
            title: value.title,
            tags: value.tags
        )
    }
}

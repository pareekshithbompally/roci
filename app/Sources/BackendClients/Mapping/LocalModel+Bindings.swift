import Bindings
import Client
import Foundation

extension LocalModel {
    init(_ value: Bindings.LocalModelInfo) {
        self.init(
            id: value.id,
            name: value.name,
            repository: value.repository,
            pageUrl: URL(string: value.pageUrl),
            maker: value.maker,
            kind: LocalModelKind(value.kind),
            streams: value.streams,
            languages: value.languages,
            detectsLanguage: value.detectsLanguage,
            bytes: Int(value.bytes),
            installed: value.installed,
            downloading: value.downloading,
            partial: value.partial,
            contextTokens: value.contextTokens.map { Int($0) },
            tools: value.tools,
            vision: value.vision,
            quant: value.quant,
            drafts: value.drafts
        )
    }
}

extension LocalModelKind {
    init(_ value: Bindings.LocalModelKind) {
        switch value {
        case .speech: self = .speech
        case .voice: self = .voice
        case .embedding: self = .embedding
        case .reranker: self = .reranker
        case .chat: self = .chat
        }
    }
}

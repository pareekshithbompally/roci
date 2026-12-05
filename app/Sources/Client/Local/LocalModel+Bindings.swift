import Bindings
import Foundation

extension LocalModel {
    init(_ value: Bindings.LocalModelInfo) {
        self.init(
            id: value.id,
            name: value.name,
            repository: value.repository,
            pageUrl: URL(string: value.pageUrl),
            maker: value.maker,
            kind: value.kind,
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

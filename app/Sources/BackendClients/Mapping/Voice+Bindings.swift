import Bindings
import Client
import Foundation

extension Voice {
    init(_ value: Bindings.VoiceInfo) {
        self.init(
            id: value.id, name: value.name, detail: value.detail, languages: value.languages,
            origin: VoiceOrigin(value.origin))
    }
}

extension VoiceOrigin {
    init(_ value: Bindings.VoiceOrigin) {
        switch value {
        case .listed: self = .listed
        case .own: self = .own
        case .typed: self = .typed
        }
    }
}

extension VoiceSource {
    init(_ value: Bindings.VoiceSource) {
        switch value {
        case .device: self = .device
        case .builtIn: self = .builtIn
        case .company(let fetchedAt): self = .company(fetchedAt: fetchedAt.map { Date(unixMs: $0) })
        }
    }
}

extension VoiceList {
    init(_ value: Bindings.VoiceList) {
        self.init(
            voices: value.voices.map(Voice.init), source: VoiceSource(value.source), gone: value.gone.map(Voice.init))
    }
}

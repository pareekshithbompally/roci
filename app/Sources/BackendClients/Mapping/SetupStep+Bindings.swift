import Bindings
import Client
import Foundation

extension SetupStep {
    init(_ value: Bindings.SetupStep) {
        switch value {
        case .addApiKey(let provider, let title): self = .addApiKey(provider: provider, title: title)
        case .download(let model, let bytes): self = .download(model: model, bytes: Int(bytes))
        case .allowSpeechRecognition: self = .allowSpeechRecognition
        case .downloadSpeechLanguage: self = .downloadSpeechLanguage
        case .openHex: self = .openHex
        case .downloadInHex: self = .downloadInHex
        case .unavailable: self = .unavailable
        }
    }
}

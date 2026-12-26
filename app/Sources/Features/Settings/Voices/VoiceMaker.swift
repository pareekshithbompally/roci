import Client
import Foundation

/// Who a group of voices comes from: this Mac, a model downloaded to it, or a company; with the models that speak them.
struct VoiceMaker: Identifiable, Hashable {
    struct Model: Hashable {
        let engine: ReadAloudEngine
        let label: String
    }

    let id: String
    let title: String
    let models: [Model]
    /// Its voices are made on this Mac, by a model that was downloaded.
    var isDownloaded = false
    /// A company's logo tile, by its provider; nil for this Mac's voices.
    var logo: String?

    static let mac = VoiceMaker(
        id: "macos", title: String(localized: "macOS voices"),
        models: [Model(engine: .systemVoices, label: String(localized: "macOS voices"))])

    /// The engine shown first: the one in use when it is among these, else the first.
    func pickEngine(inUse: ReadAloudEngine) -> ReadAloudEngine? {
        models.contains { $0.engine == inUse } ? inUse : models.first?.engine
    }
}

/// A company whose voices need an API key first.
struct KeylessVoiceMaker: Identifiable, Hashable {
    let id: String
    let title: String
    var logo: String { BrandLogo.provider(id) }
}

/// The makers of the voices to choose from, out of the models that can speak.
struct VoiceMakers: Equatable {
    /// macOS, then each downloaded model.
    let onMac: [VoiceMaker]
    let downloads: [ModelChoice]
    let companies: [VoiceMaker]
    let keyless: [KeylessVoiceMaker]

    init(choices: ModelChoices, sets: [DefaultSetRow]) {
        let local = choices.groups.filter { $0.provider == BrandLogo.onDeviceProvider }
        let cloud = choices.groups.filter { $0.provider != BrandLogo.onDeviceProvider }
        onMac =
            [.mac]
            + local.flatMap(\.choices).map {
                VoiceMaker(id: $0.value, title: $0.label, models: [Self.model($0)], isDownloaded: true)
            }
        downloads = local.flatMap(\.needsSetup)
        companies = cloud.filter { !$0.choices.isEmpty }.map {
            VoiceMaker(
                id: $0.provider, title: $0.title, models: $0.choices.map(Self.model),
                logo: BrandLogo.provider($0.provider))
        }
        // One with a model saved but no key, then those whose default set speaks.
        let waiting =
            cloud.filter(\.choices.isEmpty).map { KeylessVoiceMaker(id: $0.provider, title: $0.title) }
            + sets.filter { $0.needsKey && $0.readAloud != nil }
            .map { KeylessVoiceMaker(id: $0.provider, title: $0.title) }
        keyless = waiting.enumerated().filter { index, maker in
            !waiting[..<index].contains { $0.id == maker.id }
        }.map(\.element)
    }

    var all: [VoiceMaker] { onMac + companies }

    /// The maker whose model is `engine`.
    func find(_ engine: ReadAloudEngine) -> VoiceMaker? {
        all.first { $0.models.contains { $0.engine == engine } }
    }

    private static func model(_ choice: ModelChoice) -> VoiceMaker.Model {
        VoiceMaker.Model(engine: .model(id: choice.value), label: choice.label)
    }
}

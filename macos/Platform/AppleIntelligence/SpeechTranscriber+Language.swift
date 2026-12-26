import Foundation
import Speech

/// Apple's transcriber for a language, for the Mac app and the iPhone's keyboard.
extension SpeechTranscriber {
    /// `reporting: [.volatileResults]` also reports the words still being revised (live streams). Nil: a language it lacks.
    static func find(language: String, reporting: Set<ReportingOption> = []) async -> SpeechTranscriber? {
        guard let locale = await supportedLocale(equivalentTo: Locale(identifier: language)) else { return nil }
        return SpeechTranscriber(
            locale: locale, transcriptionOptions: [], reportingOptions: reporting, attributeOptions: [.audioTimeRange])
    }

    var isInstalled: Bool {
        get async { await AssetInventory.status(forModules: [self]) == .installed }
    }

    /// Downloads its model, unless it is here.
    func install() async throws {
        await makeRoom()
        try await AssetInventory.assetInstallationRequest(supporting: [self])?.downloadAndInstall()
    }

    /// Apple keeps only so many languages for an app: when there is no room, the others go for this one.
    private func makeRoom() async {
        let wanted = Set(selectedLocales.map { $0.identifier(.bcp47) })
        let others = await AssetInventory.reservedLocales.filter { !wanted.contains($0.identifier(.bcp47)) }
        let excess = others.count + wanted.count - AssetInventory.maximumReservedLocales
        for locale in others.prefix(max(excess, 0)) { await AssetInventory.release(reservedLocale: locale) }
    }
}

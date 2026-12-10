import Client
import Foundation
import Observation

/// Settings › General: tool activity, model icons, capture source, when recordings are transcribed, imports. Rust owns
/// each value and its default; every change is one typed `GeneralChange`.
@Observable @MainActor
public final class GeneralSettingsViewModel {
    public typealias Transcribe = Client.Transcribe

    public private(set) var settings = GeneralSettings()
    /// The last failed save, shown under the pane's header.
    public let saving = SaveTracker()

    private let client: any BackendClient

    public init(client: any BackendClient) {
        self.client = client
    }

    public var showToolActivity: Bool { !settings.hideToolCalls }
    public var showModelIcons: Bool { settings.showModelAvatars }
    public var captureSource: CaptureSource { settings.captureSource }
    public var transcribe: Transcribe { settings.transcribe }
    /// Imports processed at once (1 is one at a time).
    public var importsAtOnce: Int { settings.importsAtOnce }
    public var maxImportsAtOnce: Int { settings.maxImportsAtOnce }
    public var refineSearch: Bool { settings.refineSearch }

    public func load() async {
        await saving.load { settings = try await client.getGeneral() }
    }

    public func setShowToolActivity(_ on: Bool) async {
        settings.hideToolCalls = !on
        await save(.setHideToolCalls(!on))
    }

    public func setShowModelIcons(_ on: Bool) async {
        settings.showModelAvatars = on
        await save(.setShowModelAvatars(on))
    }

    public func setCaptureSource(_ source: CaptureSource) async {
        settings.captureSource = source
        await save(.setCaptureSource(source))
    }

    public func setTranscribe(_ when: Transcribe) async {
        settings.transcribe = when
        await save(.setTranscribe(when))
    }

    public func setImportsAtOnce(_ count: Int) async {
        settings.importsAtOnce = count
        await save(.setImportsAtOnce(count))
    }

    /// Shows the first-run setup again (the window opens it as the setting changes).
    public func runSetupAgain() async {
        settings.onboarded = false
        await save(.setOnboarded(false))
    }

    public func setRefineSearch(_ on: Bool) async {
        settings.refineSearch = on
        await save(.setRefineSearch(on))
    }

    /// A failed save shows its failure and puts the saved values back (the control never shows what wasn't saved).
    private func save(_ change: GeneralChange) async {
        if !(await saving.run { try await client.updateGeneral(change) }) {
            if let saved = try? await client.getGeneral() { settings = saved }
        }
    }
}

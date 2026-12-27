import Client
import Foundation
import Observation

/// Settings › General: tool activity, model icons, recording, transcription, imports, routines' limits; Rust owns each value and default.
@Observable @MainActor
public final class GeneralSettingsViewModel {
    public typealias Transcribe = Client.Transcribe

    public private(set) var settings = GeneralSettings()
    public private(set) var routines = RoutineSettings()
    public private(set) var opensAtLogin = false
    /// The last failed save, shown under the pane's header.
    public let saving = SaveTracker()

    private let client: any BackendClient
    private let system: any SystemServices

    public init(client: any BackendClient, system: any SystemServices) {
        self.client = client
        self.system = system
    }

    public var showToolActivity: Bool { !settings.hideToolCalls }
    public var showModelIcons: Bool { settings.showModelAvatars }
    public var showStartCards: Bool { !settings.hideStartCards }
    public var captureSource: CaptureSource { settings.captureSource }
    public var transcribe: Transcribe { settings.transcribe }
    /// Imports processed at once (1 is one at a time).
    public var importsAtOnce: Int { settings.importsAtOnce }
    public var maxImportsAtOnce: Int { settings.maxImportsAtOnce }
    public var refineSearch: Bool { settings.refineSearch }
    /// Minutes with nothing heard before the recording check asks; nil is Off.
    public var silenceCheckMinutes: Int? { settings.silenceCheckMinutes }
    /// The check's choices in minutes as Rust offers them, Off (nil) first.
    public var silenceCheckOptions: [Int?] { [nil] + settings.silenceCheckOptions }
    /// How long the check's question waits before the recording stops and is saved for later, minutes (Rust's).
    public var silenceAnswerMinutes: Int { settings.silenceAnswerMinutes }

    public func load() async {
        opensAtLogin = system.opensAtLogin
        await saving.load {
            settings = try await client.getGeneral()
            routines = try await client.getRoutineSettings()
        }
    }

    public func setShowToolActivity(_ on: Bool) async {
        settings.hideToolCalls = !on
        await save(.setHideToolCalls(!on))
    }

    public func setShowModelIcons(_ on: Bool) async {
        settings.showModelAvatars = on
        await save(.setShowModelAvatars(on))
    }

    public func setShowStartCards(_ on: Bool) async {
        settings.hideStartCards = !on
        await save(.setHideStartCards(!on))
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

    /// Sets the recording check: one of `silenceCheckOptions`.
    public func setSilenceCheckMinutes(_ minutes: Int?) async {
        settings.silenceCheckMinutes = minutes
        await save(.setSilenceCheckMinutes(minutes))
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

    public func setOpensAtLogin(_ on: Bool) async {
        await saving.run { try system.setOpensAtLogin(on) }
        opensAtLogin = system.opensAtLogin
    }

    /// Changes one of the limits every routine keeps to.
    public func setRoutineLimit(_ change: RoutineSettingsChange) async {
        await saving.run { try await client.updateRoutineSettings(change) }
        if let saved = try? await client.getRoutineSettings() { routines = saved }
    }

    /// A failed save shows its failure and puts the saved values back (the control never shows what wasn't saved).
    private func save(_ change: GeneralChange) async {
        if !(await saving.run { try await client.updateGeneral(change) }) {
            if let saved = try? await client.getGeneral() { settings = saved }
        }
    }
}

import Client
import Foundation
import Observation

/// Settings › General: tool activity, model icons, capture source, when recordings are transcribed, imports.
@Observable @MainActor
public final class GeneralSettingsViewModel {
    /// When a recording is transcribed: one choice over the two saved settings.
    public enum Transcribe: String, CaseIterable, Sendable {
        case live, after, manual
    }

    public struct JobProcessing: Codable, Sendable, Equatable {
        public var mode: String
        public var maxConcurrent: Int
    }

    public private(set) var showToolActivity = true
    public private(set) var showModelIcons = false
    public private(set) var captureSource: CaptureSource = .systemAndMicrophone
    public private(set) var transcribe: Transcribe = .after
    /// Imports processed at once (1 is one at a time).
    public private(set) var importsAtOnce = 1
    public private(set) var failure: ClientError?

    private let client: any BackendClient
    static let maxImportsAtOnce = 5

    public init(client: any BackendClient) {
        self.client = client
    }

    public func load() async {
        showToolActivity = (try? await client.readSetting(.hideToolCalls, as: Bool.self)) != true
        showModelIcons = (try? await client.readSetting(.showModelAvatars, as: Bool.self)) == true
        let source = try? await client.readSetting(.defaultAudioSource, as: String.self)
        captureSource = source.flatMap(CaptureSource.init(rawValue:)) ?? .systemAndMicrophone
        let live = (try? await client.readSetting(.liveTranscription, as: Bool.self)) == true
        let auto = (try? await client.readSetting(.autoTranscribe, as: Bool.self)) == true
        transcribe = live ? .live : auto ? .after : .manual
        let jobs = try? await client.readSetting(.jobProcessing, as: JobProcessing.self)
        importsAtOnce = jobs?.mode == "parallel" ? max(1, jobs?.maxConcurrent ?? 1) : 1
    }

    public func setShowToolActivity(_ on: Bool) async {
        showToolActivity = on
        await save { try await $0.writeSetting(.hideToolCalls, !on) }
    }

    public func setShowModelIcons(_ on: Bool) async {
        showModelIcons = on
        await save { try await $0.writeSetting(.showModelAvatars, on) }
    }

    public func setCaptureSource(_ source: CaptureSource) async {
        captureSource = source
        await save { try await $0.writeSetting(.defaultAudioSource, source.rawValue) }
    }

    public func setTranscribe(_ when: Transcribe) async {
        transcribe = when
        await save { client in
            try await client.writeSetting(.liveTranscription, when == .live)
            try await client.writeSetting(.autoTranscribe, when != .manual)
        }
    }

    public func setImportsAtOnce(_ count: Int) async {
        importsAtOnce = count
        let jobs = JobProcessing(mode: count > 1 ? "parallel" : "sequential", maxConcurrent: max(1, count))
        await save { try await $0.writeSetting(.jobProcessing, jobs) }
    }

    private func save(_ write: (any BackendClient) async throws -> Void) async {
        do {
            try await write(client)
            failure = nil
        } catch let error as ClientError {
            failure = error
        } catch {}
    }
}

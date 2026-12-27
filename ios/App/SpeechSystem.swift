import AVFAudio
import ActivityKit
import Client
import Features
import UI
import UIKit

/// iOS's part of dictating: the microphone's permission, the keyboard's setting, time to finish, the Live Activity.
final class SpeechSystem: PhoneSpeechSystem {
    private let keyboard: String
    private var work = UIBackgroundTaskIdentifier.invalid
    private var working = 0
    private var shown: PhoneSpeechActivity?
    /// The Live Activity's changes, one after the other.
    private var showing: Task<Void, Never>?

    /// `keyboard`: the keyboard's bundle identifier.
    init(keyboard: String) {
        self.keyboard = keyboard
    }

    var microphone: PhonePermission {
        switch AVAudioApplication.shared.recordPermission {
        case .granted: .allowed
        case .denied: .refused
        default: .notAsked
        }
    }

    func askForMicrophone() async -> Bool { await AVAudioApplication.requestRecordPermission() }

    /// iOS lists the keyboards turned on in every app's defaults.
    var isKeyboardAdded: Bool {
        UserDefaults.standard.stringArray(forKey: "AppleKeyboards")?.contains(keyboard) ?? false
    }

    func openSettings() {
        if let settings = URL(string: UIApplication.openSettingsURLString) { UIApplication.shared.open(settings) }
    }

    func copy(_ text: String) { UIPasteboard.general.string = text }

    var isInFront: Bool { UIApplication.shared.applicationState != .background }

    // MARK: Time to finish

    func beginWork() {
        working += 1
        guard work == .invalid else { return }
        work = UIApplication.shared.beginBackgroundTask { [weak self] in
            MainActor.assumeIsolated { self?.letGo() }
        }
    }

    func endWork() {
        working -= 1
        if working == 0 { letGo() }
    }

    private func letGo() {
        guard work != .invalid else { return }
        UIApplication.shared.endBackgroundTask(work)
        work = .invalid
    }

    // MARK: The Live Activity

    func show(_ activity: PhoneSpeechActivity?) {
        // The first call ends what an app that was closed left behind.
        guard activity != shown || showing == nil else { return }
        shown = activity
        let before = showing
        beginWork()
        showing = Task {
            await before?.value
            await Self.present(activity)
            endWork()
        }
    }

    private nonisolated static func present(_ state: PhoneSpeechActivity?) async {
        let running = Activity<DictationAttributes>.activities.filter {
            $0.activityState == .active || $0.activityState == .stale
        }
        guard let state else {
            for activity in running { await activity.end(nil, dismissalPolicy: .immediate) }
            return
        }
        // Should the app be closed, an open microphone's notice is out of date at its end.
        let content = ActivityContent(state: state, staleDate: state.stage == .micOpen ? state.at : nil)
        if let activity = running.first {
            await activity.update(content)
        } else if ActivityAuthorizationInfo().areActivitiesEnabled {
            _ = try? Activity.request(attributes: DictationAttributes(), content: content)
        }
    }
}

extension SpeechSystem: PermissionServices {
    /// Listening needs only the microphone.
    func access(_ permission: SystemPermission) async -> PermissionAction.State {
        guard permission == .microphone else { return .unknown }
        return switch microphone {
        case .notAsked: .askable
        case .allowed: .allowed
        case .refused: .deniedInSettings
        }
    }

    func requestAccess(_ permission: SystemPermission) async -> PermissionAction.State {
        if permission == .microphone { _ = await askForMicrophone() }
        return await access(permission)
    }

    /// iOS has one page for the app.
    func openSettings(_ pane: SystemSettingsPane) { openSettings() }
}

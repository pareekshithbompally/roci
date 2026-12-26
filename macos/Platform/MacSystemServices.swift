import AVFoundation
import AppKit
import Client
import Features
import Foundation
import ServiceManagement
import SwiftUI
import UI

/// The Mac's `SystemServices`.
@MainActor
final class MacSystemServices: SystemServices {
    let dataFolder: URL
    let identity: AppIdentity
    private let eventKit: EventKitStore
    private let updates: SoftwareUpdate
    private let reminders: () -> RemindersSync?
    /// Rust, which owns System Audio Recording: its read and its ask.
    private let backend: any BackendClient

    init(
        dataFolder: URL, identity: AppIdentity, eventKit: EventKitStore, updates: SoftwareUpdate,
        backend: any BackendClient, reminders: @escaping () -> RemindersSync?
    ) {
        self.dataFolder = dataFolder
        self.identity = identity
        self.eventKit = eventKit
        self.updates = updates
        self.backend = backend
        self.reminders = reminders
    }

    var canCheckForUpdates: Bool { updates.canCheck }

    func checkForUpdates() {
        updates.check()
    }

    var opensAtLogin: Bool { SMAppService.mainApp.status == .enabled }

    func setOpensAtLogin(_ on: Bool) throws {
        if on { try SMAppService.mainApp.register() } else { try SMAppService.mainApp.unregister() }
    }

    func access(_ permission: SystemPermission) async -> PermissionAction.State {
        switch permission {
        case .calendars: state(eventKit.access(to: .event))
        case .reminders: state(eventKit.access(to: .reminder))
        case .notesAutomation: state(await NotesAutomation.access(ask: false))
        case .microphone: state(AVCaptureDevice.authorizationStatus(for: .audio))
        case .systemAudio: state(await backend.getPermissionState(.systemAudio))
        // macOS doesn't say whether these were refused or never asked: either way, Allow shows its request.
        case .accessibility: InsertionAccess.accessibility ? .allowed : .askable
        case .postEvents: InsertionAccess.postingIsSeparate ? (InsertionAccess.posting ? .allowed : .askable) : .unknown
        }
    }

    func requestAccess(_ permission: SystemPermission) async -> PermissionAction.State {
        switch permission {
        case .calendars: _ = try? await eventKit.requestAccess(to: .event)
        case .reminders: _ = try? await eventKit.requestAccess(to: .reminder)
        case .notesAutomation: _ = await NotesAutomation.access(ask: true)
        case .microphone: _ = await AVCaptureDevice.requestAccess(for: .audio)
        case .systemAudio: _ = await backend.requestPermission(.systemAudio)
        case .accessibility: InsertionAccess.requestAccessibility()
        case .postEvents: InsertionAccess.requestPosting()
        }
        return await access(permission)
    }

    func openSettings(_ pane: SystemSettingsPane) {
        guard let url = URL(string: Self.settingsURLs[pane] ?? "") else { return }
        NSWorkspace.shared.open(url)
    }

    func chooseFolder(prompt: String) async -> URL? {
        let panel = NSOpenPanel()
        panel.canChooseFiles = false
        panel.canChooseDirectories = true
        panel.canCreateDirectories = true
        panel.message = prompt
        return await panel.begin() == .OK ? panel.url : nil
    }

    func reveal(_ url: URL) {
        NSWorkspace.shared.activateFileViewerSelecting([url])
    }

    func open(_ url: URL) {
        NSWorkspace.shared.open(url)
    }

    func openApp(bundleId: String) -> Bool {
        guard let url = NSWorkspace.shared.urlForApplication(withBundleIdentifier: bundleId) else { return false }
        NSWorkspace.shared.openApplication(at: url, configuration: NSWorkspace.OpenConfiguration())
        return true
    }

    func isRunning(bundleId: String) -> Bool {
        !NSRunningApplication.runningApplications(withBundleIdentifier: bundleId).isEmpty
    }

    func reaches() -> AsyncStream<ComputerReach> { ComputerNetwork().reaches() }

    func icon(bundleId: String) -> Image? {
        guard let url = NSWorkspace.shared.urlForApplication(withBundleIdentifier: bundleId) else { return nil }
        return Image(nsImage: NSWorkspace.shared.icon(forFile: url.path))
    }

    func reminderLists() async -> [ReminderList] {
        guard let reminders = reminders() else { return [] }
        return await reminders.lists().map { ReminderList(id: $0.id, title: $0.title) }
    }

    func ensureReminderList(titled title: String) async throws -> String {
        guard let reminders = reminders() else { throw PlatformFailure.unavailable("Reminders isn't ready") }
        return try await reminders.ensureList(titled: title)
    }

    private func state(_ access: EventKitStore.Access) -> PermissionAction.State {
        switch access {
        case .authorized: .allowed
        case .notDetermined: .askable
        case .denied, .restricted: .deniedInSettings
        }
    }

    private func state(_ access: NotesAutomation.Access) -> PermissionAction.State {
        switch access {
        case .authorized: .allowed
        case .notDetermined: .askable
        case .denied: .deniedInSettings
        }
    }

    private func state(_ state: PermissionState) -> PermissionAction.State {
        switch state {
        case .ready: .allowed
        case .needsRequest: .askable
        case .needsSettings: .deniedInSettings
        }
    }

    private func state(_ status: AVAuthorizationStatus) -> PermissionAction.State {
        switch status {
        case .authorized: .allowed
        case .notDetermined: .askable
        default: .deniedInSettings
        }
    }

    /// System Settings' own links to its panes.
    private static let settingsURLs: [SystemSettingsPane: String] = [
        .appleIntelligence: "x-apple.systempreferences:com.apple.Siri-Settings.extension",
        .calendars: "x-apple.systempreferences:com.apple.preference.security?Privacy_Calendars",
        .reminders: "x-apple.systempreferences:com.apple.preference.security?Privacy_Reminders",
        .automation: "x-apple.systempreferences:com.apple.preference.security?Privacy_Automation",
        .microphone: "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone",
        .accessibility: "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility",
        .notifications: "x-apple.systempreferences:com.apple.Notifications-Settings.extension",
        .speechRecognition: "x-apple.systempreferences:com.apple.preference.security?Privacy_SpeechRecognition",
        .systemAudio: "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture",
    ]
}

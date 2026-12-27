import Client
import Foundation
import SwiftUI
import UI

/// Asking for a permission, and the place it is turned on: what listening needs from either system.
@MainActor
public protocol PermissionServices: AnyObject {
    func access(_ permission: SystemPermission) async -> PermissionAction.State
    /// Raises the system's prompt while undecided; returns where the permission then stands.
    func requestAccess(_ permission: SystemPermission) async -> PermissionAction.State
    func openSettings(_ pane: SystemSettingsPane)
}

/// What Settings needs from macOS beyond the backend: privacy permissions, System Settings panes, Finder, other apps.
@MainActor
public protocol SystemServices: PermissionServices {
    /// The folder Roci keeps its data in.
    var dataFolder: URL { get }
    /// The app's name, version, copyright and source, as its bundle has them.
    var identity: AppIdentity { get }

    func reveal(_ url: URL)
    /// Asks for a folder with the system's open panel; nil when cancelled.
    func chooseFolder(prompt: String) async -> URL?
    /// Opens a link in its app or the browser (a call link, a website).
    func open(_ url: URL)
    /// Opens another app by its bundle id; false when it isn't installed.
    @discardableResult func openApp(bundleId: String) -> Bool
    func isRunning(bundleId: String) -> Bool
    /// Where a paired device can reach this computer: now, then as its networks change.
    func reaches() -> AsyncStream<ComputerReach>
    /// The app's own icon, for an integration's row; nil when it isn't installed.
    func icon(bundleId: String) -> Image?
    /// macOS opens the app when the user logs in.
    var opensAtLogin: Bool { get }
    func setOpensAtLogin(_ on: Bool) throws
    /// Software Update can start a check now (false while one runs).
    var canCheckForUpdates: Bool { get }
    /// Checks for a newer version and offers it (Sparkle on the Mac).
    func checkForUpdates()
    func reminderLists() async -> [ReminderList]
    /// The id of the Reminders list titled `title`, made when missing.
    func ensureReminderList(titled title: String) async throws -> String
}

/// A permission macOS asks the user for.
public enum SystemPermission: Sendable, CaseIterable {
    case calendars
    case reminders
    /// Sending meetings to Notes (Automation).
    case notesAutomation
    /// Dictation and recording.
    case microphone
    /// A meeting's other side: System Audio Recording (Rust reads and asks for it).
    case systemAudio
    /// Dictating into other apps: reading which app is in front and posting ⌘V (posting too, before macOS 27.3).
    case accessibility
    /// Posting ⌘V into other apps on macOS 27.3 and later.
    case postEvents

    /// The System Settings pane where it is turned back on.
    public var settingsPane: SystemSettingsPane {
        switch self {
        case .calendars: .calendars
        case .reminders: .reminders
        case .notesAutomation: .automation
        case .microphone: .microphone
        case .systemAudio: .systemAudio
        case .accessibility, .postEvents: .accessibility
        }
    }
}

/// A pane of System Settings › Privacy & Security, or Notifications.
public enum SystemSettingsPane: Sendable {
    case calendars
    case reminders
    case automation
    case microphone
    /// Accessibility; on macOS 27.3 and later the same link opens System & App Protection Override.
    case accessibility
    case notifications
    case speechRecognition
    /// Apple Intelligence & Siri.
    case appleIntelligence
    /// Screen & System Audio Recording (its audio-only list holds a recording's system audio).
    case systemAudio
}

/// A Reminders list to sync to-dos with.
public struct ReminderList: Sendable, Hashable, Identifiable {
    public let id: String
    public let title: String

    public init(id: String, title: String) {
        self.id = id
        self.title = title
    }
}

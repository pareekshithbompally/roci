import Foundation
import SwiftUI
import UI

/// `SystemServices` for previews and tests: every permission allowed, one Reminders list, nothing opens. Records what
/// was asked for, so tests can check it.
@MainActor
public final class PreviewSystemServices: SystemServices {
    public var dataFolder = URL(filePath: "/Users/you/Library/Application Support/Roci")
    public var appVersion = "2.0.0"
    public var permissions: [SystemPermission: PermissionAction.State] = Dictionary(
        uniqueKeysWithValues: SystemPermission.allCases.map { ($0, .allowed) })
    public var lists = [ReminderList(id: "list-roci", title: "Roci")]
    public var running: Set<String> = []
    public private(set) var opened: [SystemSettingsPane] = []
    public private(set) var openedApps: [String] = []
    public private(set) var revealed: [URL] = []

    public init() {}

    public func access(_ permission: SystemPermission) async -> PermissionAction.State {
        permissions[permission] ?? .unknown
    }

    public func requestAccess(_ permission: SystemPermission) async -> PermissionAction.State {
        if permissions[permission] == .askable { permissions[permission] = .allowed }
        return permissions[permission] ?? .unknown
    }

    public func openSettings(_ pane: SystemSettingsPane) { opened.append(pane) }
    public func reveal(_ url: URL) { revealed.append(url) }

    public func openApp(bundleId: String) -> Bool {
        openedApps.append(bundleId)
        return true
    }

    public func isRunning(bundleId: String) -> Bool { running.contains(bundleId) }
    public func icon(bundleId: String) -> Image? { nil }
    public func reminderLists() async -> [ReminderList] { lists }

    public func ensureReminderList(titled title: String) async throws -> String {
        if let list = lists.first(where: { $0.title == title }) { return list.id }
        let list = ReminderList(id: "list-\(lists.count)", title: title)
        lists.append(list)
        return list.id
    }
}

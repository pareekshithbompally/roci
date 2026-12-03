import AppKit
import CoreServices
import Foundation

/// Apple Notes through in-process Apple Events (osascript is blocked by the hardened runtime): Automation consent and
/// upserting one note, found again by a tag line in its body.
@MainActor
enum NotesAutomation {
    enum Access {
        case authorized
        case denied
        case notDetermined
    }

    private static let notesBundleId = "com.apple.Notes"

    /// The Automation consent; `ask` raises the macOS prompt while undecided (Notes is started first, hidden).
    static func access(ask: Bool) async -> Access {
        if ask { await launchNotesIfNeeded() }
        var target = AEAddressDesc()
        let created = notesBundleId.withCString { id in
            AECreateDesc(DescType(typeApplicationBundleID), id, strlen(id), &target)
        }
        guard created == noErr else { return .notDetermined }
        defer { AEDisposeDesc(&target) }
        switch AEDeterminePermissionToAutomateTarget(&target, AEEventClass(typeWildCard), AEEventID(typeWildCard), ask)
        {
        case noErr: return .authorized
        case OSStatus(errAEEventNotPermitted): return .denied
        default: return .notDetermined
        }
    }

    /// Creates or updates the note in `folder` whose body contains `tag`.
    static func upsert(folder: String, tag: String, title: String, html: String) async throws {
        await launchNotesIfNeeded()
        guard await access(ask: false) == .authorized else { throw PlatformError.notAuthorized }
        let source = """
            tell application id "\(notesBundleId)"
                set targetAccount to default account
                if not (exists folder \(literal(folder)) of targetAccount) then
                    make new folder at targetAccount with properties {name:\(literal(folder))}
                end if
                set targetFolder to folder \(literal(folder)) of targetAccount
                set existing to (notes of targetFolder whose body contains \(literal(tag)))
                if (count of existing) > 0 then
                    set body of item 1 of existing to \(literal(html))
                else
                    make new note at targetFolder with properties {name:\(literal(title)), body:\(literal(html))}
                end if
            end tell
            """
        var error: NSDictionary?
        guard let script = NSAppleScript(source: source) else { throw PlatformError.failed("invalid script") }
        script.executeAndReturnError(&error)
        guard let error else { return }
        let code = error[NSAppleScript.errorNumber] as? Int ?? 0
        if code == Int(errAEEventNotPermitted) { throw PlatformError.notAuthorized }
        throw PlatformError.failed(error[NSAppleScript.errorMessage] as? String ?? "Notes refused the request.")
    }

    enum PlatformError: Error {
        case notAuthorized
        case failed(String)
    }

    /// Consent is only known for a running target: start Notes hidden, in the background.
    private static func launchNotesIfNeeded() async {
        guard NSRunningApplication.runningApplications(withBundleIdentifier: notesBundleId).isEmpty,
            let url = NSWorkspace.shared.urlForApplication(withBundleIdentifier: notesBundleId)
        else { return }
        let configuration = NSWorkspace.OpenConfiguration()
        configuration.activates = false
        configuration.hides = true
        _ = try? await NSWorkspace.shared.openApplication(at: url, configuration: configuration)
    }

    /// An AppleScript string literal.
    private static func literal(_ text: String) -> String {
        "\"" + text.replacingOccurrences(of: "\\", with: "\\\\").replacingOccurrences(of: "\"", with: "\\\"") + "\""
    }
}

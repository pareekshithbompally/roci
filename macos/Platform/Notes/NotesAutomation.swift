import AppKit
import Client
import CoreServices
import Foundation
import ScriptingBridge

/// Apple Notes through Apple events: Scripting Bridge reads and changes notes, and one event makes them (Swift can't make
/// a bridged object). Everything runs on its own queue, off the main thread and one at a time; AppleScript is no use
/// here, as off the main thread it waits half a minute for each answer.
final class NotesAutomation: NotesStore, @unchecked Sendable {
    enum Access {
        case authorized
        case denied
        case notDetermined
    }

    private static let bundleId = "com.apple.Notes"
    /// How long one event waits for Notes, in seconds (a large library takes a while to list).
    private static let timeout: TimeInterval = 60
    /// Scripting Bridge counts its timeout in ticks, 60 a second.
    private static let ticksPerSecond = 60

    private let identity: AppIdentity
    private let queue = DispatchQueue(label: "notes")

    init(identity: AppIdentity) {
        self.identity = identity
    }

    // MARK: Access

    /// The Automation consent; `ask` raises the macOS prompt while undecided. Consent is only known for a running app, so
    /// Notes is started first, hidden.
    @concurrent static func access(ask: Bool) async -> Access {
        if ask { await launchIfNeeded() }
        guard var target = NSAppleEventDescriptor(bundleIdentifier: bundleId).aeDesc?.pointee else {
            return .notDetermined
        }
        switch AEDeterminePermissionToAutomateTarget(&target, AEEventClass(typeWildCard), AEEventID(typeWildCard), ask)
        {
        case noErr: return .authorized
        case OSStatus(errAEEventNotPermitted): return .denied
        default: return .notDetermined
        }
    }

    private static func launchIfNeeded() async {
        guard NSRunningApplication.runningApplications(withBundleIdentifier: bundleId).isEmpty else { return }
        await open { configuration in
            configuration.activates = false
            configuration.hides = true
        }
    }

    private static func open(_ configure: (NSWorkspace.OpenConfiguration) -> Void) async {
        guard let url = NSWorkspace.shared.urlForApplication(withBundleIdentifier: bundleId) else { return }
        let configuration = NSWorkspace.OpenConfiguration()
        configure(configuration)
        _ = try? await NSWorkspace.shared.openApplication(at: url, configuration: configuration)
    }

    func requestAccess() async -> Bool {
        await Self.access(ask: true) == .authorized
    }

    // MARK: Notes

    func notes() throws -> [AppleNote] {
        try withNotes { notes in
            let all = notes.elements("notes")
            let ids = try all.list("id", of: String.self)
            let titles = try all.list("name", of: String.self)
            let texts = try all.list("plaintext", of: String.self)
            let locked = try all.list("passwordProtected", of: Bool.self)
            // A note made or deleted between the four reads would pair one note's id with another's words.
            guard Set([ids.count, titles.count, texts.count, locked.count]).count == 1 else {
                throw PlatformFailure.failed("Notes changed while it was read")
            }
            let deleted = try Self.deletedIds(notes)
            return ids.indices.filter { !locked[$0] && !deleted.contains(ids[$0]) }
                .map { AppleNote(id: ids[$0], title: titles[$0], text: texts[$0]) }
        }
    }

    func note(id: String) throws -> AppleNote? {
        try withNotes { notes in
            guard let note = try Self.find(id, in: notes) else { return nil }
            return AppleNote(
                id: id, title: try note.read("name", of: String.self), text: try note.read("plaintext", of: String.self)
            )
        }
    }

    func body(id: String) throws -> String? {
        try withNotes { try Self.find(id, in: $0)?.read("body", of: String.self) }
    }

    func create(in folder: String, html: String) throws -> String {
        try withNotes { notes in
            let account = notes.object("defaultAccount")
            let found = account.elements("folders").object(withName: folder) as? SBObject
            let folderId =
                try found?.value(forKey: "id") as? String
                ?? Self.make(
                    "cfol", in: ("acct", try account.read("id", of: String.self)), property: "pnam", value: folder)
            return try Self.make("note", in: ("cfol", folderId), property: "body", value: html)
        }
    }

    func replace(id: String, html: String) throws {
        try withNotes { notes in
            guard let note = try Self.find(id, in: notes) else { throw PlatformFailure.failed("the note is gone") }
            note.setValue(html, forKey: "body")
            if let error = note.lastError() { throw PlatformFailure.failed(error.localizedDescription) }
        }
    }

    func show(id: String) throws {
        try withNotes { _ in
            let show = Self.event("note", "show")
            show.setParam(Self.specifier("note", id: id), forKeyword: Self.code("----"))
            _ = try Self.send(show)
        }
        Task { await Self.open { $0.activates = true } }
    }

    func wording(meetingId: String, createdAt: Date) -> NoteWording {
        let link = String(localized: "Open in \(identity.displayName)")
        return NoteWording(
            date: createdAt.formatted(date: .long, time: .shortened),
            openLink: "[\(link)](\(identity.urlScheme)://meeting/\(meetingId))")
    }

    // MARK: Apple events

    /// Runs `work` with Notes on the queue, once the person allowed it.
    private func withNotes<T>(_ work: (SBApplication) throws -> T) throws -> T {
        try queue.sync {
            guard let notes = SBApplication(bundleIdentifier: Self.bundleId) else {
                throw PlatformFailure.unavailable("Notes isn’t installed")
            }
            notes.timeout = Int(Self.timeout) * Self.ticksPerSecond
            return try work(notes)
        }
    }

    /// The note, unless it is gone, deleted or locked.
    private static func find(_ id: String, in notes: SBApplication) throws -> SBObject? {
        guard let note = notes.elements("notes").object(withID: id) as? SBObject,
            let locked = note.value(forKey: "passwordProtected") as? Bool, !locked,
            try !deletedIds(notes).contains(id)
        else { return nil }
        return note
    }

    /// The notes in Recently Deleted, which Notes still lists among the others. Its name is the only thing that tells the
    /// folder, so it is read in the language Notes shows.
    private static func deletedIds(_ notes: SBApplication) throws -> Set<String> {
        let words = Bundle(path: "/System/Library/PrivateFrameworks/NotesShared.framework")
        let name = words?.localizedString(forKey: "Recently Deleted", value: nil, table: nil) ?? "Recently Deleted"
        guard let folder = notes.elements("folders").object(withName: name) as? SBObject,
            folder.value(forKey: "id") != nil
        else { return [] }
        return Set(try folder.elements("notes").list("id", of: String.self))
    }

    /// Makes an item of `kind` with one property, in `place`; its id.
    private static func make(
        _ kind: String, in place: (kind: String, id: String), property: String, value: String
    ) throws -> String {
        let properties = NSAppleEventDescriptor.record()
        properties.setDescriptor(NSAppleEventDescriptor(string: value), forKeyword: code(property))
        let make = event("core", "crel")
        make.setParam(NSAppleEventDescriptor(typeCode: code(kind)), forKeyword: code("kocl"))
        make.setParam(specifier(place.kind, id: place.id), forKeyword: code("insh"))
        make.setParam(properties, forKeyword: code("prdt"))
        let made = try send(make).paramDescriptor(forKeyword: code("----"))
        guard let id = made?.forKeyword(code("seld"))?.stringValue else {
            throw PlatformFailure.failed("Notes didn’t say what it made")
        }
        return id
    }

    private static func send(_ event: NSAppleEventDescriptor) throws -> NSAppleEventDescriptor {
        let reply: NSAppleEventDescriptor
        do {
            reply = try event.sendEvent(options: [.waitForReply, .neverInteract], timeout: timeout)
        } catch {
            throw PlatformFailure.failed(error.localizedDescription)
        }
        if let number = reply.paramDescriptor(forKeyword: code("errn"))?.int32Value, number != 0 {
            throw PlatformFailure.failed("Notes refused the request (\(number))")
        }
        return reply
    }

    private static func event(_ suite: String, _ name: String) -> NSAppleEventDescriptor {
        NSAppleEventDescriptor(
            eventClass: code(suite), eventID: code(name),
            targetDescriptor: NSAppleEventDescriptor(bundleIdentifier: bundleId),
            returnID: AEReturnID(kAutoGenerateReturnID), transactionID: AETransactionID(kAnyTransactionID))
    }

    /// An item of Notes by its id.
    private static func specifier(_ kind: String, id: String) -> NSAppleEventDescriptor {
        let parts = NSAppleEventDescriptor.record()
        parts.setDescriptor(NSAppleEventDescriptor(typeCode: code(kind)), forKeyword: code("want"))
        parts.setDescriptor(NSAppleEventDescriptor(enumCode: code("ID  ")), forKeyword: code("form"))
        parts.setDescriptor(NSAppleEventDescriptor(string: id), forKeyword: code("seld"))
        parts.setDescriptor(.null(), forKeyword: code("from"))
        return parts.coerce(toDescriptorType: code("obj ")) ?? parts
    }

    /// A four-letter Apple event code.
    private static func code(_ text: String) -> FourCharCode {
        text.utf8.reduce(0) { $0 << 8 + FourCharCode($1) }
    }
}

extension SBObject {
    fileprivate func elements(_ key: String) -> SBElementArray {
        value(forKey: key) as? SBElementArray ?? SBElementArray()
    }

    fileprivate func object(_ key: String) -> SBObject {
        value(forKey: key) as? SBObject ?? SBObject()
    }

    fileprivate func read<T>(_ key: String, of type: T.Type) throws -> T {
        guard let value = value(forKey: key) as? T else {
            throw PlatformFailure.failed(lastError()?.localizedDescription ?? "Notes didn’t give the note’s \(key)")
        }
        return value
    }
}

extension SBElementArray {
    /// `key` of every element, read with one event.
    fileprivate func list<T>(_ key: String, of type: T.Type) throws -> [T] {
        guard let values = value(forKey: key) as? [T] else {
            throw PlatformFailure.failed("Notes didn’t list each note’s \(key)")
        }
        return values
    }
}

// Calls the backend through the generated bindings: starts it on a data folder, counts what it holds and lists its
// latest meetings. Built and run by scripts/check-bindings.sh.

import Bindings
import Foundation

let arguments = CommandLine.arguments
guard arguments.count == 4 else {
    FileHandle.standardError.write(
        Data("usage: BindingsSmoke <data folder> <app name> <keychain service>\n".utf8))
    exit(2)
}
let data = arguments[1]
let appName = arguments[2]
let home = FileManager.default.homeDirectoryForCurrentUser.path
let config = BackendConfig(
    appData: data,
    database: data + "/" + appName.lowercased() + ".db",
    resources: FileManager.default.currentDirectoryPath + "/crates/core/resources",
    logs: data + "/logs",
    downloads: home + "/Downloads",
    llamaServer: nil,
    keychainService: arguments[3],
    keychainAccount: appName + " CLI",
    appName: appName,
    appVersion: "0.0.0",
    homeDir: home,
    hexDataDir: home + "/Library/Application Support",
    mcpCommand: nil
)

let done = DispatchSemaphore(value: 0)
var failed = false
Task {
    do {
        let backend = try await Backend.start(
            config: config, appleOnDevice: nil, appleSpeech: nil, documentReader: nil, calendar: nil,
            notes: nil, notifier: nil)
        let counts = try await backend.countItems()
        let meetings = try await backend.listItems(
            before: nil, limit: 5,
            filter: ItemFilter(kind: .meeting, since: nil, until: nil, words: nil, statuses: nil, calendarEvent: nil))
        print("counts: meetings \(counts.meetings), chats \(counts.chats); listed \(meetings.count) meeting(s)")
        await backend.shutdown()
        if meetings.count != Int(min(counts.meetings, 5)) {
            print("FAIL: listed \(meetings.count), expected \(min(counts.meetings, 5))")
            failed = true
        }
    } catch {
        print("FAIL: \(error)")
        failed = true
    }
    done.signal()
}
done.wait()
exit(failed ? 1 : 0)

import Client
import Testing

@testable import Features

@MainActor @Suite struct AppShortcutTests {
    @Test func keyCapsFollowMacOSOrder() {
        #expect(AppShortcut.search.keyCaps == ["⌘", "K"])
        #expect(AppShortcut.toggleRecording.keyCaps == ["⌥", "⇧", "R"])
        #expect(AppShortcut.leaveSettings.keyCaps == ["esc"])
    }

    @Test func everyShortcutIsListedOncePerScope() {
        let ids = AppShortcut.all.map(\.id)
        #expect(Set(ids).count == ids.count)
        #expect(AppShortcut.all.filter { $0.scope == .anywhere }.count == 5)
    }

    @Test func focusingTheComposerLeavesSettingsForAChat() async {
        let shell = ShellViewModel(client: MockClient(), appName: "App")
        shell.openSettings()
        shell.open(.agenda(.todos))
        await shell.perform(.focusComposer)
        #expect(shell.settings == nil)
        #expect(shell.destination == .newChat)
        #expect(shell.composerFocusRequest == 1)
    }
}

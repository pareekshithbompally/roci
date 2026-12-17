import Client
import SwiftUI
import UI

/// The composer's + menu: files the model takes, a screenshot, a meeting to import or record, and Tools.
struct AddMenu: View {
    let composer: ComposerViewModel
    let isRecording: Bool
    /// Opens one file picker for every kind the model takes.
    let upload: () -> Void
    let screenshot: (ScreenCapture.Window?) -> Void
    let importMeeting: (_ transcript: Bool) -> Void
    /// Starts or stops a meeting recording.
    let record: () -> Void
    let openSettings: (SettingsPane) -> Void
    @State private var isToolsOpen = false
    @State private var windows: [ScreenCapture.Window] = []

    var body: some View {
        Menu {
            if composer.attach?.items.isEmpty == false {
                Button(action: upload) {
                    MenuOption(String(localized: "Upload Files…"), systemImage: "paperclip")
                }
            }
            if composer.attach?.takesImages == true {
                Menu {
                    Button {
                        screenshot(nil)
                    } label: {
                        MenuOption(String(localized: "Full Screen"), systemImage: "display")
                    }
                    if !windows.isEmpty {
                        Divider()
                        ForEach(windows) { window in
                            Button {
                                screenshot(window)
                            } label: {
                                MenuOption(window.app, image: window.icon)
                            }
                        }
                    }
                } label: {
                    MenuOption(String(localized: "Take Screenshot"), systemImage: "camera.viewfinder")
                }
            }
            Menu {
                Button {
                    importMeeting(false)
                } label: {
                    MenuOption(String(localized: "From Audio Recording…"), systemImage: "waveform")
                }
                Button {
                    importMeeting(true)
                } label: {
                    MenuOption(String(localized: "From Transcript…"), systemImage: "captions.bubble")
                }
            } label: {
                MenuOption(String(localized: "Import Meeting"), systemImage: "square.and.arrow.down")
            }
            Divider()
            Button(action: record) {
                MenuOption(
                    isRecording ? String(localized: "Stop Recording") : String(localized: "Start Recording"),
                    systemImage: isRecording ? "stop.circle" : "record.circle")
            }
            Divider()
            Button {
                isToolsOpen = true
            } label: {
                MenuOption(String(localized: "Tools…"), systemImage: "wrench.and.screwdriver")
            }
        } label: {
            Label(String(localized: "Add"), systemImage: "plus")
        }
        .labelStyle(.iconOnly)
        .buttonStyle(.chip)
        .menuIndicator(.hidden)
        .fixedSize()
        .help(String(localized: "Add files, a screenshot or a meeting; choose tools"))
        .onHover { if $0 { Task { windows = await ScreenCapture.listWindows() } } }
        .menuPopover(isPresented: $isToolsOpen, arrowEdge: .bottom) {
            ToolsList(composer: composer) { pane in
                isToolsOpen = false
                openSettings(pane)
            }
        }
    }
}

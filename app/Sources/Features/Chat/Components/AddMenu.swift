import Client
import SwiftUI
import UI

/// The composer's + menu: files the model takes, a screenshot, a meeting to import or record, and Tools.
struct AddMenu: View {
    let options: AttachOptions?
    /// Opens one file picker for every kind the model takes.
    let upload: () -> Void
    let screenshot: (ScreenCapture.Window?) -> Void
    /// Importing a meeting; nil where the menu doesn't offer it (the compact panel).
    var importMeeting: ((_ transcript: Bool) -> Void)?
    /// Starting or stopping a meeting recording; nil where the menu doesn't offer it.
    var record: (isRecording: Bool, action: () -> Void)?
    let tools: ToolsMenu
    @State private var windows: [ScreenCapture.Window] = []

    var body: some View {
        Menu {
            if options?.items.isEmpty == false {
                Button(action: upload) {
                    MenuOption(String(localized: "Upload Files…"), systemImage: "paperclip")
                }
            }
            if options?.takesImages == true {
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
            if let importMeeting {
                Menu {
                    Button {
                        importMeeting(false)
                    } label: {
                        MenuOption(String(localized: "From Audio Recording…"), systemImage: "waveform")
                    }
                    Button {
                        importMeeting(true)
                    } label: {
                        MenuOption(
                            String(localized: "From Transcript…"), systemImage: "captions.bubble")
                    }
                } label: {
                    MenuOption(
                        String(localized: "Import Meeting"), systemImage: "square.and.arrow.down")
                }
            }
            if let record {
                Divider()
                Button(action: record.action) {
                    MenuOption(
                        record.isRecording
                            ? String(localized: "Stop Recording") : String(localized: "Start Recording"),
                        systemImage: record.isRecording ? "stop.circle" : "record.circle")
                }
            }
            Divider()
            tools
        } label: {
            Label(String(localized: "Add"), systemImage: "plus")
        }
        .labelStyle(.iconOnly)
        .buttonStyle(.chip)
        .menuIndicator(.hidden)
        .fixedSize()
        .help(String(localized: "Add files, a screenshot or a meeting; choose tools"))
        .onHover { if $0 { Task { windows = await ScreenCapture.listWindows() } } }
    }
}

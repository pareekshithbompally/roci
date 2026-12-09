import Client
import SwiftUI
import UI

/// The composer's + menu: files the model takes, a screenshot, a meeting to import or record, dictation, and Tools.
struct AddMenu: View {
    let options: AttachOptions?
    let pick: (AttachOptions.Item) -> Void
    let screenshot: (ScreenCapture.Window?) -> Void
    /// Importing a meeting; nil where the menu doesn't offer it (the compact panel).
    var importMeeting: ((_ transcript: Bool) -> Void)?
    /// Starting or stopping a meeting recording; nil where the menu doesn't offer it.
    var record: (isRecording: Bool, action: () -> Void)?
    /// Dictating into the box; nil where the mic is on the bar.
    var dictate: (() -> Void)?
    let tools: ToolsMenu
    @State private var windows: [ScreenCapture.Window] = []

    var body: some View {
        Menu {
            ForEach(options?.items ?? [], id: \.kind) { item in
                Button {
                    pick(item)
                } label: {
                    MenuOption(Self.title(item.kind), image: SymbolTile.menuImage(Self.symbol(item.kind)))
                }
            }
            if options?.takesImages == true {
                Menu {
                    Button(String(localized: "Full Screen")) { screenshot(nil) }
                    if !windows.isEmpty {
                        Divider()
                        ForEach(windows) { window in Button(window.title) { screenshot(window) } }
                    }
                } label: {
                    MenuOption(String(localized: "Take Screenshot"), image: SymbolTile.menuImage("camera.viewfinder"))
                }
            }
            if let importMeeting {
                Menu {
                    Button {
                        importMeeting(false)
                    } label: {
                        MenuOption(String(localized: "From Audio Recording…"), image: SymbolTile.menuImage("waveform"))
                    }
                    Button {
                        importMeeting(true)
                    } label: {
                        MenuOption(
                            String(localized: "From Transcript…"), image: SymbolTile.menuImage("captions.bubble"))
                    }
                } label: {
                    MenuOption(
                        String(localized: "Import Meeting"), image: SymbolTile.menuImage("square.and.arrow.down"))
                }
            }
            if record != nil || dictate != nil { Divider() }
            if let record {
                Button(action: record.action) {
                    MenuOption(
                        record.isRecording
                            ? String(localized: "Stop Recording") : String(localized: "Record a Meeting"),
                        image: SymbolTile.menuImage(record.isRecording ? "stop.circle" : "record.circle"))
                }
            }
            if let dictate {
                Button(action: dictate) {
                    MenuOption(VoiceCopy.voice, image: SymbolTile.menuImage("mic"))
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

    static func title(_ kind: AttachOptions.Kind) -> String {
        switch kind {
        case .images: String(localized: "Images…")
        case .pdfs: String(localized: "PDFs…")
        case .textFiles: String(localized: "Text Files…")
        case .audio: String(localized: "Audio…")
        case .video: String(localized: "Video…")
        }
    }

    static func symbol(_ kind: AttachOptions.Kind) -> String {
        switch kind {
        case .images: "photo"
        case .pdfs: "doc.richtext"
        case .textFiles: "doc.text"
        case .audio: "waveform"
        case .video: "film"
        }
    }
}

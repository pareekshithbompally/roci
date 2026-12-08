import Client
import SwiftUI
import UI

/// The composer's + menu (the old app's): the kinds of file the model takes, a meeting to import, a screenshot.
struct AddMenu: View {
    let options: AttachOptions?
    let pick: (AttachOptions.Item) -> Void
    let importMeeting: (_ transcript: Bool) -> Void
    let screenshot: (ScreenCapture.Window?) -> Void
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
            Divider()
            Menu {
                Button {
                    importMeeting(false)
                } label: {
                    MenuOption(String(localized: "From Audio Recording…"), image: SymbolTile.menuImage("waveform"))
                }
                Button {
                    importMeeting(true)
                } label: {
                    MenuOption(String(localized: "From Transcript…"), image: SymbolTile.menuImage("captions.bubble"))
                }
            } label: {
                MenuOption(String(localized: "Import Meeting"), image: SymbolTile.menuImage("square.and.arrow.down"))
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
        } label: {
            Label(String(localized: "Add"), systemImage: "plus")
        }
        .labelStyle(.iconOnly)
        .buttonStyle(.chip)
        .menuIndicator(.hidden)
        .fixedSize()
        .help(String(localized: "Add files, a meeting or a screenshot"))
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

import Client
import PhotosUI
import SwiftUI
import UI

/// The composer's + menu: what "@" offers, files the model takes, a screenshot, a meeting to import or record, and Tools.
struct AddMenu: View {
    let model: ChatViewModel
    let isRecording: Bool
    /// Types the "@" that offers everything to use.
    let addContext: () -> Void
    /// Opens one file picker for every kind the model takes.
    let upload: () -> Void
    let importMeeting: (_ transcript: Bool) -> Void
    /// Starts or stops a meeting recording.
    let record: () -> Void
    let openSettings: (SettingsPane) -> Void
    #if os(macOS)
        @State private var windows: [ScreenCapture.Window] = []
    #else
        @State private var isPickingPhotos = false
        @State private var photos: [PhotosPickerItem] = []
    #endif
    private var composer: ComposerViewModel { model.composer }

    var body: some View {
        #if os(iOS)
            MenuSheetButton(String(localized: "Add"), entries: entries) { plus }
                .labelStyle(.iconOnly)
                .buttonStyle(.chip)
                .photosPicker(
                    isPresented: $isPickingPhotos, selection: $photos, maxSelectionCount: composer.attach?.maxFiles,
                    matching: .images
                )
                .onChange(of: photos) { _, picked in
                    guard !picked.isEmpty else { return }
                    photos = []
                    Task { model.attach(await PickedFiles.save(picked)) }
                }
        #else
            MenuButton(entries: entries) { plus }
                .labelStyle(.iconOnly)
                .buttonStyle(.chip)
                .fixedSize()
                .help(String(localized: "Add context, files, a screenshot or a meeting; choose tools"))
                .onHover { if $0 { Task { windows = await ScreenCapture.listWindows() } } }
        #endif
    }

    private var plus: some View { Label(String(localized: "Add"), systemImage: "plus") }

    #if os(iOS)
        /// What an iPhone gives a question, then the tools the reply may use. Meetings are recorded on the Mac.
        private func entries() -> [MenuEntry] {
            var entries: [MenuEntry] = []
            if composer.attach?.takesImages == true {
                entries.append(
                    .action(String(localized: "Photos"), icon: .symbol("photo.on.rectangle")) {
                        isPickingPhotos = true
                    })
            }
            if composer.attach?.items.isEmpty == false {
                entries.append(.action(String(localized: "Files"), icon: .symbol("folder")) { upload() })
            }
            entries.append(.action(String(localized: "Add Context"), icon: .symbol("at")) { addContext() })
            return entries + [.section(String(localized: "Tools"))]
                + ToolsMenu(composer: composer, openSettings: openSettings).entries
        }
    #else
        private func entries() -> [MenuEntry] {
            [.action(String(localized: "Add Context…"), icon: .symbol("at")) { addContext() }] + attachments + [
                .submenu(
                    String(localized: "Import Meeting"), icon: .symbol("square.and.arrow.down"),
                    entries: [
                        .action(String(localized: "From Audio Recording…"), icon: .symbol("waveform")) {
                            importMeeting(false)
                        },
                        .action(String(localized: "From Transcript…"), icon: .symbol("captions.bubble")) {
                            importMeeting(true)
                        },
                    ]),
                .divider,
                .action(
                    isRecording ? String(localized: "Stop Recording") : String(localized: "Start Recording"),
                    icon: .symbol(isRecording ? "stop.circle" : "record.circle")
                ) { record() },
                .divider,
                .submenu(
                    String(localized: "Tools"), icon: .symbol("wrench.and.screwdriver"),
                    entries: ToolsMenu(composer: composer, openSettings: openSettings).entries),
            ]
        }

        /// What the model takes: files, and a screenshot when it sees pictures.
        private var attachments: [MenuEntry] {
            var entries: [MenuEntry] = []
            if composer.attach?.items.isEmpty == false {
                entries.append(.action(String(localized: "Upload Files…"), icon: .symbol("paperclip")) { upload() })
            }
            if composer.attach?.takesImages == true { entries.append(screenshot) }
            return entries
        }

        private var screenshot: MenuEntry {
            let screen = MenuEntry.action(String(localized: "Full Screen"), icon: .symbol("display")) { attach(nil) }
            let apps = windows.map { window in
                MenuEntry.action(window.app, icon: window.icon.map(MenuIcon.image)) { attach(window) }
            }
            return .submenu(
                String(localized: "Take Screenshot"), icon: .symbol("camera.viewfinder"),
                entries: [screen] + (apps.isEmpty ? [] : [.divider]) + apps)
        }

        private func attach(_ window: ScreenCapture.Window?) {
            Task { await model.attachScreenshot(window) }
        }
    #endif
}

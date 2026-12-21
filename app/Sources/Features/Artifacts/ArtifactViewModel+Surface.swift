import SwiftUI
import UI

/// An artifact's top row as data, the same over the pane and the full page: the switcher, the tabs, the actions.
extension ArtifactViewModel {
    private enum Action {
        static let save = "save"
        static let reload = "reload"
        static let details = "details"
        static let export = "export"
        static let openAsPage = "openAsPage"
        static let delete = "delete"
        static let restore = "restore."
    }

    /// The chat's artifacts by title, oldest first, the shown one picked.
    public var switcher: SurfaceTabs {
        SurfaceTabs(list.map { .init($0.id, title: $0.title) }, selected: selectedId ?? "")
    }

    public var tabs: SurfaceTabs {
        SurfaceTabs(Mode.allCases.map { .init($0.surfaceID, title: ArtifactCopy.mode($0)) }, selected: mode.surfaceID)
    }

    /// Save while the code has edits, then ⋯; `canOpenPage` adds Open as Page (the pane's).
    public func actions(canOpenPage: Bool) -> [SurfaceAction] {
        guard selected != nil else { return [] }
        var open: [SurfaceAction] = [SurfaceAction(Action.export, title: ArtifactCopy.export)]
        if canOpenPage { open.append(SurfaceAction(Action.openAsPage, title: ArtifactCopy.openAsPage)) }
        let sections = [
            SurfaceSection(items: [
                SurfaceAction(Action.reload, title: ArtifactCopy.reload),
                SurfaceAction(Action.details, title: ArtifactCopy.editDetails),
                SurfaceAction("versions", title: ArtifactCopy.versions, kind: .menu([SurfaceSection(items: versions)])),
            ]),
            SurfaceSection(items: open),
            SurfaceSection(items: [SurfaceAction(Action.delete, title: SharedCopy.deleteEllipsis, tone: .destructive)]),
        ]
        let more = SurfaceAction("more", title: ArtifactCopy.more, systemImage: "ellipsis", kind: .menu(sections))
        guard mode == .code else { return [more] }
        let save = SurfaceAction(
            Action.save, title: ArtifactCopy.save, isEnabled: isDirty, shortcut: KeyboardShortcut("s"))
        return [save, more]
    }

    /// The earlier pages, newest first; one line saying so when there are none.
    private var versions: [SurfaceAction] {
        let earlier = page?.versions ?? []
        guard !earlier.isEmpty else {
            return [SurfaceAction("versions.none", title: ArtifactCopy.noVersions, isEnabled: false)]
        }
        return earlier.map { SurfaceAction(Action.restore + String($0.version), title: ArtifactCopy.version($0)) }
    }

    /// Whether `event` asks for the full page, which only the shell can open.
    public func asksForPage(_ event: SurfaceEvent) -> Bool { event == .action(Action.openAsPage) }

    public func perform(_ event: SurfaceEvent) {
        switch event {
        case .switcher(let id): Task { await select(id) }
        case .tab(let id): if let picked = Mode(surfaceID: id) { mode = picked }
        case .action(Action.save): Task { await save() }
        case .action(Action.reload): reloadPage()
        case .action(Action.details): editDetails()
        case .action(Action.export): Task { await export() }
        case .action(Action.delete): deleting = selected
        case .action(let id) where id.hasPrefix(Action.restore):
            if let version = Int(id.dropFirst(Action.restore.count)) { Task { await restore(version: version) } }
        default: break
        }
    }
}

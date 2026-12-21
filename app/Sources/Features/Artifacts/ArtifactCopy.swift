import Client
import Foundation

/// The words of an artifact's pane and page.
enum ArtifactCopy {
    static let title = String(localized: "Artifact")
    static let symbol = "macwindow"
    static let kindLabel = String(localized: "Interactive page")
    static let removed = String(localized: "Artifact removed")
    static let none = (
        title: String(localized: "No artifact"), message: String(localized: "It may have been deleted.")
    )
    static let more = String(localized: "More")
    static let save = String(localized: "Save")
    static let reload = String(localized: "Reload")
    static let editDetails = String(localized: "Edit Details…")
    static let details = String(localized: "Edit Details")
    static let versions = String(localized: "Versions")
    static let noVersions = String(localized: "No Earlier Versions")
    static let export = String(localized: "Export…")
    static let openAsPage = String(localized: "Open as Page")
    static let titleField = String(localized: "Title")
    static let tagsField = String(localized: "Tags, apart by commas")
    static let loadCurrent = String(localized: "Load Current Page")
    static let failed = String(localized: "That didn’t work. Try again.")
    static let deleteMessage = String(localized: "Its earlier versions go with it. This can’t be undone.")

    static func mode(_ mode: ArtifactViewModel.Mode) -> String {
        switch mode {
        case .preview: String(localized: "Preview")
        case .code: String(localized: "Code")
        }
    }

    /// An earlier page in the Versions menu: "Version 3 · 21 Dec at 4:12 PM".
    static func version(_ version: ArtifactVersion) -> String {
        let made = version.createdAt.formatted(date: .abbreviated, time: .shortened)
        return String(localized: "Version \(version.version) · \(made)")
    }

    static func deleteQuestion(_ artifact: Artifact) -> String {
        String(localized: "Delete “\(artifact.title)”?")
    }
}

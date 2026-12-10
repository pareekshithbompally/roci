import Client
import Foundation

/// Writes meetings to Apple Notes while the Notes switch is on (ADR 0011). Rust decides which meetings are exported
/// and renders each note; this puts the meeting's date, in the user's locale, under the title and writes it to the
/// app's folder, updating the note that has its tag.
@MainActor
final class NotesExporter {
    private let client: any BackendClient

    init(client: any BackendClient) {
        self.client = client
    }

    func meetingSaved(_ id: String) async {
        guard let note = try? await client.makeAppleNote(meetingId: id, headings: .standard) else { return }
        let date = note.createdAt.formatted(date: .long, time: .shortened)
        let html = note.headHtml + "<div>\(date)</div>" + note.bodyHtml
        try? await NotesAutomation.upsert(folder: note.folder, tag: note.tag, title: note.title, html: html)
    }
}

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

    /// The note's headings, in the user's language.
    private static let headings = NoteHeadings(
        summary: String(localized: "Summary"), keyPoints: String(localized: "Key points"),
        decisions: String(localized: "Decisions"), actionItems: String(localized: "Action items"),
        nextSteps: String(localized: "Next steps"), transcript: String(localized: "Transcript"))

    func meetingSaved(_ id: String) async {
        guard let note = try? await client.makeAppleNote(meetingId: id, headings: Self.headings) else { return }
        let date = note.createdAt.formatted(date: .long, time: .shortened)
        let html = note.headHtml + "<div>\(date)</div>" + note.bodyHtml
        try? await NotesAutomation.upsert(folder: note.folder, tag: note.tag, title: note.title, html: html)
    }
}

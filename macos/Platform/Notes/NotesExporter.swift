import Client
import Foundation

/// One-way meeting → Apple Notes export while the integration is on (ADR 0011): each saved meeting created after it
/// was turned on becomes a note in the app's folder, updated in place on later saves.
@MainActor
final class NotesExporter {
    private let client: any BackendClient
    private let appName: String

    init(client: any BackendClient, appName: String) {
        self.client = client
        self.appName = appName
    }

    func meetingSaved(_ id: String) async {
        guard let setting = try? await client.readSetting(.appleNotesIntegration, as: IntegrationSetting.self),
            setting.enabled, let meeting = try? await client.getMeeting(id: id)
        else { return }
        if let since = setting.since, meeting.createdAt < Date(unixMs: since) { return }
        let tag = "\(appName) meeting \(meeting.id)"
        try? await NotesAutomation.upsert(
            folder: appName, tag: tag, title: meeting.title, html: Self.html(meeting, tag: tag))
    }

    /// Title, date, summary sections, transcript with speakers in bold, then the tag line.
    static func html(_ meeting: MeetingDetail, tag: String) -> String {
        let content = meeting.summary?.content
        let segments = meeting.transcript?.timedSegments ?? []
        let lines =
            segments.isEmpty
            ? (meeting.transcript?.text ?? "").split(separator: "\n").map { escape(String($0)) }
            : segments.map { segment in
                segment.speaker.map { "<b>\(escape($0)):</b> \(escape(segment.text))" } ?? escape(segment.text)
            }
        let overview = content?.overview ?? meeting.summary?.overview ?? ""
        return [
            "<h1>\(escape(meeting.title))</h1>",
            "<div>\(escape(meeting.createdAt.formatted(date: .long, time: .shortened)))</div>",
            overview.isEmpty ? "" : "<h2>Summary</h2><p>\(escape(overview))</p>",
            list("Key points", content?.keyDiscussionPoints),
            list("Decisions", content?.decisionsMade),
            list("Action items", content?.actionItems.map(\.text)),
            list("Next steps", content?.nextSteps),
            lines.isEmpty ? "" : "<h2>Transcript</h2>" + lines.map { "<div>\($0)</div>" }.joined(),
            "<div><small>\(escape(tag))</small></div>",
        ].joined()
    }

    private static func list(_ heading: String, _ items: [String]?) -> String {
        guard let items, !items.isEmpty else { return "" }
        return "<h3>\(heading)</h3><ul>" + items.map { "<li>\(escape($0))</li>" }.joined() + "</ul>"
    }

    private static func escape(_ text: String) -> String {
        text.replacingOccurrences(of: "&", with: "&amp;").replacingOccurrences(of: "<", with: "&lt;")
            .replacingOccurrences(of: ">", with: "&gt;")
    }
}

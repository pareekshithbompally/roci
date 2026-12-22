import Client
import Foundation
import Observation

/// A name heard wrong, and what it should be, everywhere the meeting says it.
@Observable @MainActor
public final class CorrectNameViewModel: Identifiable {
    public var heard: String
    /// What it should be, with the people and projects known by it.
    public let name: NameSearch
    /// Writes it right in every transcript from now on (a "sounds like" spelling in the vocabulary).
    public var remembers = false
    /// The last count, and the spellings it was made for.
    private var counted: (spellings: [String], count: Int)?
    public private(set) var isBusy = false
    public private(set) var failure: String?
    private let client: any BackendClient
    private let meetingId: String
    /// What was heard as the sheet opened.
    private let given: String

    init(client: any BackendClient, id: String, heard: String) {
        self.client = client
        meetingId = id
        given = heard.trimmingCharacters(in: .whitespaces)
        self.heard = given
        name = NameSearch(client: client)
    }

    /// Both spellings: what the count follows.
    public var spellings: [String] { [heard, name.typed] }

    /// How many times the meeting says it; nil until these spellings are counted.
    public var count: Int? { counted?.spellings == spellings ? counted?.count : nil }

    public var canCorrect: Bool { !name.typed.isEmpty && (count ?? 0) > 0 }

    /// Something typed or chosen would be lost.
    public var isDirty: Bool { heard != given || !name.typed.isEmpty || remembers }

    public func readCount() async {
        let asked = spellings
        guard !heard.isEmpty else { return }
        let read = try? await client.countName(meetingId: meetingId, heard: heard, name: name.typed)
        if let read, !Task.isCancelled { counted = (asked, read) }
    }

    /// Corrects the name; true once it is. A spelling the vocabulary refuses changes nothing.
    public func correct() async -> Bool {
        isBusy = true
        defer { isBusy = false }
        do {
            let problem = try await client.correctName(
                meetingId: meetingId, heard: heard, name: name.typed, remember: remembers)
            failure = problem.map(PersonalizationWords.problem)
            return problem == nil
        } catch {
            failure = MeetingCopy.actionFailed
            return false
        }
    }
}

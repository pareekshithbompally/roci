import Client
import Foundation
import Observation

/// Whether what is asked and said here may go to the AI companies the Mac uses: asked once, and again only for a
/// company new since. The answers are kept for each Mac.
@Observable @MainActor
public final class AIConsent {
    private struct Company {
        let id: String
        let name: String
        /// An older Mac can't say whether this one is a company.
        let isCertain: Bool
    }

    /// The question shows.
    var isAsking = false
    /// The Mac's companies; nil until it has said.
    private var companies: [Company]?
    /// Yes or no for each company asked about; nil before a Mac has said which it uses.
    private var answers: [String: Bool]?
    private let store: UserDefaults
    private let key: String
    /// What a paired iPhone can have the Mac do.
    private static let jobs = [ModelJob.chat, .transcribe, .speak, .image]

    /// `computer`: the Mac's public key.
    public init(computer: String, store: UserDefaults = .standard) {
        self.store = store
        key = Self.key(computer)
        answers = store.dictionary(forKey: key) as? [String: Bool]
    }

    /// Drops the answers given for a Mac that is no longer paired.
    public static func forget(computer: String, in store: UserDefaults = .standard) {
        store.removeObject(forKey: key(computer))
    }

    private static func key(_ computer: String) -> String { "aiConsent.\(computer)" }

    /// The companies the question names; nil when they can't be named.
    var names: [String]? {
        let open = (companies ?? []).filter { answers?[$0.id] != true }
        return open.isEmpty || !open.allSatisfy(\.isCertain) ? nil : open.map(\.name)
    }

    /// Reads which companies the Mac uses, and asks about one that was never asked about.
    func refresh(from client: any BackendClient) async {
        var found: [Company] = []
        for job in Self.jobs {
            // Out of reach: what is known stays.
            guard let groups = try? await client.listModelChoices(job).groups else { return }
            for group in groups where !group.choices.isEmpty && (group.kind ?? .cloud) == .cloud {
                guard !found.contains(where: { $0.id == group.provider }) else { continue }
                found.append(Company(id: group.provider, name: group.title, isCertain: group.kind != nil))
            }
        }
        companies = found
        if answers == nil { save([:]) }
        if found.contains(where: { answers?[$0.id] == nil }) { isAsking = true }
    }

    /// Whether something may be sent now; when not, the question shows.
    func maySend() -> Bool {
        if isGiven { return true }
        isAsking = true
        return false
    }

    var isGiven: Bool {
        guard let answers else { return false }
        guard let companies else { return !answers.values.contains(false) }
        return companies.allSatisfy { answers[$0.id] == true }
    }

    func answer(_ isAllowed: Bool) {
        var given = answers ?? [:]
        for company in companies ?? [] where given[company.id] != true { given[company.id] = isAllowed }
        save(given)
        isAsking = false
    }

    /// The question was put away: unanswered is no.
    func dismiss() {
        if companies?.contains(where: { answers?[$0.id] == nil }) == true { answer(false) }
    }

    private func save(_ given: [String: Bool]) {
        answers = given
        store.set(given, forKey: key)
    }
}

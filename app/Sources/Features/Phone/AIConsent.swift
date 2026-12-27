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
    /// The companies it names; nil when they can't be named. Set as it opens, so it reads the same until it is gone.
    private(set) var names: [String]?
    /// The Mac's companies; nil until it has said.
    private var companies: [Company]?
    /// Yes or no for each company found, no until it is allowed; nil before a Mac has said which it uses.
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
        let new = found.filter { answers?[$0.id] == nil }
        if answers == nil || !new.isEmpty {
            save((answers ?? [:]).merging(new.map { ($0.id, false) }) { $1 })
        }
        // Asked too early, of a Mac that turns out to use none.
        if new.isEmpty, isGiven { isAsking = false } else if !new.isEmpty { ask() }
    }

    /// Whether something may be sent now; when not, the question shows.
    func maySend() -> Bool {
        if !isGiven { ask() }
        return isGiven
    }

    /// Every company the Mac uses is allowed; until it has said which, all that were found before.
    public var isGiven: Bool {
        guard let answers else { return false }
        guard let companies else { return !answers.values.contains(false) }
        return companies.allSatisfy { answers[$0.id] == true }
    }

    /// Not allowing them changes nothing: they weren't.
    func answer(_ isAllowed: Bool) {
        isAsking = false
        guard isAllowed else { return }
        let asked = companies.map { Set($0.map(\.id)) }
        let given = answers ?? [:]
        save(given.merging(given.keys.filter { asked?.contains($0) ?? true }.map { ($0, true) }) { $1 })
    }

    private func ask() {
        let open = (companies ?? []).filter { answers?[$0.id] != true }
        names = open.isEmpty || !open.allSatisfy(\.isCertain) ? nil : open.map(\.name)
        isAsking = true
    }

    private func save(_ given: [String: Bool]) {
        answers = given
        store.set(given, forKey: key)
    }
}

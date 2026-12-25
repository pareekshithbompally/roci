import Client
import Foundation
import Observation
import UI

/// Settings › Personalization › Skills: the list, its changes, and a file on its way in or out.
@Observable @MainActor
public final class SkillsViewModel {
    /// The user's own first, as Rust orders them.
    public private(set) var skills: [Skill] = []
    /// A chosen file, shown before it is saved.
    public var importing: SkillFile?
    /// A skill to save as a file, and its name.
    public private(set) var exporting: (file: TextFile, name: String)?
    public let saving = SaveTracker()

    let client: any BackendClient
    private var listening: Task<Void, Never>?

    public init(client: any BackendClient) {
        self.client = client
    }

    public func load() async {
        follow()
        await saving.load { skills = try await client.listSkills() }
    }

    private func follow() {
        guard listening == nil else { return }
        let changes = client.changes { $0 == .skillsChanged }
        listening = Task { [weak self] in
            for await _ in changes { await self?.refresh() }
        }
    }

    private func refresh() async {
        if let skills = try? await client.listSkills() { self.skills = skills }
    }

    /// Runs a change that the rules may refuse; returns the sentence saying why nothing was saved.
    private func change(_ work: () async throws -> SkillProblem?) async -> String? {
        var problem: SkillProblem?
        let ok = await saving.run { problem = try await work() }
        await refresh()
        if let problem { return SkillsCopy.problem(problem) }
        return ok ? nil : saving.failure
    }

    /// Runs a change that adds a skill: the one it added, or why there is none.
    private func adding(_ work: () async throws -> SkillProblem?) async -> (skill: Skill?, failure: String?) {
        var before: Set<String> = []
        let failure = await change {
            before = Set(try await client.listSkills().map(\.id))
            return try await work()
        }
        return (failure == nil ? skills.first { !before.contains($0.id) } : nil, failure)
    }

    /// Saves a new skill; returns it, or why it wasn't saved.
    public func add(_ draft: SkillDraft) async -> (skill: Skill?, failure: String?) {
        await adding { try await client.saveSkill(draft) }
    }

    public func save(_ draft: SkillDraft) async -> String? {
        await change { try await client.saveSkill(draft) }
    }

    public func setEnabled(_ skill: Skill, _ enabled: Bool) async {
        await saving.run { try await client.setSkillEnabled(id: skill.id, enabled: enabled) }
        await refresh()
    }

    /// Returns why it wasn't deleted.
    @discardableResult
    public func delete(_ skill: Skill) async -> String? {
        var refused: String?
        let ran = await saving.run {
            do {
                try await client.deleteSkill(id: skill.id)
            } catch let error as ClientError where error.code == .inUse {
                refused = SkillsCopy.inUse(error.detail)
            }
        }
        if let refused { saving.report(refused) }
        await refresh()
        return ran && refused == nil ? nil : saving.failure
    }

    /// Copies a skill as the user's own; returns the copy, or why there is none.
    @discardableResult
    public func duplicate(_ skill: Skill) async -> (skill: Skill?, failure: String?) {
        let copy = await adding { try await client.duplicateSkill(id: skill.id) }
        if let failure = copy.failure { saving.report(failure) }
        return copy
    }

    /// Reads a chosen file or folder, to show before it is saved.
    public func readFile(_ url: URL) async {
        await saving.run { importing = try await client.readSkillFile(path: url.path(percentEncoded: false)) }
        if importing == nil, saving.failure == nil { saving.report(SkillsCopy.notASkill(url.lastPathComponent)) }
    }

    public func export(_ skill: Skill) async {
        await saving.run {
            let export = try await client.exportSkill(id: skill.id)
            exporting = (
                TextFile(export.text, contentType: MeetingExport.Format.markdown.contentType), export.fileName
            )
        }
    }

    public func finishExport(failed: Bool) {
        exporting = nil
        if failed { saving.report(SkillsCopy.notExported) }
    }
}

/// The words of Skills.
enum SkillsCopy {
    static let title = String(localized: "Skills")
    static let symbol = "doc.text"
    static let slashOnly = String(localized: "Only when you pick it with @ or /")
    static let whenLabel = String(localized: "When to use it")
    static let instructionsLabel = String(localized: "Instructions")
    static let notExported = String(localized: "Couldn’t save the file.")
    static let deleteMessage = String(localized: "This can’t be undone.")
    static let ownFootnote = String(localized: "Comes with Roci. Duplicate it to make your own version.")

    /// What a new skill starts with: a guide, not a form.
    static let outline = String(localized: "Goal\n\n\nSteps\n1. \n\nResult\n\n\nWhen to stop\n")

    static func count(_ count: Int) -> String {
        count == 1 ? String(localized: "1 skill") : String(localized: "\(count) skills")
    }

    static func from(_ source: Skill.Source) -> String {
        switch source {
        case .app: String(localized: "Roci")
        case .user: String(localized: "You")
        }
    }

    static func deleteQuestion(_ skill: Skill) -> String { String(localized: "Delete “\(skill.name)”?") }

    /// `users`: "in use by Weekly Review", as Rust names them.
    static func inUse(_ users: String) -> String {
        String(localized: "This skill can’t be deleted: it is \(users). Change or delete that routine first.")
    }

    static func notASkill(_ name: String) -> String {
        String(localized: "“\(name)” isn’t a skill. Choose a SKILL.md file, or the folder it is in.")
    }

    static func problem(_ problem: SkillProblem) -> String {
        switch problem {
        case .needsNameAndInstructions: String(localized: "A skill needs a name and instructions.")
        case .nameTooLong(let max): String(localized: "A name holds at most \(max) characters.")
        case .descriptionTooLong(let max): String(localized: "When to use it holds at most \(max) characters.")
        case .instructionsTooLong(let max): String(localized: "Instructions hold at most \(max) characters.")
        case .nameTaken(let name): String(localized: "There is already a skill called “\(name)”.")
        case .tooMany(let max): String(localized: "You can keep at most \(max) skills of your own.")
        }
    }

    /// What an imported skill leaves behind; nil: nothing.
    static func leftOut(_ file: SkillFile) -> String? {
        let scripts =
            file.scripts == 1 ? String(localized: "1 script") : String(localized: "\(file.scripts) scripts")
        let files = file.files == 1 ? String(localized: "1 other file") : String(localized: "\(file.files) other files")
        return switch (file.scripts, file.files) {
        case (0, 0): nil
        case (0, _):
            String(
                localized: "It comes with \(files). Only its instructions are imported, so it may not work fully.")
        case (_, 0):
            String(
                localized:
                    "It comes with \(scripts). Roci can’t run scripts, so only its instructions are imported and it may not work fully."
            )
        default:
            String(
                localized:
                    "It comes with \(scripts) and \(files). Roci can’t run scripts, so only its instructions are imported and it may not work fully."
            )
        }
    }
}

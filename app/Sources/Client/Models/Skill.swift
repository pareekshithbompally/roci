/// A document that says how to do a job, picked by chat from its description or by the user with "@" or "/".
public struct Skill: Sendable, Hashable, Identifiable {
    /// Whose it is; the app's own can be turned off, not edited or deleted.
    public enum Source: Sendable, Hashable { case app, user }

    public var id: String
    public var name: String
    /// What it does and when to use it; empty: only "@" and "/" offer it.
    public var description: String
    /// What it does, for people to read.
    public var purpose: String
    public var body: String
    public var source: Source
    public var enabled: Bool

    public init(
        id: String, name: String, description: String = "", purpose: String? = nil, body: String,
        source: Source = .user, enabled: Bool = true
    ) {
        self.id = id
        self.name = name
        self.description = description
        self.purpose = purpose ?? description
        self.body = body
        self.source = source
        self.enabled = enabled
    }
}

/// A skill's words, as a proposal has them.
public struct SkillText: Sendable, Hashable {
    public var name: String
    public var description: String
    public var body: String

    public init(name: String, description: String, body: String) {
        self.name = name
        self.description = description
        self.body = body
    }
}

/// A skill to save: a new one (nil id) or an edit; `meta` is an imported one's other fields.
public struct SkillDraft: Sendable, Hashable {
    public var id: String?
    public var name: String
    public var description: String
    public var body: String
    public var meta: String?

    public init(id: String? = nil, name: String, description: String, body: String, meta: String? = nil) {
        self.id = id
        self.name = name
        self.description = description
        self.body = body
        self.meta = meta
    }
}

/// Why a skill wasn't saved.
public enum SkillProblem: Sendable, Hashable {
    case needsNameAndInstructions
    case nameTooLong(max: Int)
    case descriptionTooLong(max: Int)
    case instructionsTooLong(max: Int)
    case nameTaken(String)
    case tooMany(max: Int)
}

/// A chosen skill file, read but not saved: the skill, and how many files beside it are left out.
public struct SkillFile: Sendable, Hashable, Identifiable {
    public var id: String { draft.name }
    public var draft: SkillDraft
    public var scripts: Int
    public var files: Int

    public init(draft: SkillDraft, scripts: Int = 0, files: Int = 0) {
        self.draft = draft
        self.scripts = scripts
        self.files = files
    }
}

/// A skill as a file to save: its name without an extension, and its text.
public struct SkillExport: Sendable, Hashable {
    public var fileName: String
    public var text: String

    public init(fileName: String, text: String) {
        self.fileName = fileName
        self.text = text
    }
}

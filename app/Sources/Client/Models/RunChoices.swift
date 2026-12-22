/// What one run of a meeting does its own way; nil: as Settings and its calendar event have it.
public struct RunChoices: Sendable, Hashable {
    /// The first step's model.
    public var model: ModelRef?
    /// The languages spoken in it (ISO 639-1).
    public var languages: [String]?
    /// Who and what it names, spelled right, the likeliest first.
    public var names: [String]?
    /// What to change in the summary.
    public var note: String?

    public init(
        model: ModelRef? = nil, languages: [String]? = nil, names: [String]? = nil, note: String? = nil
    ) {
        self.model = model
        self.languages = languages
        self.names = names
        self.note = note
    }
}

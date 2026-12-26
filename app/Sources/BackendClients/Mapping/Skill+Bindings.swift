import Bindings
import Client

extension Skill {
    init(_ v: Bindings.Skill) {
        self.init(
            id: v.id, name: v.name, description: v.description, purpose: v.purpose, body: v.body,
            source: Source(v.source), enabled: v.enabled)
    }
}

extension Skill.Source {
    init(_ v: Bindings.SkillSource) {
        self =
            switch v {
            case .app: .app
            case .user: .user
            }
    }
}

extension SkillText {
    init(_ v: Bindings.SkillText) {
        self.init(name: v.name, description: v.description, body: v.body)
    }
}

extension SkillDraft {
    init(_ v: Bindings.SkillDraft) {
        self.init(id: v.id, name: v.name, description: v.description, body: v.body, meta: v.meta)
    }

    var bindings: Bindings.SkillDraft {
        .init(id: id, name: name, description: description, body: body, meta: meta)
    }
}

extension SkillProblem {
    init(_ v: Bindings.SkillProblem) {
        self =
            switch v {
            case .needsNameAndInstructions: .needsNameAndInstructions
            case .nameTooLong(let max): .nameTooLong(max: Int(max))
            case .descriptionTooLong(let max): .descriptionTooLong(max: Int(max))
            case .instructionsTooLong(let max): .instructionsTooLong(max: Int(max))
            case .nameTaken(let name): .nameTaken(name)
            case .tooMany(let max): .tooMany(max: Int(max))
            }
    }
}

extension SkillFile {
    init(_ v: Bindings.SkillFile) {
        self.init(draft: SkillDraft(v.draft), scripts: Int(v.scripts), files: Int(v.files))
    }
}

extension SkillExport {
    init(_ v: Bindings.SkillExport) {
        self.init(fileName: v.fileName, text: v.text)
    }
}

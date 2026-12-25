import SwiftUI
import UI

/// The skill a routine runs, in its card: its name, a link when the skill can be read.
struct SkillFact: View {
    let name: String
    let onOpen: (() -> Void)?

    var body: some View {
        if let onOpen {
            CardFact(RoutinesCopy.skill) {
                Button(name, action: onOpen).buttonStyle(.textLink).help(RoutinesCopy.showSkill)
            }
        } else {
            CardFact(RoutinesCopy.skill, name)
        }
    }
}

#Preview("Skill fact") {
    ContentCard {
        SkillFact(name: "Morning Plan") {}
        SkillFact(name: "A deleted skill", onOpen: nil)
    }
    .frame(width: Layout.chatColumn)
    .padding()
}

import Foundation

/// What the app calls its own tools, wherever one is switched, granted or missing.
enum ToolWords {
    /// By the name Rust knows it by.
    static func name(_ key: String) -> String {
        names[key] ?? key.replacingOccurrences(of: "_", with: " ")
    }

    /// How many of a group's tools are on: "Off", "2 of 6 on".
    static func state(on: Int, of count: Int) -> String {
        on == 0 ? String(localized: "Off") : String(localized: "\(on) of \(count) on")
    }

    /// A connected app's tool that changes something there.
    static let writes = String(localized: "Writes")

    private static let names = [
        "roci_knowledge": String(localized: "Meetings & Chats"),
        "roci_todo": String(localized: "To-dos"),
        "roci_memory": String(localized: "Memory"),
        "roci_people": PeopleCopy.title,
        "roci_settings": String(localized: "Settings"),
        "roci_skill": SkillsCopy.title,
        "roci_routine": RoutinesCopy.title,
        "roci_image": String(localized: "Images"),
        "roci_audio": String(localized: "Audio"),
        "roci_chart": String(localized: "Charts & Tables"),
        "roci_artifact": String(localized: "Artifacts"),
        "apple_notes": String(localized: "Notes"),
        "apple_calendar": String(localized: "Calendar"),
        "web_search": String(localized: "Web Search"),
    ]
}

import Foundation

/// What one of the app's links asks for (`<scheme>://record`, `ask?q=…`, `meeting/<id>` …); Rust parses it.
public enum UrlAction: Sendable, Hashable {
    case record
    case stop
    case show
    case settings
    case ask(question: String)
    case meeting(id: String)
}

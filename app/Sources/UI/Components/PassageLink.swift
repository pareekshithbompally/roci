import Foundation

/// A link in an answer to the passage of a document it draws on (`passage:<key>`).
public enum PassageLink {
    static let scheme = "passage"

    /// The key in `url`; nil for any other link.
    public static func key(of url: URL?) -> String? {
        guard let url, url.scheme == scheme else { return nil }
        return String(url.absoluteString.dropFirst(scheme.count + 1))
    }

    /// `markdown` without its links to passages, for words copied out of the app, with the spaces before them.
    public static func strip(_ markdown: String) -> String {
        markdown.replacingOccurrences(
            of: #" *\[[^\[\]]*\]\("# + scheme + #":[^)]*\)"#, with: "", options: .regularExpression)
    }
}

extension AttributedString {
    /// Its characters as Read Aloud says them: its links to passages are left out, with the spaces before them.
    var spoken: [(character: Character, at: Index)] {
        var words: [(character: Character, at: Index)] = []
        for run in runs {
            if PassageLink.key(of: run.link) != nil {
                while words.last?.character == " " { words.removeLast() }
            } else {
                for index in characters[run.range].indices { words.append((characters[index], index)) }
            }
        }
        return words
    }
}

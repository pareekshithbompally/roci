import Foundation

/// The rules for an address in Markdown: a link's `(address "title")`, and web and email addresses written bare.
enum LinkAddress {
    enum Reading {
        case whole(URL?, end: Int)
        /// The text ends before its `)`.
        case unfinished
        case none
    }

    private static let webPrefixes = ["https://", "http://", "www."]
    /// What a link in a reply may open: the web, an email or a passage, never a file, an app or a share on the network.
    private static let safeSchemes = ["https", "http", "mailto", PassageLink.scheme]
    private static let wideStops = "，。；：！？、）」』】》”"

    /// The address after a link's `(`, and where the link ends.
    static func read(in chars: [Character], from start: Int) -> Reading {
        var index = skipSpaces(in: chars, from: start)
        guard index < chars.count else { return .unfinished }
        let isAngled = chars[index] == "<"
        if isAngled { index += 1 }
        let end = isAngled ? chars[index...].firstIndex(of: ">") : plainEnd(in: chars, from: index)
        guard let end else { return .unfinished }
        let url = URL(string: String(chars[index..<end])).flatMap {
            safeSchemes.contains($0.scheme?.lowercased() ?? "") ? $0 : nil
        }
        index = skipSpaces(in: chars, from: isAngled ? end + 1 : end)
        guard index < chars.count else { return .unfinished }
        if chars[index] == "\"" || chars[index] == "'" {
            guard let quote = chars[(index + 1)...].firstIndex(of: chars[index]) else { return .unfinished }
            index = skipSpaces(in: chars, from: quote + 1)
            guard index < chars.count else { return .unfinished }
        }
        return chars[index] == ")" ? .whole(url, end: index + 1) : .none
    }

    /// Where an address ends: at a space or the `)` that isn't its own; nil when the text ends first.
    private static func plainEnd(in chars: [Character], from start: Int) -> Int? {
        var depth = 0
        for index in start..<chars.count {
            if chars[index].isWhitespace { return index }
            if chars[index] == "(" { depth += 1 }
            guard chars[index] == ")" else { continue }
            if depth == 0 { return index }
            depth -= 1
        }
        return nil
    }

    private static func skipSpaces(in chars: [Character], from start: Int) -> Int {
        chars[start...].firstIndex { !$0.isWhitespace } ?? chars.count
    }

    /// A web or email address written bare at `start`, without the punctuation that ends its sentence.
    static func bare(in chars: [Character], at start: Int) -> ArraySlice<Character>? {
        let isWeb = webPrefixes.contains { chars[start...].starts(with: $0) }
        return isWeb ? web(in: chars, at: start) : email(in: chars, at: start)
    }

    private static func web(in chars: [Character], at start: Int) -> ArraySlice<Character> {
        var address = chars[start...].prefix { !$0.isWhitespace && !"<>`]".contains($0) && !wideStops.contains($0) }
        while let last = address.last {
            let endsSentence = "?!.,:;*_~'\"".contains(last)
            let closesOutside = last == ")" && address.count { $0 == ")" } > address.count { $0 == "(" }
            guard endsSentence || closesOutside else { break }
            address.removeLast()
        }
        return address
    }

    private static func email(in chars: [Character], at start: Int) -> ArraySlice<Character>? {
        let name = chars[start...].prefix { $0.isASCII && ($0.isWordCharacter || "._+-".contains($0)) }
        guard name.endIndex < chars.count, chars[name.endIndex] == "@" else { return nil }
        var domain = chars[(name.endIndex + 1)...].prefix { $0.isASCII && ($0.isWordCharacter || ".-".contains($0)) }
        while let last = domain.last, !last.isWordCharacter { domain.removeLast() }
        // A version isn't a domain ("react@18.2.0").
        guard let dot = domain.lastIndex(of: "."), domain[(dot + 1)...].allSatisfy(\.isLetter) else { return nil }
        return chars[start..<domain.endIndex]
    }

    /// Where `address` leads; nil when it isn't a web or email address.
    static func url(of address: ArraySlice<Character>) -> URL? {
        guard !address.isEmpty, !address.contains(where: \.isWhitespace) else { return nil }
        let text = String(address)
        if let prefix = webPrefixes.first(where: text.hasPrefix) {
            guard text.count > prefix.count else { return nil }
            return URL(string: prefix == "www." ? "http://" + text : text)
        }
        if text.hasPrefix("mailto:") { return URL(string: text) }
        guard let email = email(in: Array(address), at: 0), email.count == address.count else { return nil }
        return URL(string: "mailto:" + text)
    }

    /// Whether `start` may still grow into a web address ("ht", "https://e").
    static func mayBeWeb(_ start: ArraySlice<Character>) -> Bool {
        webPrefixes.contains { $0.starts(with: start) || start.starts(with: $0) }
    }
}

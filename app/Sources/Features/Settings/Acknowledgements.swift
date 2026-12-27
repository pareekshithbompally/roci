import Foundation

/// What Roci includes or depends on, with each project's licence, and the trademarks it names: one data file.
public struct Acknowledgements: Decodable, Sendable {
    public struct Group: Decodable, Sendable, Hashable, Identifiable {
        public let title: String
        public let description: String
        public let items: [Item]

        public var id: String { title }
    }

    public struct Item: Decodable, Sendable, Hashable, Identifiable {
        public let name: String
        public let license: String
        public let url: URL
        public let copyright: String?
        public let notice: String?
        /// The licence text shown in full (`Resources/Licences/<text>.txt`); nil names the licence only.
        public let text: String?
        /// The Mac app's alone; left out where it isn't used.
        let macOnly: Bool?

        public var id: String { name }

        /// Whose it is, and what its project asks to have said.
        var credit: String? {
            let lines = [copyright, notice].compactMap(\.self)
            return lines.isEmpty ? nil : lines.joined(separator: "\n")
        }

        /// The licence's full text, when it is one Roci carries.
        public var licenseText: String? {
            guard let text, let url = Bundle.module.url(forResource: text, withExtension: "txt") else { return nil }
            return try? String(contentsOf: url, encoding: .utf8)
        }
    }

    public let groups: [Group]
    public let trademarks: [String]

    /// The app's acknowledgements; empty if the data file is missing from the build.
    public static let bundled: Acknowledgements = {
        guard let url = Bundle.module.url(forResource: "Acknowledgements", withExtension: "json"),
            let data = try? Data(contentsOf: url),
            let value = try? JSONDecoder().decode(Acknowledgements.self, from: data)
        else { return Acknowledgements(groups: [], trademarks: []) }
        #if os(macOS)
            return value
        #else
            return value.withoutMacOnly
        #endif
    }()

    private var withoutMacOnly: Acknowledgements {
        let groups = groups.map { group in
            Group(
                title: group.title, description: group.description, items: group.items.filter { $0.macOnly != true })
        }
        return Acknowledgements(groups: groups.filter { !$0.items.isEmpty }, trademarks: trademarks)
    }
}

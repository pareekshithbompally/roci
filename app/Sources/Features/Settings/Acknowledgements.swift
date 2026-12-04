import Foundation

/// What Roci includes or depends on, with each project's licence, and the trademarks it names: one data file
/// (`Resources/Acknowledgements.json`), with the licence texts beside it in `Resources/Licences`.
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

        public var id: String { name }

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
        return value
    }()
}

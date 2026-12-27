#if os(iOS)
    import Client
    import Observation

    /// The Macs this iPhone is paired with and the one that is open. The app does what is asked of them.
    @Observable @MainActor
    public final class ComputersViewModel {
        /// By name, then key, so two of one name keep their places.
        public private(set) var paired: [PairedComputer] = []
        /// The public key of the one open.
        public private(set) var opened: String?
        /// More than one, so which is open has to be said and can be changed.
        var isChoice: Bool { paired.count > 1 }
        public var isPairing = false
        /// Why the last change didn't happen.
        public var failure: String?

        /// Opens another of `paired`.
        @ObservationIgnored public var onOpen: (PairedComputer) -> Void = { _ in }
        /// Pairs with the Mac whose code holds the link, and opens it.
        @ObservationIgnored public var onPair: (String) -> Void = { _ in }
        /// Forgets the open one, with everything kept from it.
        @ObservationIgnored public var onRemove: () -> Void = {}

        public init() {}

        public func show(_ paired: [PairedComputer], opened: String?) {
            self.paired = paired.sorted { ($0.name, $0.key) < ($1.name, $1.key) }
            self.opened = opened
        }

        /// What a Mac's turn waits for: the words belong to the open one.
        public nonisolated static let finishFirst = String(localized: "Finish dictating or talking first.")
    }
#endif

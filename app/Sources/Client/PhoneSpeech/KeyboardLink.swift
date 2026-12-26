#if os(iOS)
    import Foundation
    import notify

    /// What the app and its keyboard tell each other, through the folder iOS lets them share; each write wakes the other.
    @MainActor
    public struct KeyboardLink {
        /// What the keyboard asks for, each about its own `job`: one press of its microphone key.
        public struct Request: Codable, Equatable, Sendable {
            public enum Act: String, Codable, Sendable { case start, finish, cancel }
            public let act: Act
            public let job: String
            let sentAt: Date

            public init(_ act: Act, job: String) {
                self.act = act
                self.job = job
                sentAt = .now
            }

            /// Old enough that the user has moved on: the app was asleep when it was sent.
            var isLate: Bool { sentAt.timeIntervalSinceNow < -KeyboardLink.handoffLimit }
        }

        /// Where the keyboard's job stands, and until when the app can start one from the background.
        public struct Status: Codable, Equatable, Sendable {
            public enum Stage: String, Codable, Sendable { case starting, recording, transcribing, done, empty, failed }
            public var job: String?
            public var stage: Stage?
            public var since: Date
            public var micOpenUntil: Date?
            /// Each time it is told differs, so the keyboard can tell that the app answered.
            fileprivate(set) var toldAt = Date.distantPast

            public init(job: String? = nil, stage: Stage? = nil, since: Date = .now, micOpenUntil: Date? = nil) {
                self.job = job
                self.stage = stage
                self.since = since
                self.micOpenUntil = micOpenUntil
            }

            public var isMicOpen: Bool { micOpenUntil.map { $0 > .now } ?? false }
            public var isRunning: Bool { stage == .starting || stage == .recording || stage == .transcribing }
        }

        private struct Words: Codable {
            let job: String
            let text: String
            let at: Date
        }

        private enum Key: String { case request, status, words, job, fullAccess }

        /// How long a request is worth answering.
        nonisolated static let handoffLimit: TimeInterval = 10
        /// How long words wait for the user to come back to where they were dictating.
        private static let wordsLimit: TimeInterval = 300
        /// The page of the app that takes a job, in a link of its own scheme.
        private static let page = "dictate"

        private let group: String
        private let shared: UserDefaults

        /// `group`: the App Group; nil when this process can't use it.
        public init?(group: String) {
            guard let shared = UserDefaults(suiteName: group) else { return nil }
            self.group = group
            self.shared = shared
        }

        // MARK: The keyboard's side

        /// Asks the app, when it runs, for `request`.
        public func send(_ request: Request) {
            write(request, .request)
            shared.set(request.job, forKey: Key.job.rawValue)
            notify_post(channel(.request))
        }

        /// The link that opens the app to take `job`.
        public func makeLink(scheme: String, job: String) -> URL? {
            shared.set(job, forKey: Key.job.rawValue)
            return URL(string: "\(scheme)://\(Self.page)?job=\(job)")
        }

        /// The job the keyboard asked for last: iOS may have ended the keyboard since.
        public var lastJob: String? { shared.string(forKey: Key.job.rawValue) }

        public func forgetJob() { shared.removeObject(forKey: Key.job.rawValue) }

        /// `job`'s words, once: they are gone from here afterwards.
        public func takeWords(job: String) -> String? {
            guard let words: Words = read(.words), words.job == job else { return nil }
            shared.removeObject(forKey: Key.words.rawValue)
            return words.at.timeIntervalSinceNow > -Self.wordsLimit ? words.text : nil
        }

        /// The keyboard ran and could write here, which it can only with Full Access.
        public func noteFullAccess() {
            guard !hasFullAccess else { return }
            shared.set(true, forKey: Key.fullAccess.rawValue)
            notify_post(channel(.fullAccess))
        }

        public var status: Status { read(.status) ?? Status() }
        /// Each change of `status`, and of the words waiting.
        public func statusChanges() -> AsyncStream<Void> { changes(.status) }

        // MARK: The app's side

        /// What the keyboard asked last, once; nil when it was too long ago.
        public func takeRequest() -> Request? {
            guard let request: Request = read(.request) else { return nil }
            shared.removeObject(forKey: Key.request.rawValue)
            return request.isLate ? nil : request
        }
        public func requests() -> AsyncStream<Void> { changes(.request) }

        /// The job in a link made by `makeLink`; nil for any other link.
        public static func readJob(from link: URL) -> String? {
            guard link.host() == page else { return nil }
            let items = URLComponents(url: link, resolvingAgainstBaseURL: false)?.queryItems
            return items?.first { $0.name == "job" }?.value
        }

        public func publish(_ status: Status) {
            var status = status
            status.toldAt = .now
            write(status, .status)
            notify_post(channel(.status))
        }

        /// Leaves `job`'s words for the keyboard; the status that follows says they are there.
        public func leaveWords(_ text: String, job: String) { write(Words(job: job, text: text, at: .now), .words) }
        /// Words nobody came back for.
        public func dropWords() { shared.removeObject(forKey: Key.words.rawValue) }

        /// The keyboard has run with Full Access; iOS tells the app nothing else about it.
        public var hasFullAccess: Bool { shared.bool(forKey: Key.fullAccess.rawValue) }
        public func fullAccessChanges() -> AsyncStream<Void> { changes(.fullAccess) }

        // MARK: Storage

        private func channel(_ key: Key) -> String { "\(group).\(key.rawValue)" }

        private func read<Value: Decodable>(_ key: Key) -> Value? {
            shared.data(forKey: key.rawValue).flatMap { try? JSONDecoder().decode(Value.self, from: $0) }
        }

        private func write(_ value: some Encodable, _ key: Key) {
            guard let data = try? JSONEncoder().encode(value) else { return }
            shared.set(data, forKey: key.rawValue)
            // The other side reads as soon as it is woken, so this must have arrived.
            shared.synchronize()
        }

        private func changes(_ key: Key) -> AsyncStream<Void> {
            let name = channel(key)
            return AsyncStream(bufferingPolicy: .bufferingNewest(1)) { continuation in
                var token = NOTIFY_TOKEN_INVALID
                notify_register_dispatch(name, &token, .main) { _ in continuation.yield() }
                continuation.onTermination = { [token] _ in notify_cancel(token) }
            }
        }
    }
#endif

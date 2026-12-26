#if os(iOS)
    import Foundation

    /// What iOS does for dictating, implemented by the app.
    @MainActor
    public protocol PhoneSpeechSystem: AnyObject {
        var microphone: PhonePermission { get }
        func askForMicrophone() async -> Bool
        /// The keyboard is on in iOS's settings.
        var isKeyboardAdded: Bool { get }
        /// Opens this app's page in iOS's settings.
        func openSettings()
        func copy(_ text: String)
        /// Roci is on screen.
        var isInFront: Bool { get }

        /// Keeps the app running until `endWork`, for as long as iOS allows, so words are finished after it leaves the screen.
        func beginWork()
        func endWork()

        /// Shows, changes or (nil) ends what stands on the Lock Screen and in the Dynamic Island.
        func show(_ activity: PhoneSpeechActivity?)
    }

    public enum PhonePermission: Sendable { case notAsked, allowed, refused }

    /// The dictation or open microphone that iOS shows outside the app.
    public struct PhoneSpeechActivity: Codable, Hashable, Sendable {
        public enum Stage: String, Codable, Sendable { case starting, listening, transcribing, micOpen }
        public var stage: Stage
        /// When it began; for `micOpen`, when the microphone closes.
        public var at: Date

        public init(stage: Stage, at: Date) {
            self.stage = stage
            self.at = at
        }
    }
#endif

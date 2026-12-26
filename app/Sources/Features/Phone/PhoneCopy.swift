#if os(iOS)
    import Foundation
    import UI

    /// The iPhone app's own words.
    enum PhoneCopy {
        static let chats = String(localized: "Chats")
        static let settings = String(localized: "Settings")
        static func ask(appName: String) -> String { String(localized: "Ask \(appName)") }
        static let copied = String(localized: "Copied")
        static let searchChats = String(localized: "Search chats")
        static let noChatsMatch = String(localized: "No chats match")
        static let searchNeedsMac = String(localized: "Search needs your Mac")
        static let searchesLater = String(localized: "It runs when your Mac can be reached.")
        static let scan = String(localized: "Pair with QR Code")
        static let pairing = String(localized: "Pairing…")
        static let scanAgain = String(localized: "Scan Again")
        static let headline = String(localized: "Your chats and dictation, in your pocket.")
        static let getStarted = String(localized: "Get Started")
        static let noChats = String(localized: "Start one here, or on your Mac.")
        static let unpair = String(localized: "Unpair This iPhone")
        static let unpairQuestion = String(localized: "Unpair this iPhone?")
        static let unpairAction = String(localized: "Unpair")
        static let unpairNote = String(
            localized:
                "Unpairing erases what was saved here from your Mac. Nothing on your Mac changes, and dictations it hasn’t got yet stay."
        )
        static let deleteMessage = String(localized: "It’s deleted on your Mac too. This can’t be undone.")

        /// A page only the Mac has.
        static func onTheMac(appName: String, computer: String) -> String {
            String(localized: "Open this in \(appName) on \(computer)")
        }

        /// One thing to do, with a quiet line under it where it needs one.
        struct Step {
            let title: String
            let detail: String?

            init(_ title: String, detail: String? = nil) {
                self.title = title
                self.detail = detail
            }
        }

        /// Under the headline: what it needs.
        static func connect(appName: String) -> String {
            String(localized: "Connect to \(appName) on your Mac to get started.")
        }

        /// Where the code is, under the camera.
        static func whereTheCodeIs(appName: String) -> String {
            String(localized: "On your Mac, open \(appName) › Settings › iPhone")
        }

        /// How the Mac stands, in Settings: as now, or when it last answered; nil until it has.
        static func presence(isConnected: Bool, lastConnected: Date?) -> String? {
            if isConnected { return String(localized: "Connected now") }
            return lastConnected.map { String(localized: "Last connected: \(SharedCopy.when($0))") }
        }

        static let connected = String(localized: "Connected")
        static let connecting = String(localized: "Connecting…")
        static let setUp = String(localized: "Set Up")
        static func mustBeAwake(appName: String) -> String {
            String(localized: "Your Mac must be awake with \(appName) open.")
        }

        // What isn't saved here, while the Mac can't be reached.
        static let noChatHere = String(localized: "This chat isn’t on your iPhone")
        static let noArtifactHere = String(localized: "This artifact isn’t on your iPhone")
        static let opensLater = String(localized: "It opens when your Mac can be reached.")

        static func awayTitle(appName: String) -> String { String(localized: "Use \(appName) Away from Home") }
        static let awayMessage = String(localized: "Privately links your devices")
        static let then = String(localized: "Then")

        static func awaySteps(appName: String) -> [Step] {
            [
                .init(String(localized: "Set it up on your Mac")),
                .init(
                    String(localized: "Turn it on here"), detail: String(localized: "Sign in with the same account")),
                .init(
                    String(localized: "Open \(appName) once on home Wi-Fi"),
                    detail: String(localized: "No need to pair again")),
            ]
        }
    }
#endif

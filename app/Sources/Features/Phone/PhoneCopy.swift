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
        static func headline(appName: String) -> String { String(localized: "\(appName) in your pocket") }
        static let getStarted = String(localized: "Get Started")
        static let dictateHere = String(localized: "Dictate on This iPhone")
        static let trySample = String(localized: "Try a Sample")
        static let sample = String(localized: "Sample data, nothing is sent")
        static let leaveSample = String(localized: "Leave")
        static let leaveTheSample = String(localized: "Leave the Sample")
        static let noChats = String(localized: "Start one here, or on your Mac.")

        // The Macs.
        static let yourMacs = String(localized: "Your Macs")
        static let pairAnother = String(localized: "Pair Another Mac…")
        static func leaveQuestion(_ computer: String) -> String { String(localized: "Leave \(computer)?") }
        static let leaveAnyway = String(localized: "Leave")
        static let leaveNote = String(
            localized: "What you’ve typed and not sent is lost, and so may be the end of a reply still being written.")
        static func remove(_ computer: String) -> String { String(localized: "Remove “\(computer)”") }
        static func removeQuestion(_ computer: String) -> String { String(localized: "Remove “\(computer)”?") }
        static let removeAction = String(localized: "Remove")
        /// `waiting`: how many dictations it hasn't got yet.
        static func removeNote(waiting: Int) -> String {
            let erased = String(
                localized: "This erases what was saved here from this Mac. Nothing on the Mac changes.")
            guard waiting > 0 else { return erased }
            let kept =
                waiting == 1
                ? String(localized: "1 dictation it hasn’t got yet stays on this iPhone.")
                : String(localized: "\(waiting) dictations it hasn’t got yet stay on this iPhone.")
            return "\(erased) \(kept)"
        }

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

        // The question about the AI companies.
        static let aiCompanies = String(localized: "AI Companies")
        static func companiesUsed(_ names: [String]?) -> String {
            guard let names else { return String(localized: "Your Mac may use AI companies") }
            return String(localized: "Your Mac uses \(names.formatted(.list(type: .and)))")
        }
        static func companiesNote(appName: String) -> String {
            String(
                localized:
                    "What you ask or say in \(appName) may go to them to be answered or written down. Without this you can still read your chats and dictate on this iPhone."
            )
        }
        static let allow = String(localized: "Continue")
        static let notNow = String(localized: "Not Now")

        /// Under the headline: what it needs.
        static func connect(appName: String) -> String {
            String(localized: "Connect to \(appName) on your Mac")
        }

        /// Where the code is, under the camera.
        static func whereTheCodeIs(appName: String) -> String {
            String(localized: "On your Mac: \(appName) › Settings › iPhone")
        }

        /// How the Mac stands, in Settings: as now, or when it last answered; nil until it has.
        static func presence(isConnected: Bool, lastConnected: Date?) -> String? {
            if isConnected { return SharedCopy.connected }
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

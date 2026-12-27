#if os(iOS)
    import UI

    /// What Away from Home says, in Settings and in its sheet.
    enum AwayCopy {
        static let title = SharedCopy.awayFromHome

        // Its row in Settings.
        static func standing(_ standing: AwayViewModel.Standing) -> String {
            switch standing {
            case .notSetUp: String(localized: "Not set up")
            case .checking: checking
            case .failed: String(localized: "Doesn’t work yet")
            case .works: String(localized: "Works")
            case .inUse: String(localized: "In use now")
            case .unknown: String(localized: "Through Tailscale")
            }
        }
        /// How the Mac is connected now, on its own line.
        static func connected(isAway: Bool) -> String {
            isAway ? String(localized: "Connected through Tailscale") : String(localized: "Connected on this Wi-Fi")
        }

        // Its sheet.
        static func headline(appName: String) -> String { String(localized: "Use \(appName) anywhere") }
        static let what = String(
            localized: "Tailscale is a separate app that links your iPhone and Mac privately. Set it up once.")
        static let works = String(localized: "It works away from home")
        static func switches(appName: String) -> String {
            String(localized: "\(appName) switches by itself when you leave your Wi-Fi.")
        }
        static let on = String(localized: "On")
        static func onDevice(_ name: String) -> String { String(localized: "Tailscale on \(name)") }
        static let onThisPhone = String(localized: "Tailscale on this iPhone")
        static func openOnMac(appName: String) -> String {
            String(localized: "Open \(appName)’s Settings › iPhone on your Mac")
        }
        static let getIt = String(localized: "Get it, then sign in with the same account")
        static let checking = String(localized: "Checking…")
        static func reach(_ computer: String, state: StepState) -> String {
            switch state {
            case .waiting, .working: String(localized: "Reach \(computer) through it")
            case .done: String(localized: "Reached \(computer) through it")
            case .failed: String(localized: "Can’t reach \(computer) through it")
            }
        }
        static func reachDetail(_ standing: AwayViewModel.Standing) -> String? {
            switch standing {
            case .checking: checking
            case .failed: String(localized: "Use the same Tailscale account on both")
            case .unknown: String(localized: "Checked once your Mac is connected")
            case .notSetUp, .works, .inUse: nil
            }
        }
    }
#endif

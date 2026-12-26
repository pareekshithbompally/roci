#if os(iOS)
    import Client
    import Foundation

    /// The iPhone app's own words.
    enum PhoneCopy {
        static let chats = String(localized: "Chats")
        static let settings = String(localized: "Settings")
        static let scan = String(localized: "Scan Code")
        static let pairing = String(localized: "Pairing…")
        static let privacy = String(localized: "The connection to your Mac is private and encrypted.")
        static let tagline = String(localized: "Your meeting notes and chat, from your Mac.")
        static let noChats = String(localized: "Start one here, or on your Mac.")
        static let unpair = String(localized: "Unpair This iPhone")
        static let unpairNote = String(
            localized: "Unpairing removes the chats kept on this iPhone. Nothing on your Mac changes.")
        static let deleteMessage = String(localized: "It’s deleted on your Mac too. This can’t be undone.")

        /// A page only the Mac has.
        static func onTheMac(appName: String, computer: String) -> String {
            String(localized: "Open this in \(appName) on \(computer)")
        }

        static func steps(appName: String) -> [String] {
            [
                String(localized: "Open \(appName) on your Mac"), String(localized: "Go to Settings › iPhone"),
                String(localized: "Scan the code it shows"),
            ]
        }

        /// How the connection stands, in Settings.
        static func state(_ state: ConnectionState) -> String {
            switch state {
            case .connecting: String(localized: "Connecting…")
            case .connected: String(localized: "Connected")
            case .unreachable: String(localized: "Can’t be reached")
            case .unpaired: String(localized: "Not paired")
            case .deviceOutdated, .computerOutdated: String(localized: "Update needed")
            }
        }

        /// The line above a screen while the Mac can't be used; nil while all is well or only just connecting.
        static func problem(_ state: ConnectionState, computer: String) -> String? {
            switch state {
            case .connecting, .connected: nil
            case .unreachable: String(localized: "Can’t reach \(computer) · trying again")
            case .unpaired: String(localized: "\(computer) no longer knows this iPhone. Pair it again in Settings.")
            case .deviceOutdated: String(localized: "Update the app on this iPhone to use \(computer)")
            case .computerOutdated: String(localized: "Update the app on \(computer)")
            }
        }
    }
#endif

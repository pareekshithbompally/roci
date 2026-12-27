import Client

/// The network an iPhone is on, as far as reaching its Mac goes.
public enum NetworkAccess: Sendable, Hashable, CaseIterable {
    case none
    case cellular
    /// Wi-Fi or a cable: perhaps the Mac's own.
    case local
}

/// Why the iPhone can't use its Mac: the one place that decides it, words it and says what helps.
enum ConnectionProblem: Hashable, CaseIterable {
    case offline
    /// On mobile data, and Tailscale is off on the Mac or on this iPhone.
    case onlyAtHome
    case unreachable
    case unpaired
    case deviceOutdated
    case computerOutdated

    /// What a notice's button does.
    enum Remedy: Hashable {
        case tryAgain
        case showAwaySetup
        case pairAgain
    }

    /// `worksAway`: the Mac can be reached from any network (`AwayViewModel.mayWork`); nil until known. No problem while connected, or while it may yet connect.
    init?(_ connection: ConnectionState, network: NetworkAccess, worksAway: Bool?) {
        switch connection {
        case .unpaired: self = .unpaired
        case .deviceOutdated: self = .deviceOutdated
        case .computerOutdated: self = .computerOutdated
        case .connecting, .connected, .unreachable:
            if network == .none {
                self = .offline
            } else if connection == .connected {
                return nil
            } else if network == .cellular, worksAway == false {
                self = .onlyAtHome
            } else if connection == .unreachable {
                self = .unreachable
            } else {
                return nil
            }
        }
    }

    /// The Mac is away, so what isn't here opens once it is back; the others need the user.
    var passes: Bool {
        switch self {
        case .offline, .onlyAtHome, .unreachable: true
        case .unpaired, .deviceOutdated, .computerOutdated: false
        }
    }

    func title(appName: String, computer: String) -> String {
        switch self {
        case .offline: String(localized: "You’re offline")
        case .onlyAtHome: String(localized: "Only works at home")
        case .unreachable: String(localized: "Can’t reach \(computer)")
        case .unpaired: String(localized: "Not paired any more")
        case .deviceOutdated: String(localized: "\(appName) needs an update")
        case .computerOutdated: String(localized: "Update \(appName) on \(computer)")
        }
    }

    var remedy: Remedy? {
        switch self {
        case .onlyAtHome: .showAwaySetup
        case .unreachable: .tryAgain
        case .unpaired: .pairAgain
        case .offline, .deviceOutdated, .computerOutdated: nil
        }
    }
}

extension ConnectionProblem.Remedy {
    var title: String {
        switch self {
        case .tryAgain: SharedCopy.tryAgain
        case .showAwaySetup: String(localized: "How to Fix")
        case .pairAgain: String(localized: "Pair Again")
        }
    }
}

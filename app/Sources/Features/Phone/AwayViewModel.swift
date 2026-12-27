import Client
import Observation
import UI

/// Whether this iPhone reaches its Mac away from home: three things that have to be true, the last one really tried.
@Observable @MainActor
public final class AwayViewModel {
    /// What decides it, as things stand.
    struct Facts: Equatable {
        /// Tailscale is on: on the Mac, as it last said (nil until it has), and on this iPhone.
        var isOnComputer: Bool?
        var isOnPhone = false
        var isConnected = false
        /// The connection there is goes through Tailscale.
        var isInUse = false

        /// Everything is there to try it.
        var canTry: Bool { isOnComputer == true && isOnPhone && isConnected && !isInUse }
    }

    enum Standing: Hashable {
        case notSetUp, checking, failed, works, inUse
        /// The Mac isn't connected, so it can't be tried now.
        case unknown
    }

    private(set) var facts = Facts()
    /// What the last try found; nil before the first.
    private var found: Bool?
    private var trying: Task<Void, Never>?
    private let link: any ComputerLink

    init(link: any ComputerLink) { self.link = link }

    /// Whether the Mac can be reached from any network, as far as is known without trying; nil until the Mac has said.
    var mayWork: Bool? { facts.isOnPhone ? facts.isOnComputer : false }

    var standing: Standing {
        if facts.isInUse { return .inUse }
        if facts.isOnComputer != true || !facts.isOnPhone { return .notSetUp }
        if let found { return found ? .works : .failed }
        return trying == nil ? .unknown : .checking
    }

    /// Takes in how things stand now. What has changed is tried again; what failed waits for `retry` or a tap.
    func follow(_ facts: Facts) {
        if facts != self.facts {
            self.facts = facts
            stop()
        }
        if found == nil { tryNow() }
    }

    /// The app came back or the network changed: what failed may work now.
    func retry() {
        if standing == .failed { tryNow() }
    }

    /// Reaches the Mac through Tailscale, once at a time.
    func tryNow() {
        guard trying == nil, facts.canTry else { return }
        found = nil
        trying = Task { [link] in
            let isReached = await link.checkAway()
            guard !Task.isCancelled else { return }
            (found, trying) = (isReached, nil)
        }
    }

    func stop() {
        trying?.cancel()
        (found, trying) = (nil, nil)
    }

    // MARK: The three steps

    var onComputer: StepState { facts.isInUse || facts.isOnComputer == true ? .done : .waiting }
    var onPhone: StepState { facts.isInUse || facts.isOnPhone ? .done : .waiting }
    var reached: StepState {
        switch standing {
        case .works, .inUse: .done
        case .checking: .working
        case .failed: .failed
        case .notSetUp, .unknown: .waiting
        }
    }
}

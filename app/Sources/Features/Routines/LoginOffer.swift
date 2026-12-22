import Foundation
import Observation
import SwiftUI
import UI

/// Offers Open at Login once, when the first routine is turned on.
@Observable @MainActor
public final class LoginOffer {
    public private(set) var isShown = false
    private let system: any SystemServices
    private let defaults: UserDefaults
    private static let offeredKey = "routines.offeredOpenAtLogin"

    public init(system: any SystemServices, defaults: UserDefaults = .standard) {
        self.system = system
        self.defaults = defaults
    }

    /// A routine was turned on.
    func offer() {
        guard !defaults.bool(forKey: Self.offeredKey), !system.opensAtLogin else { return }
        defaults.set(true, forKey: Self.offeredKey)
        isShown = true
    }

    func accept() {
        try? system.setOpensAtLogin(true)
        isShown = false
    }

    func dismiss() {
        isShown = false
    }
}

extension EnvironmentValues {
    /// The window's one offer; nil in a preview without a shell.
    @Entry var loginOffer: LoginOffer?
}

/// The offer, in the page the routine was turned on from; nothing when there is none.
struct LoginOfferNotice: View {
    @Environment(\.loginOffer) private var offer

    var body: some View {
        if let offer, offer.isShown {
            Notice(
                RoutinesCopy.loginTitle, message: RoutinesCopy.loginMessage, systemImage: RoutinesCopy.symbol,
                action: PageAction(RoutinesCopy.loginAccept, action: offer.accept),
                secondaryAction: PageAction(SharedCopy.notNow, action: offer.dismiss))
        }
    }
}

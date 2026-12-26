#if os(macOS)
    import Bindings
    import Client
    import Foundation

    extension PairedDevice {
        init(_ value: Bindings.PairedDevice) {
            self.init(
                id: value.id, name: value.name, pairedAt: Date(unixMs: value.pairedAt),
                lastSeenAt: Date(unixMs: value.lastSeenAt))
        }
    }

    extension PairingInvite {
        init(_ value: Bindings.PairingInvite) {
            self.init(link: value.link, expiresAt: Date(unixMs: value.expiresAt))
        }
    }
#endif

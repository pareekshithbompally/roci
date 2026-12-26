#if os(iOS)
    import Bindings
    import Client
    import Foundation

    /// Pairing this device with a computer, from the code it shows.
    public enum DevicePairing {
        /// A new private key for this device, to keep in its secure storage.
        public static func makeDeviceKey() throws -> Data {
            try ClientError.mapping { try Bindings.makeDeviceKey() }
        }

        /// Uses `link`, scanned or opened with the app's own `scheme`; returns the computer this device is now paired with.
        @concurrent public static func pair(link: String, scheme: String, deviceKey: Data, deviceName: String)
            async throws -> PairedComputer
        {
            try await ClientError.mapping {
                let invite = try readInvite(link: link, scheme: scheme)
                try await pairDevice(key: deviceKey, invite: invite, deviceName: deviceName)
                return PairedComputer(name: invite.computerName, key: invite.computerKey, addresses: invite.addresses)
            }
        }
    }
#endif

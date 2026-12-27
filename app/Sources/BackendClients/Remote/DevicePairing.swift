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

        /// The public key of the computer whose code `link` is, before pairing with it.
        public static func readComputerKey(link: String, scheme: String) throws -> String {
            try ClientError.mapping { try readInvite(link: link, scheme: scheme).computerKey }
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

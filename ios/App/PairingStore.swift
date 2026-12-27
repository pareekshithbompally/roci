import Client
import Foundation
import Security

/// The Macs this iPhone is paired with, each an item of its own in the Keychain (this iPhone only, never in a backup or
/// iCloud), and which one was opened last.
struct PairingStore {
    struct Pairing: Codable {
        /// This iPhone's own key for that Mac alone.
        var deviceKey: Data
        var computer: PairedComputer
    }

    /// The one item's account, from when an iPhone had one Mac.
    private static let firstAccount = "computer"
    private static let openedKey = "openComputer"

    /// The public key of the Mac opened last.
    var opened: String? {
        get { UserDefaults.standard.string(forKey: Self.openedKey) }
        nonmutating set { UserDefaults.standard.set(newValue, forKey: Self.openedKey) }
    }

    /// Every pairing that can be read; one that can't is left as it is.
    func list() throws -> [Pairing] {
        try renameFirst()
        var found: CFTypeRef?
        let query = service.merging([kSecReturnData: true, kSecMatchLimit: kSecMatchLimitAll]) { $1 }
        switch SecItemCopyMatching(query as CFDictionary, &found) {
        case errSecSuccess: return (found as? [Data] ?? []).compactMap(Self.decode)
        case errSecItemNotFound: return []
        case let status: throw Self.failure(status)
        }
    }

    func save(_ pairing: Pairing) throws {
        let item = item(pairing.computer.key)
        let values: [CFString: Any] = [
            kSecValueData: try JSONEncoder().encode(pairing),
            kSecAttrAccessible: kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly,
        ]
        // Changed in place, so a pairing is never gone, even if the app stops here.
        var status = SecItemUpdate(item as CFDictionary, values as CFDictionary)
        if status == errSecItemNotFound {
            status = SecItemAdd(item.merging(values) { $1 } as CFDictionary, nil)
        }
        guard status == errSecSuccess else { throw Self.failure(status) }
    }

    /// Forgets the Mac whose public key is `key`.
    func remove(_ key: String) throws {
        let status = SecItemDelete(item(key) as CFDictionary)
        guard status == errSecSuccess || status == errSecItemNotFound else { throw Self.failure(status) }
    }

    /// The one item from before is its Mac's from now on, changed in place.
    private func renameFirst() throws {
        let first = item(Self.firstAccount)
        var found: CFTypeRef?
        let query = first.merging([kSecReturnData: true]) { $1 }
        let status = SecItemCopyMatching(query as CFDictionary, &found)
        guard status != errSecItemNotFound else { return }
        guard status == errSecSuccess else { throw Self.failure(status) }
        guard let pairing = (found as? Data).flatMap(Self.decode) else { return }
        let renamed = SecItemUpdate(
            first as CFDictionary, [kSecAttrAccount: pairing.computer.key] as CFDictionary)
        guard renamed == errSecSuccess else { throw Self.failure(renamed) }
    }

    private var service: [CFString: Any] { [kSecClass: kSecClassGenericPassword, kSecAttrService: "pairing"] }

    private func item(_ account: String) -> [CFString: Any] { service.merging([kSecAttrAccount: account]) { $1 } }

    private static func decode(_ data: Data) -> Pairing? { try? JSONDecoder().decode(Pairing.self, from: data) }

    private static func failure(_ status: OSStatus) -> ClientError { ClientError(code: .keychain, detail: "\(status)") }
}

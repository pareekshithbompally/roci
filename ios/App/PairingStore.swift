import Client
import Foundation
import Security

/// The pairing, in the Keychain: this iPhone only, never in a backup or iCloud.
struct PairingStore {
    struct Pairing: Codable {
        var deviceKey: Data
        var computer: PairedComputer
    }

    private var item: [CFString: Any] {
        [kSecClass: kSecClassGenericPassword, kSecAttrService: "pairing", kSecAttrAccount: "computer"]
    }

    func read() throws -> Pairing? {
        var found: CFTypeRef?
        let query = item.merging([kSecReturnData: true]) { $1 }
        switch SecItemCopyMatching(query as CFDictionary, &found) {
        case errSecSuccess: return (found as? Data).flatMap { try? JSONDecoder().decode(Pairing.self, from: $0) }
        case errSecItemNotFound: return nil
        case let status: throw ClientError(code: .keychain, detail: "\(status)")
        }
    }

    func save(_ pairing: Pairing) throws {
        let values: [CFString: Any] = [
            kSecValueData: try JSONEncoder().encode(pairing),
            kSecAttrAccessible: kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly,
        ]
        // Changed in place, so a pairing is never gone, even if the app stops here.
        var status = SecItemUpdate(item as CFDictionary, values as CFDictionary)
        if status == errSecItemNotFound {
            status = SecItemAdd(item.merging(values) { $1 } as CFDictionary, nil)
        }
        guard status == errSecSuccess else { throw ClientError(code: .keychain, detail: "\(status)") }
    }

    func remove() { SecItemDelete(item as CFDictionary) }
}

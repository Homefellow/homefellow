import Foundation
import Security

// The core's secure storage on Apple platforms (crates/ffi `Keychain`): each item a generic password in the
// Keychain, kept on this device only and out of backups (`...ThisDeviceOnly`), readable after the first unlock
// so the app can catch up in the background. Because the local database lives in a backup-excluded folder
// (`AppStorage.root`), a device restored from backup starts clean and recovers via iCloud Keychain, 24 words,
// side-by-side transfer, or an invite. If an older backup did carry a database without its keys, the core still
// detects `needs_invite` and offers invite, 24-word recovery, or starting fresh.
//
// One kind of item may instead follow the person to their other Apple devices (iCloud Keychain, end to end
// encrypted): the household's recovery key, when the core asks for it (the `follows` flag; Q-design section 5).
// Those live under a service of their own, so a device-only read never sees one, and only names on
// `KeychainStore.mayFollow` may be stored that way: a device's own keys never leave it.
//
// On Team-signed iOS/iPadOS builds, `kSecAttrAccessGroup` is explicitly pinned to
// `<TeamID>.org.homefellow.app` (`HFKeychainAccessGroup` in Info.plist, matching `keychain-access-groups` in
// entitlements) so app and extension targets share one stable Keychain identity from v1.0. Non-sandboxed macOS
// Hardened Runtime builds leave `accessGroup` nil until macOS moves to App Sandbox + Data Protection Keychain.

/// The Keychain, as the core's key store.
final class KeychainStore: Keychain, @unchecked Sendable {
    private let service = "\(AppStorage.namespace).keys"

    /// Explicit shared Keychain access group (`<TeamID>.org.homefellow.app`) on signed iOS builds; `nil` on
    /// ad-hoc simulator builds (no team prefix) and non-sandboxed macOS builds.
    private static let resolvedAccessGroup: String? = {
        #if os(iOS)
        guard let raw = Bundle.main.object(forInfoDictionaryKey: "HFKeychainAccessGroup") as? String else { return nil }
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.contains("$("), trimmed.hasSuffix("." + AppStorage.namespace) else { return nil }
        return trimmed
        #else
        return nil
        #endif
    }()

    private func query(_ name: String) -> [String: Any] {
        var q: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecAttrAccount as String: name,
            // Never synced to other devices through iCloud Keychain.
            kSecAttrSynchronizable as String: kCFBooleanFalse as Any,
        ]
        if let group = Self.resolvedAccessGroup {
            q[kSecAttrAccessGroup as String] = group
        }
        return q
    }

    func get(name: String) throws -> Data? {
        // The recovery key may be kept either way: the one that follows the person first.
        if Self.mayFollow.contains(name), let synced = try get(name: name, follows: true) { return synced }
        return try getHere(name)
    }

    private func getHere(_ name: String) throws -> Data? {
        var q = query(name)
        q[kSecReturnData as String] = true
        q[kSecMatchLimit as String] = kSecMatchLimitOne
        var out: CFTypeRef?
        let status = SecItemCopyMatching(q as CFDictionary, &out)
        switch status {
        case errSecSuccess: return out as? Data
        case errSecItemNotFound: return nil
        default: throw KeychainError.Failed(status: Int64(status))
        }
    }

    func put(name: String, bytes: Data) throws {
        let attributes: [String: Any] = [
            kSecValueData as String: bytes,
            kSecAttrAccessible as String: kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly,
        ]
        var status = SecItemUpdate(query(name) as CFDictionary, attributes as CFDictionary)
        if status == errSecItemNotFound {
            var add = query(name)
            add.merge(attributes) { $1 }
            status = SecItemAdd(add as CFDictionary, nil)
        }
        guard status == errSecSuccess else { throw KeychainError.Failed(status: Int64(status)) }
    }

    func delete(name: String) throws {
        if Self.mayFollow.contains(name) { try delete(name: name, follows: true) }
        let status = SecItemDelete(query(name) as CFDictionary)
        guard status == errSecSuccess || status == errSecItemNotFound else { throw KeychainError.Failed(status: Int64(status)) }
    }

    // MARK: Items that follow the person (iCloud Keychain)

    /// The only names that may be kept so they follow the person. A device's own keys (its identity, its signing and
    /// sealing keys, the household keys it holds) never may. FOR THE CORE: the name its key store uses for the
    /// recovery key, once it has one.
    static let mayFollow: Set<String> = ["recovery_key"]
    private let followService = "\(AppStorage.namespace).follows"

    private func followQuery(_ name: String) throws -> [String: Any] {
        guard Self.mayFollow.contains(name) else { throw KeychainError.Failed(status: Int64(errSecParam)) }
        var q: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: followService,
            kSecAttrAccount as String: name,
            kSecAttrSynchronizable as String: kCFBooleanTrue as Any,
        ]
        if let group = Self.resolvedAccessGroup {
            q[kSecAttrAccessGroup as String] = group
        }
        return q
    }

    /// Reads an item kept so it follows the person (possibly put there by another of their devices).
    func get(name: String, follows: Bool) throws -> Data? {
        guard follows else { return try getHere(name) }
        var q = try followQuery(name)
        q[kSecReturnData as String] = true
        q[kSecMatchLimit as String] = kSecMatchLimitOne
        var out: CFTypeRef?
        let status = SecItemCopyMatching(q as CFDictionary, &out)
        switch status {
        case errSecSuccess: return out as? Data
        case errSecItemNotFound: return nil
        default: throw KeychainError.Failed(status: Int64(status))
        }
    }

    /// Keeps an item so it follows the person, or (follows false) on this device only, exactly as `put(name:bytes:)`.
    /// A name not on `mayFollow` is refused when asked to follow.
    func put(name: String, bytes: Data, follows: Bool) throws {
        guard follows else { try put(name: name, bytes: bytes); return }
        let q = try followQuery(name)
        // Synced items can't be `ThisDeviceOnly`; readable after the first unlock, as the rest.
        let attributes: [String: Any] = [kSecValueData as String: bytes, kSecAttrAccessible as String: kSecAttrAccessibleAfterFirstUnlock]
        var status = SecItemUpdate(q as CFDictionary, attributes as CFDictionary)
        if status == errSecItemNotFound {
            var add = q
            add.merge(attributes) { $1 }
            status = SecItemAdd(add as CFDictionary, nil)
        }
        guard status == errSecSuccess else { throw KeychainError.Failed(status: Int64(status)) }
    }

    func delete(name: String, follows: Bool) throws {
        guard follows else { try delete(name: name); return }
        let status = SecItemDelete(try followQuery(name) as CFDictionary)
        guard status == errSecSuccess || status == errSecItemNotFound else { throw KeychainError.Failed(status: Int64(status)) }
    }

    /// The core's `put_following`: the recovery key kept so it follows the person, replacing it wherever it was.
    /// Where iCloud Keychain won't take it, it's kept on this device instead (`follows` then says false). Any other
    /// name is kept on this device only.
    func putFollowing(name: String, bytes: Data) throws {
        guard Self.mayFollow.contains(name) else { try put(name: name, bytes: bytes); return }
        do {
            try put(name: name, bytes: bytes, follows: true)
            let status = SecItemDelete(query(name) as CFDictionary)
            guard status == errSecSuccess || status == errSecItemNotFound else { throw KeychainError.Failed(status: Int64(status)) }
        } catch {
            try put(name: name, bytes: bytes)
            try? delete(name: name, follows: true)
        }
    }

    /// The core's `follows`: whether the item, as kept, follows the person.
    func follows(name: String) throws -> Bool {
        guard Self.mayFollow.contains(name) else { return false }
        return try get(name: name, follows: true) != nil
    }

    var deviceOnlyDeletionQuery: [String: Any] {
        var q: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecAttrSynchronizable as String: kCFBooleanFalse as Any,
        ]
        if let group = Self.resolvedAccessGroup {
            q[kSecAttrAccessGroup as String] = group
        }
        #if DEBUG && os(macOS)
        // The file-based Mac Keychain can report success after deleting only
        // the first match. A seeded device has several accounts in this service.
        q[kSecMatchLimit as String] = kSecMatchLimitAll
        #endif
        return q
    }

    /// Forgets every device-only item: only when the family removes the household from this device.
    func deleteDeviceOnly() throws {
        var q = deviceOnlyDeletionQuery
        let status = SecItemDelete(q as CFDictionary)
        guard status == errSecSuccess || status == errSecItemNotFound else {
            throw KeychainError.Failed(status: Int64(status))
        }
        q[kSecMatchLimit as String] = kSecMatchLimitOne
        q[kSecReturnAttributes as String] = true
        var found: CFTypeRef?
        let remaining = SecItemCopyMatching(q as CFDictionary, &found)
        guard remaining == errSecItemNotFound else {
            throw KeychainError.Failed(status: Int64(remaining))
        }
    }
}


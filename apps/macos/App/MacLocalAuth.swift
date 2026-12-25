import Foundation
import LocalAuthentication

/// Touch ID / Mac password authentication before revealing sensitive account numbers (mirrors iOS HomeFaceID).
enum MacLocalAuth {
    @MainActor
    static func unlock(reason: String = "Show the account number") async -> Bool {
        let context = LAContext()
        var error: NSError?
        guard context.canEvaluatePolicy(.deviceOwnerAuthentication, error: &error) else {
            return (error as? LAError)?.code == .passcodeNotSet
        }
        return (try? await context.evaluatePolicy(.deviceOwnerAuthentication, localizedReason: reason)) ?? false
    }
}

import LocalAuthentication

// The account number on a provider's page (docs/app.md section 15) is shown, and opened to change, only after
// Face ID or the phone's passcode.
enum HomeFaceID {
    /// Asks for Face ID (or the passcode). A phone with no passcode at all has nothing to ask, and shows it.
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

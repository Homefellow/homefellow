import LocalAuthentication
import SwiftUI

// The recovery words, shown from Settings, Recovery, on request (behind Face ID): "Your recovery code", one line,
// the 24 words in two columns of twelve numbered 1 to 24, I've kept them safe, Save or print (the share sheet with
// the words as text).

/// The heading, the line, the words and the buttons. The words are this phone's code still waiting to be kept safe,
/// or, when the household has none yet, the first one, made now (Show on Today's offer). A household that already
/// has a code never gets a new one from here: that's Settings' Make a new code. Making one needs a connection.
struct RecoveryCodeContent: View {
    /// Words given already (Settings' new code); otherwise they're asked for.
    var given: [String]?
    /// No Later (a new code in Settings must be kept).
    var mustKeep = false
    let finished: () -> Void

    @Environment(HomeStore.self) private var store
    @State private var words: [String] = []
    @State private var failure: String?
    @State private var saving = false
    /// The household has a code, and this phone's words were kept safe already.
    @State private var alreadyHas = false

    static let alreadyHasLine = "Your household already has a recovery code. A new one is made in Settings, Recovery code."

    /// Whether opening the code makes one: only when no words are waiting and the household has none at all.
    static func makesACode(wordsWaiting: Bool, householdHasOne: Bool?) -> Bool { !wordsWaiting && householdHasOne == false }

    var body: some View {
        SheetWords(heading: "Your recovery code") {
            Text("If every phone is lost, these 24 words bring your home back. Keep them somewhere safe.").hfText(.body).foregroundStyle(Palette.ink2)
            if !FaceID.passcodeIsSet() {
                Text("This \(PlatformDevice.word) has no passcode, so the code opens without one.").hfText(.small).foregroundStyle(Palette.ink2)
            }
            if words.count == 24 {
                RecoveryWordsGrid(words: words).padding(.top, Space.s)
            } else if alreadyHas {
                Text(Self.alreadyHasLine).hfText(.body).foregroundStyle(Palette.ink).padding(.top, Space.s)
            } else if let failure {
                Text(failure).hfText(.body).foregroundStyle(Palette.ink2).padding(.top, Space.s)
                Button("Try again") { Task { await load() } }.borderedCapsule()
            }
        } main: {
            if words.count == 24 {
                Button("I've kept them safe") {
                    Task {
                        try? await store.read { try await $0.recoveryShown() }
                        // Read again everywhere, so Today stops offering to keep it safe.
                        await store.noteChanged()
                        Haptics.success()
                        finished()
                    }
                }
                .buttonStyle(.main)
            } else if alreadyHas {
                Button("Done", action: finished).buttonStyle(.main)
            }
        } quiet: {
            if words.count == 24 {
                Button("Save or print") { saving = true }.borderedCapsule().frame(maxWidth: .infinity)
            }
            if !mustKeep, !alreadyHas {
                Button("Later", action: finished).borderedCapsule().frame(maxWidth: .infinity)
            }
        }
        .sheetBackground()
        .task { await load() }
        .sheet(isPresented: $saving) {
            ShareSheet(items: [SetupWords.wordsAsText(words)]) { _ in saving = false }
                .presentationDetents([.medium, .large])
        }
    }

    private func load() async {
        if let given { words = given; return }
        // Words asked for here (waiting ones, or the first made now) come only after Face ID or the passcode.
        guard await store.unlockForCurrentAccess({ await FaceID.unlock() }) else {
            failure = "Unlock to see the recovery code."
            return
        }
        do {
            var text = try await store.read { try await $0.recoveryWords() }
            if text == nil {
                let status = try await store.read { try await $0.status() }
                guard Self.makesACode(wordsWaiting: false, householdHasOne: status.hasRecoveryCode) else {
                    if status.hasRecoveryCode == true { alreadyHas = true }
                    else { failure = "Couldn't check whether your household has a recovery code. Try again." }
                    return
                }
                text = try await store.read { try await $0.setRecovery() }
                RecoveryMade.madeHere()
            }
            guard let text else { return }
            words = text.split(whereSeparator: \.isWhitespace).map(String.init)
            failure = nil
        } catch let refusal as CoreRefusal {
            failure = refusal.words(for: .newRecoveryCode)
        } catch {
            failure = "Making a new recovery code needs a connection."
        }
    }
}

/// The 24 words in two columns of twelve, numbered, in Onest Item with tabular numbers; one column at the largest
/// text sizes, so nothing is cut off.
struct RecoveryWordsGrid: View {
    let words: [String]
    @Environment(\.dynamicTypeSize) private var typeSize

    var body: some View {
        let columns = typeSize.isAccessibilitySize ? 1 : 2
        let perColumn = (words.count + columns - 1) / columns
        HStack(alignment: .top, spacing: Space.l) {
            ForEach(0..<columns, id: \.self) { c in
                VStack(alignment: .leading, spacing: Space.xxs) {
                    ForEach(c * perColumn..<min(words.count, (c + 1) * perColumn), id: \.self) { i in
                        HStack(alignment: .firstTextBaseline, spacing: Space.xs) {
                            Text("\(i + 1)").hfText(.body).foregroundStyle(Palette.ink2).tabularFigures().frame(minWidth: 24, alignment: .trailing)
                            Text(words[i]).hfText(.item).foregroundStyle(Palette.ink)
                        }
                        .accessibilityElement(children: .combine)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
        .textSelection(.disabled)
        .coveredWhenAway()
    }
}

/// Covers recovery words whenever the app isn't in front, so the app switcher's picture never holds them.
struct CoveredWhenAway: ViewModifier {
    @Environment(\.scenePhase) private var scenePhase

    func body(content: Content) -> some View {
        content
            .opacity(scenePhase == .active ? 1 : 0)
            .overlay {
                if scenePhase != .active {
                    RoundedRectangle(cornerRadius: 12).fill(Palette.row).accessibilityHidden(true)
                }
            }
    }
}

extension View {
    /// Hidden behind a cover while the app isn't in front.
    func coveredWhenAway() -> some View { modifier(CoveredWhenAway()) }
}

/// Face ID (or the passcode) before the recovery code is shown.
enum FaceID {
    /// True once the person has proved it's them. A phone with no passcode at all has nothing to ask, so it opens
    /// (and the page says so: `passcodeIsSet`).
    @MainActor
    static func unlock() async -> Bool {
        // A phone with no passcode: nothing to unlock with. The system may still put up its passcode screen (a
        // simulator does), where nothing can be typed that means anything: never sent there.
        if !passcodeIsSet() { return true }
        let context = LAContext()
        var error: NSError?
        guard context.canEvaluatePolicy(.deviceOwnerAuthentication, error: &error) else {
            return (error as? LAError)?.code == .passcodeNotSet
        }
        return (try? await context.evaluatePolicy(.deviceOwnerAuthentication, localizedReason: "Show your recovery code")) ?? false
    }

    /// Whether this iPhone has a passcode: on a phone, a Keychain item that can exist only while one is set is
    /// tried and removed again (nothing is kept).
    static func passcodeIsSet() -> Bool {
        #if targetEnvironment(simulator)
        // A simulator has no passcode to give, yet keeps passcode-only items and puts up a passcode screen that
        // takes anything: treated as the phone it is, one with no passcode.
        return false
        #else
        return keychainSaysPasscodeIsSet()
        #endif
    }

    private static func keychainSaysPasscodeIsSet() -> Bool {
        let probe: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: AppStorage.namespace + ".passcode-probe",
            kSecAttrAccount as String: "probe",
            kSecValueData as String: Data([1]),
            kSecAttrAccessible as String: kSecAttrAccessibleWhenPasscodeSetThisDeviceOnly,
        ]
        let query: [String: Any] = [kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: AppStorage.namespace + ".passcode-probe"]
        SecItemDelete(query as CFDictionary)
        let status = SecItemAdd(probe as CFDictionary, nil)
        SecItemDelete(query as CFDictionary)
        return status == errSecSuccess || status == errSecDuplicateItem
    }
}

/// The passcode or Face ID wasn't given: one line, and a way to be asked again. Never a page that just closes.
struct LockedLine: View {
    let unlock: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: Space.s) {
            Text("Recovery code").hfText(.title).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
            Text("Unlock to see the recovery code.").hfText(.body).foregroundStyle(Palette.ink2)
            Button("Unlock", action: unlock).buttonStyle(.bordered).tint(Palette.ink).padding(.top, Space.xs)
        }
        .sideMargins()
        .padding(.top, Space.l)
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

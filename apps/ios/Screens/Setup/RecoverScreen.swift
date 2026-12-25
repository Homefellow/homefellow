import SwiftUI
import UniformTypeIdentifiers

// docs/app.md section 21, "Recovering": "Enter your recovery code", 24 numbered fields with the word list's
// suggestions above the keyboard, Paste for all 24 at once, and Recover. Then "Bringing in the Riveras' home…".
// A word that isn't on the list is underlined in error red as soon as the next field is reached. Refused, it says
// so; a refused recovery can be given up, to try other words or join with an invite.
//
// Admitted, the phone brings the household in and asks "Which one are you?" as joining does (JoinScreen), then the
// calendars: the person recovering is someone already here, never a second Sam.

struct RecoverScreen: View {
    let model: SetupModel
    var back: () -> Void = {}

    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.dynamicTypeSize) private var typeSize
    @State private var words = Array(repeating: "", count: 24)
    @State private var left: Set<Int> = []
    @FocusState private var focus: Int?
    @State private var working = false
    @State private var failure: String?
    @State private var pickingBackup = false
    @State private var attachedBackup: URL?
    @State private var attachedBackupName: String?

    private var refused: Bool { store.phase == .recovering(refused: true) }
    private var admitted: Bool { store.phase == .recovering(refused: false) }
    private var complete: Bool { words.allSatisfy { !$0.trimmed.isEmpty } }
    /// A box to scroll to and open: the first not on the list.
    @State private var goTo: Int?
    /// Boxes Recover pointed to: marked even while being corrected, until their word changes.
    @State private var flagged: Set<Int> = []

    var body: some View {
        NavigationStack {
            ScrollViewReader { scroller in
            SetupPage {
                if !working && !admitted && !refused { SetupBack(action: back) }
                VStack(alignment: .leading, spacing: Space.l) {
                    if !kept.isEmpty, !typingWords, !refused, !working, !admitted {
                        keptKeyPanel
                    } else {
                    Text("Enter your recovery code").hfText(.title).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
                    if !refused, !working, !admitted {
                        // Paste right under the heading, large and in ink, as joining has it.
                        PasteButton(payloadType: String.self) { texts in
                            guard let text = texts.first else { return }
                            let pasted = SetupWords.pastedWords(text)
                            Task { @MainActor in
                                for (i, w) in pasted.prefix(24).enumerated() { words[i] = w }
                                left = Set(0..<min(24, pasted.count))
                            }
                        }
                        .buttonBorderShape(.capsule)
                        .labelStyle(.titleAndIcon)
                        .controlSize(.large)
                        .tint(Palette.ink)
                    }
                    if refused {
                        FailedLine(text: CoreRefusal(code: .recoveryRefused, message: "", mailboxSaid: nil, looksLike: nil).words(for: .recovering) ?? "")
                    } else if working || admitted {
                        Text(SetupWords.bringingIn(nil)).hfText(.lead).foregroundStyle(Palette.ink)
                    } else {
                        fields
                        backupAttachRow
                    }
                    }
                }
                .setupCard()
                if kept.isEmpty || typingWords || refused || working || admitted { strip }
            }
            .onChange(of: goTo) { _, i in
                guard let i else { return }
                withAnimation(Motion.or(Motion.rowRoom, reduce: reduceMotion)) { scroller.scrollTo(i, anchor: .center) }
                focus = i
                goTo = nil
            }
            }
            .toolbar { ToolbarItemGroup(placement: .keyboard) { suggestions } }
            .toolbar(.hidden, for: .navigationBar)
        }
        .onChange(of: focus) { old, _ in if let old { left.insert(old) } }
        .fileImporter(isPresented: $pickingBackup, allowedContentTypes: [.data, .item]) { result in
            if case .success(let url) = result { attachBackupFile(url) }
        }
        .onDisappear {
            if let url = attachedBackup { try? FileManager.default.removeItem(at: url) }
        }
        .task { kept = (try? await store.read { try await $0.keptHouseholds() }) ?? [] }
        .onChange(of: store.phase) { _, phase in
            // A recovery checked later (by keeping in step) lands on the same question as one checked at once.
            if phase == .member, !working {
                store.beginSetup()
                store.setupStep = "join:which"
                model.joinResume = .which
                model.stage = .join
            }
        }
    }

    // MARK: The 24 fields

    /// The 24 fields in two columns filled downwards, 1 to 12 then 13 to 24, as the code was shown; one column at
    /// the largest text sizes.
    private var fields: some View {
        let columns = typeSize.isAccessibilitySize ? 1 : 2
        let perColumn = 24 / columns
        return HStack(alignment: .top, spacing: Space.s) {
            ForEach(0..<columns, id: \.self) { c in
                VStack(spacing: Space.xs) {
                    ForEach(c * perColumn..<(c + 1) * perColumn, id: \.self) { i in field(i) }
                }
            }
        }
        .coveredWhenAway()
    }

    private func field(_ i: Int) -> some View {
        HStack(spacing: Space.xs) {
            Text("\(i + 1)").hfText(.body).foregroundStyle(Palette.ink2).tabularFigures().frame(minWidth: 22, alignment: .trailing)
            TextField("", text: Binding(get: { words[i] }, set: { typed in
                // Several words typed or pasted into one box go on into the boxes after it; a space after a word
                // goes on to the next box.
                let (spread, next) = Self.spread(typed, at: i, into: words)
                for j in spread.indices where spread[j] != words[j] { flagged.remove(j); words[j] = spread[j] }
                if let next, next != i { goTo = next }
            }))
                .font(.onest(17, .medium))
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .textContentType(.oneTimeCode)
                .submitLabel(i == 23 ? .done : .next)
                .focused($focus, equals: i)
                .onSubmit { focus = i == 23 ? nil : i + 1 }
                .underline(isUnknown(i), color: Palette.error)
                .foregroundStyle(isUnknown(i) ? Palette.error : Palette.ink)
                .frame(minHeight: Space.tapTarget)
                .accessibilityLabel("Word \(i + 1)")
                .accessibilityHint(isUnknown(i) ? "Not a word from the list" : "")
        }
        .padding(.horizontal, Space.xs)
        .background(Palette.row, in: RoundedRectangle(cornerRadius: 10))
        .overlay(RoundedRectangle(cornerRadius: 10).strokeBorder(isUnknown(i) ? Palette.error : Palette.hairline))
        .overlay(alignment: .bottomLeading) {
            // Said beside it, not only in red.
            if isUnknown(i) {
                Text("Not a word from the list").hfText(.small).foregroundStyle(Palette.error)
                    .fixedSize(horizontal: false, vertical: true)
                    .offset(y: 20)
                    .accessibilityHidden(true)
            }
        }
        .padding(.bottom, isUnknown(i) ? 20 : 0)
        .id(i)
    }

    /// What's typed into box `i`, spread: one word stays in it; several fill it and the boxes after it (as far as
    /// the 24th); a space or line after the last moves on. Returns the boxes and the one to go to (nil: stay).
    static func spread(_ typed: String, at i: Int, into words: [String]) -> (words: [String], next: Int?) {
        var out = words
        let pieces = SetupWords.pastedWords(typed)
        let movesOn = typed.last.map { $0.isWhitespace || $0.isPunctuation } ?? false
        guard pieces.count > 1 || (pieces.count == 1 && movesOn) else {
            out[i] = typed.lowercased().trimmingCharacters(in: .whitespacesAndNewlines)
            return (out, nil)
        }
        for (k, w) in pieces.enumerated() where i + k < out.count { out[i + k] = w }
        let last = min(i + pieces.count - 1, out.count - 1)
        return (out, last == out.count - 1 ? last : last + 1)
    }

    /// The boxes holding something that isn't a word from the list, in order: Recover goes to the first.
    static func notOnTheList(_ words: [String]) -> [Int] {
        words.indices.filter { i in
            let w = words[i].trimmingCharacters(in: .whitespaces).lowercased()
            return !w.isEmpty && !RecoveryWords.known.contains(w)
        }
    }

    /// A word left that isn't on the list.
    private func isUnknown(_ i: Int) -> Bool {
        let w = words[i].trimmed
        return (flagged.contains(i) || (left.contains(i) && focus != i)) && !w.isEmpty && !RecoveryWords.known.contains(w)
    }

    /// Words on the list that start with what's typed in the field being filled.
    @ViewBuilder
    private var suggestions: some View {
        if let i = focus, !words[i].isEmpty {
            let typed = words[i]
            let matches = RecoveryWords.all.lazy.filter { $0.hasPrefix(typed) }.prefix(3)
            ForEach(Array(matches), id: \.self) { w in
                Button(w) {
                    words[i] = w
                    focus = i == 23 ? nil : i + 1
                }
            }
            Spacer()
        }
    }

    // MARK: The strip

    private var strip: some View {
        VStack(alignment: .leading, spacing: Space.s) {
            if refused {
                Button("Try other words") { Task { await abandon(join: false) } }.buttonStyle(.main)
                Button("I have an invite") { Task { await abandon(join: true) } }.borderedCapsule().frame(maxWidth: .infinity)
            } else if working || admitted {
                EmptyView()
            } else {
                if let failure { FailedLine(text: failure) }
                Button("Recover") {
                    focus = nil
                    left = Set(0..<24)
                    // Not until every box holds a word from the list: the first that doesn't is shown instead.
                    let wrong = Self.notOnTheList(words)
                    if let first = wrong.first {
                        flagged = Set(wrong)
                        goTo = first
                        return
                    }
                    Task { await recover() }
                }
                .buttonStyle(.main)
                .disabled(!complete)
            }
        }
        .sideMargins()
        .padding(.vertical, Space.s)
        .background(Palette.sheet.ignoresSafeArea(edges: .bottom))
    }

    // MARK: Recovering

    /// Recovers with the words alone, then asks "Which one are you?" from the household it brought in, and goes on to
    /// the calendars as joining does: nobody new is made for the person recovering.
    /// The household whose recovery key this phone's keychain holds (it followed the person from another device).
    @State private var kept: [KeptHousehold] = []
    /// The one chosen ("Bring back the Riveras?"), the only one when there's one.
    @State private var chosenKept: KeptHousehold?
    private var keptKey: KeptHousehold? { chosenKept ?? (kept.count == 1 ? kept[0] : nil) }
    /// "Enter the 24 words instead".
    @State private var typingWords = false
    /// Answered no to "Are you one of the grown-ups in this household?".
    @State private var notAGrownUp = false

    /// With a kept key: which household, and whether they're one of its grown-ups, before anything is done with it
    /// (formats section 9: a kept key is never used on its own).
    @ViewBuilder
    private var keptKeyPanel: some View {
        if let k = keptKey {
            Text(NearWords.bringBack(k.name)).hfText(.title).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
                .fixedSize(horizontal: false, vertical: true)
            Text(NearWords.keptKeyLine).hfText(.body).foregroundStyle(Palette.ink2).fixedSize(horizontal: false, vertical: true)
            grownUpQuestion
        } else {
            // Keys for several households: which one first.
            Text(NearWords.keptKeyFound).hfText(.title).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
                .fixedSize(horizontal: false, vertical: true)
            Text(NearWords.whichHome).hfText(.body).foregroundStyle(Palette.ink2)
            VStack(alignment: .leading, spacing: Space.xs) {
                ForEach(kept, id: \.household) { k in
                    // A row, not a chip: the label can be long, and wraps whole at the largest sizes.
                    Button { Haptics.selection(); chosenKept = k } label: {
                        Text(NearWords.keptLabel(k, among: kept)).hfText(.item).foregroundStyle(Palette.ink)
                            .multilineTextAlignment(.leading).fixedSize(horizontal: false, vertical: true)
                            .frame(maxWidth: .infinity, minHeight: Space.tapTarget, alignment: .leading)
                            .padding(.horizontal, Space.s).padding(.vertical, Space.xs)
                            .overlay(RoundedRectangle(cornerRadius: 12).strokeBorder(Palette.hairline))
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.padRow)
                }
            }
        }
        SkipButton(NearWords.useWordsInstead) { typingWords = true }
        backupAttachRow
    }

    @ViewBuilder
    private var backupAttachRow: some View {
        VStack(alignment: .leading, spacing: Space.xxs) {
            if let name = attachedBackupName {
                HStack(spacing: Space.xs) {
                    Image(systemName: "doc.fill").foregroundStyle(Palette.ink2)
                    Text(name).hfText(.small).foregroundStyle(Palette.ink).lineLimit(1)
                    Spacer()
                    Button("Remove") {
                        if let url = attachedBackup { try? FileManager.default.removeItem(at: url) }
                        attachedBackup = nil
                        attachedBackupName = nil
                    }
                    .borderedCapsule()
                }
                .padding(.horizontal, Space.s)
                .padding(.vertical, Space.xs)
                .background(Palette.row, in: RoundedRectangle(cornerRadius: 12))
                .overlay(RoundedRectangle(cornerRadius: 12).strokeBorder(Palette.hairline))
            } else {
                Button("Attach a backup file (optional)") { pickingBackup = true }
                    .borderedCapsule()
            }
        }
    }

    private func attachBackupFile(_ source: URL) {
        let accessed = source.startAccessingSecurityScopedResource()
        defer { if accessed { source.stopAccessingSecurityScopedResource() } }
        let dest = FileManager.default.temporaryDirectory.appendingPathComponent("recover-\(UUID().uuidString).hfbackup")
        do {
            try FileManager.default.copyItem(at: source, to: dest)
            if let previous = attachedBackup { try? FileManager.default.removeItem(at: previous) }
            attachedBackup = dest
            attachedBackupName = source.lastPathComponent
            failure = nil
        } catch {
            failure = "Couldn't open that backup file."
        }
    }

    @ViewBuilder
    private var grownUpQuestion: some View {
        Text(NearWords.keptKeyGrownUp).hfText(.lead).foregroundStyle(Palette.ink).fixedSize(horizontal: false, vertical: true)
        if notAGrownUp {
            Text(NearWords.keptKeyChild).hfText(.body).foregroundStyle(Palette.ink2).fixedSize(horizontal: false, vertical: true)
        } else {
            WrapLayout {
                TapChoice(title: "Yes") { Task { await recoverWithKeptKey() } }
                TapChoice(title: "No") { notAGrownUp = true }
            }
        }
        if let failure { FailedLine(text: failure) }
    }

    private func recoverWithKeptKey() async {
        guard let keptKey, let mailbox = LaunchOptions.current.mailbox else {
            failure = "Recovering needs a connection. Try again when you're online."
            return
        }
        working = true
        failure = nil
        do {
            _ = try await store.read { try await $0.recoverWithKeptKey(mailbox: mailbox, household: keptKey.household, person: nil, newName: nil, deviceName: UIDevice.current.model, adultsDevice: true,
                                                                       deviceType: PlatformDevice.coreDeviceType) }
            if let backup = attachedBackup {
                _ = try? await store.read { try await $0.loadBackup(path: backup, words: nil) }
                try? FileManager.default.removeItem(at: backup)
                attachedBackup = nil
                attachedBackupName = nil
            }
            Joining.recovered(store: store)
            model.joinResume = .which
            model.stage = .join
            await store.noteChanged()
            Haptics.success()
        } catch let refusal as CoreRefusal {
            await store.refresh()
            working = false
            if case .recovering = store.phase { return }
            await SetupModel.leaveNothingBehind(store)
            failure = refusal.words(for: .recovering)
        } catch {
            working = false
            await SetupModel.leaveNothingBehind(store)
            failure = "Recovering needs a connection. Try again when you're online."
        }
    }

    private func recover() async {
        guard complete else { return }
        guard let mailbox = LaunchOptions.current.mailbox else {
            failure = "Recovering needs a connection. Try again when you're online."
            return
        }
        working = true
        failure = nil
        let text = words.map(\.trimmed).joined(separator: " ")
        do {
            try await Joining.recover(store: store, mailbox: mailbox, words: text)
            if let backup = attachedBackup {
                _ = try? await store.read { try await $0.loadBackup(path: backup, words: text) }
                try? FileManager.default.removeItem(at: backup)
                attachedBackup = nil
                attachedBackupName = nil
            }
            model.joinResume = .which
            model.stage = .join
            await store.noteChanged()
            Haptics.success()
        } catch let refusal as CoreRefusal {
            await store.refresh()
            working = false
            if case .recovering = store.phase { return }
            await SetupModel.leaveNothingBehind(store)
            failure = refusal.words(for: .recovering)
        } catch {
            working = false
            await SetupModel.leaveNothingBehind(store)
            failure = "Recovering needs a connection. Try again when you're online."
        }
    }

    /// Gives up a refused recovery: the phone is as new, for other words or an invite.
    private func abandon(join: Bool) async {
        try? await store.read { try await $0.abandonRecovery() }
        store.finishSetup()
        await store.refresh()
        working = false
        if join { model.stage = .join }
    }
}

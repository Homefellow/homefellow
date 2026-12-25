import AppKit
import SwiftUI

// Someone moving out (docs/app.md, Settings): a grown-up's three steps in the order that keeps the home safe, as the
// iPhone's MovingOutPage: 1. a new recovery code, 2. their devices removed, 3. their page marked as not living here.
// Opened from Settings › Devices, and from a person's page where "No longer here…" or "Lives here" off would
// otherwise skip the first two.

struct MacMovingOutSheet: View {
    let store: HomeStore
    @Bindable var router: MacRouter
    /// Who's moving out, when it was opened from their page.
    let person: RowID?

    @Environment(\.dismiss) private var dismiss
    @State private var leaving: EntitySummary?
    @State private var devices: [DeviceInfo] = []
    @State private var checked: Set<String> = []
    @State private var working = false
    @State private var failure: String?
    @State private var newWords: String?
    @State private var locked = false
    private let connectivity = MacConnectivity.shared

    private var people: [EntitySummary] { store.lists.people.filter { $0.id != store.me } }
    private var theirs: [DeviceInfo] { leaving.map { MacMovingOut.theirs($0.id, in: devices) } ?? [] }

    var body: some View {
        Group {
            if let words = newWords {
                wordsShown(words)
            } else if let p = leaving {
                steps(p)
            } else {
                choose
            }
        }
        .task {
            devices = (try? await store.read { try await $0.devices() }) ?? []
            if leaving == nil, let person, let p = store.lists.people.first(where: { $0.id == person }) { pick(p) }
        }
    }

    private static let width: CGFloat = 520

    /// Who, by face: a click chooses; its × (Escape) leaves.
    private var choose: some View {
        MacModalSheet("Who's moving out?", width: Self.width, close: { dismiss() }) {
            // Each face in a cell of its own width, the first face on the title's edge (the cell's room beside the
            // face drawn out past it), not centred in a stretched column.
            LazyVGrid(columns: [GridItem(.adaptive(minimum: 96, maximum: 96), spacing: MacSpace.s, alignment: .top)], alignment: .leading,
                      spacing: MacSpace.l) {
                ForEach(people) { p in
                    Button { pick(p) } label: {
                        VStack(spacing: 6) {
                            MacAvatarView(store: store, id: p.id, name: p.name, picture: p.picture, size: 64)
                            Text(p.name).macText(.item).foregroundStyle(MacPalette.ink)
                        }
                    }
                    .buttonStyle(.macFaceHover)
                }
            }
            .padding(.leading, -(96 - 64) / 2)
            .padding(.top, MacSpace.xxs)
        }
    }

    private func pick(_ p: EntitySummary) {
        leaving = p
        checked = Set(MacMovingOut.theirs(p.id, in: devices).map(\.device))
    }

    /// The three steps, numbered because they happen in this order, in one card.
    private func steps(_ p: EntitySummary) -> some View {
        let waits = failure.map(MacSetupLine.isWait) ?? false
        return MacModalSheet("\(p.name) is moving out", width: Self.width, spacing: MacSpace.s, close: { dismiss() }) {
            MacModalGroup {
                step(1, "Make a new recovery code")
                VStack(alignment: .leading, spacing: MacSpace.xs) {
                    step(2, "Remove \(MacAskFirst.possessive(p.name)) phones")
                    ForEach(theirs) { d in
                        Toggle(d.name ?? "A phone", isOn: Binding(get: { checked.contains(d.device) }, set: { on in
                            if on { checked.insert(d.device) } else { checked.remove(d.device) }
                        }))
                        .toggleStyle(.checkbox)
                        // Its words beside its box, not across the card from it as a row's label is.
                        .labeledContentStyle(.automatic)
                        .foregroundStyle(MacPalette.ink)
                        .padding(.leading, MacSpace.l)
                    }
                }
                step(3, "Mark \(p.name) as not living here")
            }
            if locked {
                Text(MacAskFirst.locked).macText(.body).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true)
            }
            // Something to wait for is said quietly here; a failure is the foot's.
            if let failure, waits {
                Text(failure).macText(.body).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true)
            }
            if !connectivity.online {
                Text(MacAskFirst.removingNeedsConnection).macText(.body).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true)
            }
        } foot: {
            MacSheetFoot(failure: waits ? nil : failure, cancel: { dismiss() }) {
                ("Do all three", !(working || !connectivity.online), { Task { await doAll(p) } })
            }
        }
    }

    private func step(_ n: Int, _ text: String) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: MacSpace.s) {
            Text("\(n).").macText(.item).foregroundStyle(MacPalette.ink2).monospacedDigit()
            Text(text).macText(.item).foregroundStyle(MacPalette.ink)
        }
        .accessibilityElement(children: .combine)
    }

    /// The new code's words, which must be kept (no Later): two numbered columns, Save or print, hidden from
    /// screenshots and screen sharing.
    private func wordsShown(_ words: String) -> some View {
        let list = words.split(whereSeparator: \.isWhitespace).map(String.init)
        // The words must be kept: no close and no Cancel, only the two ways on.
        return MacModalSheet(RecoveryCodeWords.wordsHeading, subtitle: RecoveryCodeWords.wordsLine, width: Self.width, close: {}) {
            MacRecoveryWordsGrid(words: list)
        } foot: {
            MacSheetFoot(leading: {
                Button("Save or print\u{2026}") { MacRecoveryPrint.saveOrPrint(SetupWords.wordsAsText(list)) }
                    .buttonStyle(.macPush)
            }, cancel: nil, main: {
                ("I've kept them safe", true, {
                    Task {
                        try? await store.read { try await $0.recoveryShown() }
                        await store.noteChanged()
                        dismiss()
                    }
                })
            })
        }
        .closeHidden(true)
        .macHiddenFromCapture()
    }

    /// Touch ID or the password (the new words are shown), then the code, their devices, their page.
    private func doAll(_ p: EntitySummary) async {
        working = true
        failure = nil
        defer { working = false }
        do {
            let review = MoveOutReview(person: p.id, devices: devices, checked: checked)
            let shown = try await MacRecovery.make(store: store, unlock: { await MacLocalAuth.unlock(reason: MacAskFirst.unlockReason) }, make: {
                try await review.finish(in: store)
            })
            guard case .words(let text) = shown else {
                locked = true
                return
            }
            locked = false
            RecoveryMade.madeHere()
            newWords = text
            router.showToast("\(p.name) no longer lives here")
        } catch let r as CoreRefusal {
            failure = r.code.isNoConnection ? MacAskFirst.removingNeedsConnection : MacWords.failure(r, doing: .removingPhone)
        } catch {
            failure = "That didn't work. Try again."
        }
    }
}

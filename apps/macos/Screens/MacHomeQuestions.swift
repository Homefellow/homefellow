import SwiftUI

// One of Home's questions on a Mac (docs/app.md section 18), one at a time above the page, in the core's words
// and the iPhone's order (HomeQuestions): the question in Onest Lead, its answers as taps, and Skip. A helper
// question offers the helpers already here in that line of work (four at most), a short field for a new one with
// Add, the offer to keep a place apart ("Dr Okafor, at Fernhill Vets?"), and its no. Any pets? and Any cars or
// bikes? are Yes (which opens adding) and No. A tap answers: the answer fills with sun, what it filed shows for a
// moment, then the card lifts away; the note says it in a sentence with Undo, and its words open the helper's page.
// Skip moves it to the end on this Mac only, and three answered in a day are enough until the next.

struct MacQuestionCard: View {
    let card: HomeQuestionCard
    let store: HomeStore
    @Bindable var router: MacRouter
    /// Answered (counted, and out of the skipped).
    var hold: (Bool) -> Void = { _ in }
    let answered: () -> Void
    /// Skipped: to the end, and into More questions; nil in More questions itself.
    let skip: (() -> Void)?
    /// Yes to Any pets? or Any cars or bikes?: adding opens.
    let add: (MacHomeAdding) -> Void

    @State private var answering: String?
    @State private var lifted = false
    @State private var typed = ""
    @State private var selection = QuestionSelection()
    @State private var delivery = QuestionDelivery()
    @State private var failure: String?
    @State private var filed: String?
    @State private var once = HomeOnce()
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        VStack(alignment: .leading, spacing: MacSpace.s) {
            // Skip is quiet ink 2 words in the card's top trailing corner, never a blue link on a line of its own.
            HStack(alignment: .firstTextBaseline, spacing: MacSpace.s) {
                Text(HomeQuestions.ask(card, lists: store.lists)).macText(.lead).foregroundStyle(MacPalette.ink).accessibilityAddTraits(.isHeader)
                    .fixedSize(horizontal: false, vertical: true)
                Spacer(minLength: MacSpace.s)
                if let skip {
                    Button("Skip") { Task { await once.run { await lift(then: skip) } } }
                        .buttonStyle(.macTextLink)
                        .macText(.item)
                        .foregroundStyle(MacPalette.ink2)
                        .help("Ask this later")
                }
            }
            if case .core(let q) = card, q.answer == "provider" {
                provider(q)
            } else {
                HStack(spacing: MacSpace.xs) {
                    tap("Yes", key: "yes") { await yes() }
                    tap(noWord, key: "no") { await no() }
                }
            }
            if let filed {
                Text(filed).macText(.item).foregroundStyle(MacPalette.ink)
                    .padding(.horizontal, MacSpace.xs)
                    .background(MacPalette.sunPale, in: RoundedRectangle(cornerRadius: 4))
                    .transition(.opacity)
            }
            if let failure { Text(failure).macText(.body).foregroundStyle(MacPalette.error) }
        }
        .padding(MacCard.padding)
        .frame(maxWidth: .infinity, alignment: .leading)
        // Homefellow's own card on the board: the sun's pale wash over the card's white, the one that asks.
        .macCard(tint: MacPalette.sunPale.opacity(0.5))
        .disabled(once.busy)
        .offset(y: lifted ? -MacSpace.xl : 0)
        .opacity(lifted ? 0 : 1)
        .onChange(of: card, initial: true) { _, card in
            if case .core(let q) = card { selection.refresh(q) }
        }
    }

    private var noWord: String {
        if case .core(let q) = card, let no = q.no { return no }
        return "No"
    }

    /// An answer as a tap; it fills with sun while it's being answered.
    private func tap(_ label: String, key: String, _ run: @escaping () async -> Void) -> some View {
        Button {
            Task { await once.run { await run() } }
        } label: {
            Text(label)
        }
        .buttonStyle(.macCapsule)
        // While it's being answered it fills with the sun.
        .background(Capsule(style: .continuous).fill(MacPalette.sun).opacity(answering == key ? 1 : 0))
    }

    // MARK: A helper

    @ViewBuilder private func provider(_ q: GuidedQuestion) -> some View {
        let choices = q.visibleChoices(chosen: selection.chosen)
        if !choices.isEmpty {
            // Only those still missing this provider appear. Keep at least one selected.
            MacFlowLayout(spacing: MacSpace.xs) {
                ForEach(choices) { c in
                    MacTap(label: c.name, chosen: selection.chosen.contains(c.id)) {
                        selection.toggle(c.id)
                    }
                }
            }
            MacHairline()
        }
        let offered = HomeQuestions.offered(store.lists.providers, for: q.job)
        MacFlowLayout(spacing: MacSpace.xs) {
            ForEach(offered) { p in
                tap(p.name, key: p.id) { await answerProvider(q, existing: p.id, key: p.id) }
            }
            tap(q.no ?? "No", key: "no") { await no() }
        }
        // The field with Add beside it, there from the start (dimmed until something's typed).
        HStack(spacing: MacSpace.xs) {
            // In Lead: the field's box is as tall as Add beside it.
            MacField(q.hint ?? "Company name", text: $typed, style: .lead)
                .onSubmit { Task { await once.run { await answerProvider(q, existing: nil, key: "typed") } } }
            Button("Add") { Task { await once.run { await answerProvider(q, existing: nil, key: "typed") } } }
                .buttonStyle(.macPush)
                .disabled(typed.trimmed.isEmpty)
                .accessibilityLabel(typed.trimmed.isEmpty ? "Add" : "Add \(typed.trimmed)")
        }
        if let split = HomeQuestions.splitAt(typed) {
            // "Dr Okafor at Fernhill Vets": one click saves the name and where they are apart; Add keeps it whole.
            Button(HomeQuestions.splitOffer(split)) { Task { await once.run { await answerProvider(q, existing: nil, key: "typed", split: split) } } }
                .buttonStyle(.macCapsule)
        }
    }

    // MARK: Answering

    private func yes() async {
        guard let adds = card.adds else { return }
        await lift(key: "yes") {
            answered()
            add(adds == .pet ? .form(.pet) : .steps(.vehicle))
        }
    }

    private func no() async {
        let access = store.accessGeneration
        hold(true)
        defer { hold(false) }
        do {
            let saved = try await delivery.decline(card, in: store)
            guard access == store.accessGeneration else { return }
            await lift(key: "no", then: saved ? answered : (skip ?? answered))
        } catch {
            failure = MacWords.failure(error)
        }
    }

    private func answerProvider(_ q: GuidedQuestion, existing: RowID?, key: String, split: (name: String, place: String)? = nil) async {
        let access = store.accessGeneration
        hold(true)
        defer { hold(false) }
        failure = nil
        do {
            guard let result = try await delivery.provider(q, existing: existing, typed: typed, chosen: selection.chosen,
                                                           split: split, in: store) else {
                if !q.targets.isEmpty { failure = "Choose who this is for." }
                return
            }
            guard access == store.accessGeneration else { return }
            // The card holds 0.6 s showing what was filed, then lifts; the note says it in a sentence, with Undo.
            withAnimation(.easeOut(duration: 0.2)) { filed = result.line }
            try? await Task.sleep(for: .seconds(0.6))
            guard access == store.accessGeneration else { return }
            await lift(key: key, then: answered)
            guard access == store.accessGeneration else { return }
            let provider = result.done.id
            router.showToast(result.note, undo: result.done.entry,
                             link: MacToastLink(label: nil) { [router] in router.openEntity(provider) })
        } catch {
            failure = MacWords.failure(error)
        }
    }

    /// The answer fills with sun (0.2 s), then the card lifts away (0.6 s); with Reduce Motion, a 0.2 s fade.
    private func lift(key: String? = nil, then done: () -> Void) async {
        let access = store.accessGeneration
        if let key {
            withAnimation(.easeOut(duration: 0.2)) { answering = key }
            if !reduceMotion { try? await Task.sleep(for: .seconds(0.2)) }
        }
        withAnimation(reduceMotion ? .easeOut(duration: 0.2) : .easeInOut(duration: 0.6)) { lifted = true }
        try? await Task.sleep(for: .seconds(reduceMotion ? 0.2 : 0.6))
        if access == store.accessGeneration { done() }
    }
}

/// More questions: the skipped ones (and, once the day's three are answered, the rest), each answerable here.
struct MacMoreQuestionsSheet: View {
    let cards: [HomeQuestionCard]
    let store: HomeStore
    @Bindable var router: MacRouter
    let answered: (HomeQuestionCard) -> Void
    let add: (MacHomeAdding) -> Void

    @Environment(\.dismiss) private var dismiss
    @State private var visit = QuestionVisit()

    var body: some View {
        // Each is answered as it's answered: Done (Return) and its × (Escape) close it.
        MacModalSheet("More questions", width: 520, height: 580, scroll: .fills, escapes: true, close: { dismiss() }) {
            ForEach(visit.visible(cards)) { card in
                MacQuestionCard(card: card, store: store, router: router, hold: { visit.hold(card, among: cards, active: $0) }, answered: {
                    visit.finish(card)
                    answered(card)
                }, skip: nil) { a in add(a) }
            }
        } foot: {
            MacSheetFoot(done: "Done") { dismiss() }
        }
    }
}

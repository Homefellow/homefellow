import SwiftUI

// One of Home's questions (docs/app.md section 18), in the core's words: the question in Onest Lead, its answers
// as taps, and Skip. A provider question offers the providers already here as taps and a short field for a new
// one; every question has its "no" ("No pets"), said once for the household. A tap answers: the answer fills with
// sun for a moment, then the card lifts up and away and the next one is there beneath.

struct HomeQuestionCardView: View {
    let card: HomeQuestionCard
    /// Answered (counted, and out of the skipped).
    var hold: (Bool) -> Void = { _ in }
    let answered: () -> Void
    /// Skipped: to the end, and into More questions.
    let skip: (() -> Void)?

    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var answering: String?
    @State private var lifted = false
    @State private var typed = ""
    @State private var selection = QuestionSelection()
    @State private var delivery = QuestionDelivery()
    @State private var failure: String?
    /// What the answer filed, shown in sun pale for a moment before the card lifts: "Elm Street Vets, Pepper's vet".
    @State private var filed: String?
    /// One answer at a time, through the card's lift: a second tap does nothing.
    @State private var once = HomeOnce()

    var body: some View {
        VStack(alignment: .leading, spacing: Space.s) {
            // The question, with Skip as quiet words in its trailing corner: the answers keep their own row.
            HStack(alignment: .firstTextBaseline, spacing: Space.s) {
                Text(HomeQuestions.ask(card, lists: store.lists)).hfText(.lead).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .fixedSize(horizontal: false, vertical: true)
                if let skip {
                    Button {
                        Task { await once.run { await lift(then: skip) } }
                    } label: {
                        Text("Skip").hfText(.body)
                            .frame(minWidth: Space.tapTarget, minHeight: Space.tapTarget, alignment: .trailing)
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.borderless)
                    .tint(Palette.ink2)
                }
            }
            if case .core(let q) = card, q.answer == "provider" {
                provider(q)
            } else {
                HomeFlowLayout {
                    HomeChoiceTap(label: "Yes", answering: answering == "yes") { Task { await once.run { await yes() } } }
                    HomeChoiceTap(label: noWord, answering: answering == "no") { Task { await once.run { await no() } } }
                }
            }
            if let filed {
                Text(filed).hfText(.item).foregroundStyle(Palette.ink)
                    .padding(.horizontal, Space.xs).padding(.vertical, Space.xxs)
                    .background(SunUse.justAdded.colour, in: RoundedRectangle(cornerRadius: 6))
                    .transition(.opacity)
            }
            if let failure { FailedLine(text: failure) }
        }
        .padding(.top, Space.s)
        .padding(.bottom, Space.l)
        .disabled(once.busy)
        .offset(y: lifted ? -Space.xl : 0)
        .opacity(lifted ? 0 : 1)
        .onChange(of: card, initial: true) { _, card in
            if case .core(let q) = card { selection.refresh(q) }
        }
    }

    private var noWord: String {
        if case .core(let q) = card, let no = q.no { return no }
        return "No"
    }

    // MARK: A provider

    @ViewBuilder private func provider(_ q: GuidedQuestion) -> some View {
        let choices = q.visibleChoices(chosen: selection.chosen)
        if !choices.isEmpty {
            // The core names only those still missing the provider.
            HomeFlowLayout {
                ForEach(choices) { c in
                    HomeChoiceTap(label: c.name, chosen: selection.chosen.contains(c.id)) {
                        selection.toggle(c.id)
                    }
                }
            }
            Hairline()
        }
        let offered = HomeQuestions.offered(store.lists.providers, for: q.job)
        HomeFlowLayout {
            ForEach(offered) { p in
                HomeChoiceTap(label: p.name, answering: answering == p.id) { Task { await once.run { await answerProvider(q, existing: p.id, key: p.id) } } }
            }
            HomeChoiceTap(label: q.no ?? "No", answering: answering == "no") { Task { await once.run { await no() } } }
        }
        HStack(spacing: Space.xs) {
            // A long name grows to two lines, then scrolls, so its beginning stays in view.
            TextField(q.hint ?? "Company name", text: $typed, prompt: FieldPrompt.of(q.hint ?? "Company name"), axis: .vertical)
                .lineLimit(1...2)
                .font(.hf(.item))
                .padding(.vertical, Space.xs)
                // A name as typed: its first letter in capitals, nothing more ("Dr Okafor at Fernhill Vets").
                .textInputAutocapitalization(.sentences)
                .autocorrectionDisabled()
                .padding(.horizontal, Space.s)
                .frame(minHeight: Space.tapTarget)
                .background(RoundedRectangle(cornerRadius: 10).fill(Palette.paper))
                .submitLabel(.done)
            if !typed.trimmingCharacters(in: .whitespaces).isEmpty {
                Button("Add") { Task { await once.run { await answerProvider(q, existing: nil, key: "typed") } } }
                    .accessibilityLabel("Add \(typed)")
                    .borderedCapsule()
                    .frame(minHeight: Space.tapTarget)
            }
        }
        if let split = HomeQuestions.splitAt(typed) {
            // "Dr Okafor at Fernhill Vets": one tap saves the name and where they are apart; Add keeps it whole.
            Button(HomeQuestions.splitOffer(split)) {
                Task { await once.run { await answerProvider(q, existing: nil, key: "typed", split: split) } }
            }
            .borderedCapsule()
        }
    }

    // MARK: Answering

    private func yes() async {
        guard let adds = card.adds else { return }
        await lift(key: "yes") { answered(); router.present(.addToHome(adds)) }
    }

    private func no() async {
        let access = store.accessGeneration
        hold(true)
        defer { hold(false) }
        do {
            let saved = try await delivery.decline(card, in: store)
            guard access == store.accessGeneration else { return }
            await lift(key: "no", then: saved ? answered : (skip ?? answered))
        } catch let refusal as CoreRefusal {
            failure = refusal.words(for: .saving)
        } catch {
            failure = "That didn't work. Try again."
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
            withAnimation(Motion.or(Motion.answerFills, reduce: reduceMotion)) { filed = result.line }
            try? await Task.sleep(for: .seconds(0.6))
            guard access == store.accessGeneration else { return }
            await lift(key: key, then: answered)
            guard access == store.accessGeneration else { return }
            // The note's words open where the answer went: the provider's page.
            let provider = result.done.id
            router.show(result.note, undo: result.done.entry.map { AddModel.undoing($0, store: store, router: router) },
                        open: { [router] in router.open(provider) })
        } catch let refusal as CoreRefusal {
            failure = refusal.words(for: .saving)
        } catch {
            failure = "That didn't work. Try again."
        }
    }

    /// The answer fills with sun (0.2 s), then the card lifts away (0.6 s); with Reduce Motion, a 0.2 s fade.
    private func lift(key: String? = nil, then done: () -> Void) async {
        let access = store.accessGeneration
        if let key {
            Haptics.success()
            withAnimation(Motion.or(Motion.answerFills, reduce: reduceMotion)) { answering = key }
            if !reduceMotion { try? await Task.sleep(for: .seconds(0.2)) }
        }
        withAnimation(Motion.or(Motion.questionLifts, reduce: reduceMotion)) { lifted = true }
        try? await Task.sleep(for: .seconds(reduceMotion ? 0.2 : 0.6))
        if access == store.accessGeneration { done() }
    }
}

/// More questions: the skipped ones, each answerable here, under a Gloock heading as a plain group.
struct HomeMoreQuestions: View {
    let cards: [HomeQuestionCard]
    let answered: (HomeQuestionCard) -> Void
    @Environment(\.dismiss) private var dismiss
    @State private var visit = QuestionVisit()

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: Space.l) {
                    SheetHeading(title: "More questions")
                    VStack(alignment: .leading, spacing: 0) {
                        ForEach(visit.visible(cards)) { card in
                            HomeQuestionCardView(card: card, hold: { visit.hold(card, among: cards, active: $0) }, answered: {
                                visit.finish(card)
                                answered(card)
                                if card.adds != nil { dismiss() }
                            }, skip: nil)
                            .padding(.bottom, Space.m)
                            Hairline()
                        }
                    }
                    .rowsMotion(visit.done)
                }
                .sideMargins()
                .padding(.vertical, Space.m)
            }
            .sheetBackground()
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button("Done") { dismiss() } } }
        }
        .presentationDetents([.large])
        .presentationDragIndicator(.visible)
    }
}

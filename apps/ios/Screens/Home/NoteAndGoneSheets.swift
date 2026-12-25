import SwiftUI

// Two small sheets from a page (docs/app.md section 15): a dated note ("October 3, Jo: Groomed."), and "Biscuit is
// no longer here", with When? on the calendar, Why? as taps, and Move to No longer here (sun). The page stays
// openable afterwards; the note at the foot says "Moved to No longer here" with Undo.

/// A note to add (nil) or change.
struct HomeNoteEdit: Identifiable {
    let note: Note?
    var id: String { note?.id ?? "new" }
}

struct HomeNoteSheet: View {
    let entity: RowID
    let edit: HomeNoteEdit

    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.dismiss) private var dismiss
    @State private var text = ""
    @State private var day = Date.now
    @State private var isPrivate = false
    @State private var failure: String?
    @State private var once = HomeOnce()
    @FocusState private var focused: Bool

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    TextField("Groomed. Asked for a shorter cut next time.", text: $text, prompt: FieldPrompt.of("Groomed. Asked for a shorter cut next time."), axis: .vertical)
                        .font(.hf(.item))
                        .lineLimit(3...8)
                        .focused($focused)
                        .listRowBackground(Palette.row)
                    DatePicker("Date", selection: $day, in: ...Date.now.addingTimeInterval(366 * 86_400), displayedComponents: .date)
                        .tint(Palette.ink)
                        .environment(\.timeZone, store.zone)
                        .listRowBackground(Palette.row)
                    Toggle(isOn: $isPrivate) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text("Private").hfText(.item).foregroundStyle(Palette.ink)
                            Text("Never shown on a family screen.").hfText(.small).foregroundStyle(Palette.ink2)
                        }
                    }
                    .tint(Palette.ink)
                    .listRowBackground(Palette.row)
                } footer: {
                    if let failure { FailedLine(text: failure) }
                }
                if let n = edit.note {
                    Section {
                        Button("Remove", role: .destructive) { Task { await once.run { await remove(n) } } }
                            .foregroundStyle(Palette.error)
                            .disabled(once.busy)
                            .listRowBackground(Palette.row)
                    }
                }
            }
            .personalForm()
            .navigationTitle(edit.note == nil ? "New note" : "Note")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Save") { Task { await once.run { await save() } } }
                        .disabled(text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || once.busy)
                }
            }
            .onAppear {
                text = edit.note?.text ?? ""
                isPrivate = edit.note?.isPrivateNote ?? false
                if let on = edit.note?.on { day = on.start(in: store.zone) }
                focused = true
            }
        }
        .presentationDetents([.medium, .large])
        .presentationDragIndicator(.visible)
    }

    private func remove(_ n: Note) async {
        do {
            let done = try await store.change { try await $0.removeNote(n) }
            dismiss()
            router.show("Removed", undo: { await store.undo(done.entry) })
        } catch let refusal as CoreRefusal {
            failure = refusal.words(for: .saving)
        } catch {
            failure = "That didn't work. Try again."
        }
    }

    private func save() async {
        let t = text.trimmingCharacters(in: .whitespacesAndNewlines)
        let on = Day(day, in: store.zone)
        do {
            if let n = edit.note {
                let done = try await store.change { [isPrivate] in
                    try await $0.changeNote(n, on: on, text: t, isPrivate: isPrivate)
                }
                dismiss()
                if let entry = done.entry { router.show("Saved", undo: { await store.undo(entry) }) }
            } else {
                let done = try await store.change { [entity, isPrivate] in
                    try await $0.addNote(entity, on: on, text: t, isPrivate: isPrivate)
                }
                Haptics.success()
                dismiss()
                router.show("Added", undo: { await store.undo(done.entry) })
            }
        } catch let refusal as CoreRefusal {
            failure = refusal.words(for: .saving)
        } catch {
            failure = "That didn't work. Try again."
        }
    }
}

struct HomeGoneSheet: View {
    let page: EntityPage
    /// Called once it has moved: the page goes back to Home.
    let moved: () -> Void
    /// Changing when and why on something already gone (its page's Edit on the gone line).
    var changing = false

    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.dismiss) private var dismiss
    @State private var day = Date.now
    @State private var why: String?
    @State private var failure: String?
    @State private var once = HomeOnce()
    /// The reasons offered for this type, in the core's words.
    @State private var reasons: [Choice] = []

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: Space.l) {
                    Text(changing ? "When and why" : "\(HomeWords.capitalisedFirst(HomeWords.inSentence(page))) is no longer here").hfText(.lead).foregroundStyle(Palette.ink).accessibilityAddTraits(.isHeader)
                    VStack(alignment: .leading, spacing: Space.xs) {
                        HomeGroupHeading(text: "When?")
                        DatePicker("When?", selection: $day, in: ...Date.now, displayedComponents: .date)
                            .datePickerStyle(.graphical)
                            .tint(Palette.ink)
                            .environment(\.timeZone, store.zone)
                            .labelsHidden()
                    }
                    VStack(alignment: .leading, spacing: Space.xs) {
                        HomeGroupHeading(text: "Why?")
                        HomeChoiceTaps(choices: HomeGoneReasons.ordered(reasons).map { (id: $0.id, label: HomeWords.word($0.id, label: $0.label)) }, chosen: $why)
                    }
                    if let failure { FailedLine(text: failure) }
                    Button(changing ? "Save" : "Move to No longer here") { Task { await once.run { await move() } } }
                        .buttonStyle(.main)
                        .disabled(once.busy)
                }
                .sideMargins()
                .padding(.vertical, Space.m)
            }
            .sheetBackground()
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() } } }
        }
        .presentationDetents([.large])
        .presentationDragIndicator(.visible)
        .task { reasons = (try? await store.read { [type = page.entityType] in try await $0.goneReasons(type) }) ?? [] }
        .onAppear {
            // Changing: what was said before, chosen to start.
            guard changing, let left = page.left else { return }
            why = left.why
            if let on = left.on.flatMap(Day.init) { day = on.start(in: store.zone) }
        }
    }

    private func move() async {
        let on = Day(day, in: store.zone)
        let date = PartialDate(year: on.year, month: on.month, day: on.day)
        do {
            let done = try await store.change { [id = page.id, why] in try await $0.markGone(id, on: date, why: why) }
            dismiss()
            if changing {
                router.show("Saved", undo: { await store.undo(done.entry) })
                return
            }
            moved()
            // Back to Home's list (never the page underneath), the note naming what moved.
            HomeNav.shared.backToHome(router)
            router.show(HomeGoneReasons.movedNote(HomeWords.capitalisedFirst(HomeWords.inSentence(page))), undo: { await store.undo(done.entry) },
                        go: ("See it under No longer here", { [router] in HomeNav.shared.showGone(router) }))
        } catch let refusal as CoreRefusal {
            failure = refusal.words(for: .saving)
        } catch {
            failure = "That didn't work. Try again."
        }
    }
}
